#!/usr/bin/env python3
"""Collect locked Slint license evidence, not a redistribution approval."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import tarfile
import tomllib


def identity(package):
    return (package["name"], package["version"], package.get("source"))


def index_packages(packages):
    indexed = {}
    for package in packages:
        key = identity(package)
        if key in indexed:
            raise ValueError(f"ambiguous package identity: {key}")
        indexed[key] = package
    return indexed


def license_files(package):
    root = Path(package["manifest_path"]).resolve().parent
    candidates = set()
    prefixes = ("license", "licence", "copying", "notice", "copyright")
    for item in root.iterdir():
        if item.name.lower().startswith(prefixes):
            if item.is_dir() and not item.is_symlink():
                candidates.update(p for p in item.rglob("*") if p.is_file())
            elif item.is_file():
                candidates.add(item)
    declared = package.get("license_file")
    if declared:
        candidates.add(root / declared)
    files = []
    unresolved = False
    for path in sorted(candidates):
        try:
            relative = path.resolve().relative_to(root)
        except ValueError:
            unresolved = True
            continue
        if path.is_symlink() or not path.is_file() or path.stat().st_size > 4 * 1024 * 1024:
            unresolved = True
            continue
        files.append({"path": relative.as_posix(), "sha256": hashlib.sha256(path.read_bytes()).hexdigest()})
    return files, unresolved


def registry_provenance(package, entry):
    """Verify the cached crate and read its VCS hint; never extract an archive."""
    result = {"status": "not_registry_package"}
    if entry.get("source") != "registry+https://github.com/rust-lang/crates.io-index":
        return result
    name, version = entry["name"], entry["version"]
    checksum = entry.get("checksum", "")
    if not re.fullmatch(r"[A-Za-z0-9_-]+", name) or not re.fullmatch(r"[A-Za-z0-9.+-]+", version) or not re.fullmatch(r"[0-9a-f]{64}", checksum):
        return {"status": "invalid_locked_identity"}
    stem = f"{name}-{version}"
    root = Path(package["manifest_path"]).resolve().parent
    if root.name != stem or root.parent.parent.name != "src" or root.parent.parent.parent.name != "registry":
        return {"status": "unrecognized_registry_layout"}
    archive = root.parent.parent.parent / "cache" / root.parent.name / f"{stem}.crate"
    if not archive.is_file() or archive.is_symlink():
        return {"status": "archive_missing"}
    if archive.stat().st_size > 64 * 1024 * 1024:
        return {"status": "archive_too_large"}
    try:
        with archive.open("rb") as handle:
            digest = hashlib.file_digest(handle, "sha256").hexdigest()
            if digest != checksum:
                return {"status": "checksum_mismatch", "archive_sha256": digest}
            result = {"status": "vcs_missing", "archive_sha256": digest}
            handle.seek(0)
            with tarfile.open(fileobj=handle, mode="r|gz") as tar:
                total_size = 0
                vcs = None
                for count, member in enumerate(tar, 1):
                    total_size += member.size
                    if count > 100_000 or total_size > 256 * 1024 * 1024:
                        return {**result, "status": "archive_scan_limit"}
                    if member.name != f"{stem}/.cargo_vcs_info.json":
                        continue
                    if vcs is not None or not member.isfile() or member.size > 64 * 1024:
                        return {**result, "status": "invalid_vcs_metadata"}
                    stream = tar.extractfile(member)
                    if stream is None:
                        return {**result, "status": "invalid_vcs_metadata"}
                    vcs = json.loads(stream.read().decode("utf-8"))
                    if not isinstance(vcs, dict):
                        return {**result, "status": "invalid_vcs_metadata"}
                if vcs is None:
                    return result
                git = vcs.get("git")
                sha = git.get("sha1") if isinstance(git, dict) else None
                path = vcs.get("path_in_vcs", "")
                if (not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha)
                    or not isinstance(path, str) or len(path) > 512
                    or (path and any(not re.fullmatch(r"[A-Za-z0-9_.-]+", part) or part in {".", ".."} for part in path.split("/")))):
                    return {**result, "status": "invalid_vcs_metadata"}
                dirty = git.get("dirty", False)
                if dirty is not False:
                    return {**result, "status": "dirty_or_unknown_vcs"}
                repository = package.get("repository")
                if not isinstance(repository, str) or len(repository) > 512 or not re.fullmatch(r"https://[A-Za-z0-9.-]+(?::[0-9]+)?/[A-Za-z0-9_./-]+", repository):
                    repository = None
                return {**result, "status": "verified_archive_vcs_hint", "commit": sha,
                        "path_in_vcs": path, "repository_hint": repository}
    except (OSError, EOFError, ValueError, tarfile.TarError):
        return {"status": "archive_read_error"}


def target_roles(metadata):
    packages = {package["id"]: identity(package) for package in metadata["packages"]}
    resolve = metadata["resolve"]
    nodes = {node["id"]: node for node in resolve["nodes"]}
    root = resolve["root"]
    if root not in nodes or len(nodes) != len(resolve["nodes"]):
        raise ValueError("missing root or duplicate target graph node")
    pending = [(root, "normal")]
    visited = set()
    roles = {}
    while pending:
        package_id, role = pending.pop()
        if (package_id, role) in visited:
            continue
        visited.add((package_id, role))
        roles.setdefault(packages[package_id], set()).add(role)
        for dependency in nodes[package_id]["deps"]:
            for kind in dependency["dep_kinds"]:
                edge = kind["kind"] or "normal"
                if edge not in {"normal", "build", "dev"}:
                    raise ValueError(f"unknown dependency kind: {edge}")
                child_role = "dev" if "dev" in (role, edge) else (
                    "build" if "build" in (role, edge) else "normal"
                )
                pending.append((dependency["pkg"], child_role))
    return roles


def build_inventory(lock, metadata, target_metadata, target):
    locked = index_packages(lock["package"])
    packages = index_packages(metadata["packages"])
    active = target_roles(target_metadata)
    if not packages or not active or not set(active) <= set(packages) <= set(locked):
        raise ValueError("metadata identities do not match the locked graph")
    rows = []
    for key in sorted(locked, key=lambda x: (x[0], x[1], x[2] or "")):
        entry = locked[key]
        package = packages.get(key)
        files, unresolved = license_files(package) if package else ([], False)
        expression = package.get("license") if package else None
        flags = []
        if package is None:
            flags.append("not_resolved_in_metadata")
        if not expression:
            flags.append("no_license_expression")
        if not files:
            flags.append("no_license_file_found")
        if unresolved:
            flags.append("license_file_unavailable_or_outside_package")
        if key[2] and key[2].startswith("registry+") and not entry.get("checksum"):
            flags.append("missing_registry_checksum")
        rows.append({
            "name": key[0], "version": key[1], "source": key[2],
            "lock_checksum": entry.get("checksum"), "license": expression,
            "target_graph_roles": sorted(active.get(key, [])), "license_files": files,
            "review_flags": flags,
            "registry_provenance": registry_provenance(package, entry)
            if package and "no_license_file_found" in flags else None,
        })
    return {"target": target, "locked_count": len(locked), "metadata_count": len(packages),
            "target_graph_count": len(active), "packages": rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", type=Path, required=True)
    parser.add_argument("--metadata", type=Path, required=True)
    parser.add_argument("--target-metadata", type=Path, required=True)
    parser.add_argument("--target", required=True)
    args = parser.parse_args()
    with args.lock.open("rb") as handle:
        lock = tomllib.load(handle)
    metadata = json.loads(args.metadata.read_text(encoding="utf-8-sig"))
    target_metadata = json.loads(args.target_metadata.read_text(encoding="utf-8-sig"))
    report = build_inventory(lock, metadata, target_metadata, args.target)
    for package in report.pop("packages"):
        print("F22_LICENSE_PACKAGE " + json.dumps(package, sort_keys=True, ensure_ascii=True))
    print("F22_LICENSE_SUMMARY " + json.dumps(report, sort_keys=True))
    print("Inventory only: review notices, host/target feature scope, embedded resources and redistribution obligations separately.")


if __name__ == "__main__":
    main()
