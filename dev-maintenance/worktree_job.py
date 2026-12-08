"""Run a foreground task in an isolated, disposable Git worktree."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def git_env():
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("GIT_")}
    env["GIT_NO_REPLACE_OBJECTS"] = "1"
    return env


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], env=git_env(),
                          check=True, stdout=subprocess.PIPE).stdout


def run(repo, commit, command, parent=None):
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", commit) or not command:
        raise ValueError("An exact commit SHA and foreground command are required")
    if git(repo, "rev-parse", "--verify", commit + "^{commit}").strip() != commit.encode("ascii"):
        raise ValueError("Object is not the exact commit")
    directory = Path(tempfile.mkdtemp(prefix="dev-worktree-", dir=parent))
    worktree = directory / "checkout"
    try:
        git(repo, "worktree", "add", "--detach", str(worktree), commit)
        result = subprocess.run(command, cwd=worktree, env=git_env(), check=False)
        head = git(worktree, "rev-parse", "HEAD").strip()
        branch = git(worktree, "rev-parse", "--abbrev-ref", "HEAD").strip()
        changes = git(worktree, "status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignored", "--ignore-submodules=none")
        history = git(worktree, "reflog", "show", "--format=%H", "HEAD").splitlines()
        if head != commit.encode("ascii") or branch != b"HEAD" or changes or history != [head]:
            print(f"Retained worktree: {worktree}", file=sys.stderr)
            return result.returncode or 1
        git(repo, "worktree", "remove", str(worktree))
        directory.rmdir()
        return result.returncode
    except BaseException:
        print(f"Inspect retained worktree directory: {directory}", file=sys.stderr)
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("commit")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if command[:1] == ["--"]:
        command = command[1:]
    try:
        return run(Path(__file__).resolve().parent.parent, args.commit, command)
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(str(exc), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
