"""Opt-in per-user coordination for foreground heavy builds across projects."""
import argparse
from contextlib import contextmanager
import errno
import os
from pathlib import Path
import shutil
import sys
import tempfile

import maintenance as m


class Busy(RuntimeError):
    pass


def lock_path():
    local = Path(os.environ.get("LOCALAPPDATA") or tempfile.gettempdir())
    return m.checked(local / "dev-maintenance-v1" / "coordination" / "heavy-build.lock")


@contextmanager
def exclusive(path):
    path = m.checked(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    flags = os.O_RDWR | os.O_CREAT | getattr(os, "O_NOFOLLOW", 0)
    fd = os.open(path, flags, 0o600)
    try:
        if os.name == "nt":
            import msvcrt
            # Windows permits locking beyond EOF. Do not truncate or unlink.
            try:
                msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)
            except OSError as exc:
                if exc.errno in (errno.EACCES, errno.EAGAIN, errno.EDEADLK):
                    raise Busy("Another guarded heavy build is active") from exc
                raise
        else:
            import fcntl
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError as exc:
                raise Busy("Another guarded heavy build is active") from exc
        yield
    finally:
        # Closing releases the OS lock, including after process termination.
        # The file must remain: unlinking could split the lock identity.
        os.close(fd)


def guarded_run(repo, profile, command):
    root = m.scope(repo, profile)
    with exclusive(lock_path()):
        probe = root
        while not probe.exists():
            probe = probe.parent
        free = min(shutil.disk_usage(repo).free, shutil.disk_usage(probe).free)
        if free < 25 * m.GB:
            raise Busy("Heavy build deferred: below 25 GB free")
        return m.run_job(root, command)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=m.PROFILES, required=True)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if not command or command[0] != "--" or len(command) < 2:
        parser.error("Provide a foreground command after --")
    try:
        return guarded_run(m.checked(Path(__file__).parent.parent), args.profile, command[1:])
    except Busy as exc:
        print(str(exc), file=sys.stderr)
        return 75
    except (OSError, ValueError) as exc:
        print(str(exc), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
