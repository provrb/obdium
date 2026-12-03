"""Local development maintenance; Python 3.10+, standard library only."""
import argparse
import json
import hashlib
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import uuid

GB = 10**9
PROFILES = {
    "apollo": ("target", "node_modules", "quality/__pycache__"),
    "obdium": ("target", "backend/target", "frontend/node_modules", "frontend/dist", "node_modules", "dist"),
    "fixflow": ("node_modules", "dist", "coverage", "playwright-report", "test-results", ".cache"),
}


def checked(path):
    """Reject symlinks and Windows reparse points, including ancestors."""
    path = Path(os.path.abspath(path))
    for entry in (*reversed(path.parents), path):
        try:
            info = entry.lstat()
        except FileNotFoundError:
            continue
        if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & 0x400:
            raise ValueError(f"Link/reparse point: {entry}")
    return path


def size(path, device=None):
    path = checked(path)
    if not path.exists():
        return 0
    info = path.lstat()
    if (device is not None and info.st_dev != device) or os.path.ismount(path):
        raise ValueError(f"Mount/device boundary: {path}")
    if stat.S_ISREG(info.st_mode):
        return info.st_size
    if not stat.S_ISDIR(info.st_mode):
        raise ValueError(f"Unsupported file: {path}")
    return sum(size(child, info.st_dev) for child in path.iterdir())


def scope(repo, profile):
    # Separate worktrees and projects; never use a checkout or shared cache as a deletion root.
    key = hashlib.sha256(os.fsencode(str(repo))).hexdigest()[:24]
    local = Path(os.environ.get("LOCALAPPDATA") or tempfile.gettempdir())
    return checked(local / "dev-maintenance-v1" / profile / key)


def job_status(root, job):
    if uuid.UUID(job.name).hex != job.name or job.parent != root:
        raise ValueError("Not a managed job")
    checked(job)
    if not job.is_dir():
        raise ValueError("Not a managed directory")
    if (job / "cleaning").exists():
        return "claimed"
    marker = checked(job / "ready")
    if marker.is_file() and marker.read_text(encoding="ascii") == job.name:
        return "ready"
    return "unconfirmed"


def dispose(root, job, apply=False):
    root, job = checked(root), checked(job)
    if job_status(root, job) != "ready":
        raise ValueError("No valid disposal marker")
    marker, claim, temp = job / "ready", job / "cleaning", job / "temp"
    if set(x.name for x in job.iterdir()) - {"ready", "temp"}:
        raise ValueError("Unexpected entries in job")
    count = size(temp)
    if apply:
        # Atomic exclusive claim prevents concurrent disposal. A crashed claim
        # is deliberately preserved; there is no safe time-based takeover.
        claim.mkdir()
        try:
            if marker.read_text(encoding="ascii") != job.name:
                raise ValueError("Disposal marker changed")
            checked(temp)
            if temp.exists():
                shutil.rmtree(temp)
            marker.unlink()
        finally:
            claim.rmdir()
        job.rmdir()
    return count


def cleanup(root, apply=False):
    root = checked(root)
    results = []
    if not root.exists():
        return results
    for job in list(root.iterdir()):
        try:
            if uuid.UUID(job.name).hex != job.name:
                continue
        except ValueError:
            continue
        try:
            status = job_status(root, job)
            if status != "ready":
                results.append({"job": job.name, "status": "retained", "reason": status})
                continue
            results.append({"job": job.name, "bytes": dispose(root, job, apply), "status": "removed" if apply else "candidate"})
        except (OSError, ValueError) as exc:
            results.append({"job": job.name, "status": "blocked", "reason": str(exc)})
    return results


def free_space(repo, root):
    probe = checked(root)
    while not probe.exists():
        probe = probe.parent
    return {"free_bytes": shutil.disk_usage(repo).free,
            "managed_free_bytes": shutil.disk_usage(probe).free}


def audit_size(path, seconds=2.0, max_entries=100_000):
    """Bound read-only traversal; report partial totals, never follow links."""
    path = checked(path)
    deadline = time.monotonic() + seconds
    total = entries = skipped = errors = 0
    limited = False
    stack = []
    try:
        try:
            info = path.lstat()
        except FileNotFoundError:
            return {"bytes": 0, "status": "absent"}
        if stat.S_ISREG(info.st_mode):
            return {"bytes": info.st_size, "status": "complete"}
        if not stat.S_ISDIR(info.st_mode):
            raise ValueError(f"Unsupported file: {path}")
        stack.append(os.scandir(path))
        while stack:
            if entries >= max_entries or time.monotonic() >= deadline:
                limited = True
                break
            try:
                entry = next(stack[-1])
            except StopIteration:
                stack.pop().close()
                continue
            except OSError:
                errors += 1
                stack.pop().close()
                continue
            entries += 1
            try:
                item = entry.stat(follow_symlinks=False)
                if (stat.S_ISLNK(item.st_mode) or
                        getattr(item, "st_file_attributes", 0) & 0x400 or
                        item.st_dev != info.st_dev):
                    skipped += 1
                elif stat.S_ISREG(item.st_mode):
                    total += item.st_size
                elif stat.S_ISDIR(item.st_mode):
                    stack.append(os.scandir(entry.path))
                else:
                    skipped += 1
            except OSError:
                errors += 1
    finally:
        for scan in stack:
            scan.close()
    return {"bytes": total, "status": "partial" if limited or skipped or errors else "complete",
            "entries": entries, "skipped": skipped, "errors": errors, "limit_reached": limited}


def cache_paths():
    home = Path.home()
    local = Path(os.environ.get("LOCALAPPDATA") or home / ".cache")
    cargo = Path(os.environ.get("CARGO_HOME") or home / ".cargo")
    return [cargo / "registry", cargo / "git",
            Path(os.environ.get("npm_config_cache") or (local / "npm-cache" if os.name == "nt" else home / ".npm"))]


def audit(repo, profile, root):
    results = []
    candidates = [(repo / name, "project") for name in PROFILES[profile]]
    candidates += [(root, "managed")]
    candidates += [(path, "shared-read-only") for path in cache_paths()]
    for path, kind in candidates:
        try:
            results.append({"path": str(path), "scope": kind, **audit_size(path)})
        except (OSError, ValueError) as exc:
            results.append({"path": str(path), "scope": kind, "status": "unknown", "reason": str(exc)})
    return {**free_space(repo, root), "paths": results}


def run_job(root, command, disposable_build=False):
    if not command:
        raise ValueError("Missing foreground command")
    checked(root).mkdir(parents=True, exist_ok=True)
    job = root / uuid.uuid4().hex
    job.mkdir()
    temp = job / "temp"
    temp.mkdir()
    env = dict(os.environ, TEMP=str(temp), TMP=str(temp), TMPDIR=str(temp), DEV_MAINT_TASK_DIR=str(temp))
    if disposable_build:
        env.update(CARGO_TARGET_DIR=str(temp / "cargo-target"),
                   PYTHONPYCACHEPREFIX=str(temp / "pycache"))
    # No ready marker if execution is interrupted or cannot be confirmed terminated.
    result = subprocess.run(command, env=env, check=False)
    with (job / "ready").open("x", encoding="ascii") as marker:
        marker.write(job.name)
    try:
        dispose(root, job, True)
    except (OSError, ValueError) as exc:
        print(f"Cleanup blocked: {exc}", file=sys.stderr)
        return result.returncode or 1
    return result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=PROFILES, required=True)
    parser.add_argument("action", choices=("audit", "preflight", "cleanup", "postflight", "run"))
    parser.add_argument("--apply", action="store_true", help="Remove only completed managed jobs")
    parser.add_argument("--heavy", action="store_true", help="Require 25 GB for preflight/run")
    parser.add_argument("--disposable-build", action="store_true",
                        help="Redirect Cargo target and Python bytecode into task-owned temporary storage")
    argv = sys.argv[1:]
    if "--" in argv:
        split = argv.index("--")
        args, command = parser.parse_args(argv[:split]), argv[split+1:]
    else:
        args, command = parser.parse_args(argv), []
    if (args.action == "run") != bool(command):
        parser.error("run requires a foreground command after --; other actions do not")
    if args.apply and args.action not in ("cleanup", "postflight"):
        parser.error("--apply is only for cleanup/postflight")
    if args.disposable_build and args.action != "run":
        parser.error("--disposable-build is only for run")
    if args.heavy and args.action not in ("preflight", "run"):
        parser.error("--heavy is only for preflight/run")
    repo = checked(Path(__file__).parent.parent)
    root = scope(repo, args.profile)
    if args.action == "run":
        space = free_space(repo, root)
        threshold = 25 * GB if args.heavy or args.disposable_build else 15 * GB
        if min(space.values()) < threshold:
            print("Run deferred: insufficient free space", file=sys.stderr)
            return 75
        return run_job(root, command, disposable_build=args.disposable_build)
    if args.action in ("cleanup", "postflight"):
        probe = root
        while not probe.exists():
            probe = probe.parent
        before = shutil.disk_usage(probe).free
        results = cleanup(root, args.apply or args.action == "postflight")
        print(json.dumps({"cleanup": results, "free_before": before, "free_after": shutil.disk_usage(probe).free}, indent=2))
        return int(any(r["status"] == "blocked" for r in results))
    report = free_space(repo, root) if args.action == "preflight" else audit(repo, args.profile, root)
    if args.action == "preflight":
        free = min(report["free_bytes"], report["managed_free_bytes"])
        report["storage_status"] = "critical" if free < 15*GB else "low" if free < 25*GB else "audit" if free < 50*GB else "ok"
    print(json.dumps(report, indent=2))
    return int(args.action == "preflight" and (free < 15*GB or args.heavy and free < 25*GB))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError) as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(1)
