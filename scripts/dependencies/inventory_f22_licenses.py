#!/usr/bin/env python3
"""Collect locked Slint license evidence, not a redistribution approval."""

import argparse
import hashlib
import json
from pathlib import Path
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
