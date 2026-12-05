#!/usr/bin/env python3
"""Stage F22.08 from exact registry archives; never edit Cargo.lock by hand.

Run only in the dedicated integration worktree, with Python 3.12+ and Git.
Cargo downloads, compilation, audit and native acceptance remain separate gates.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
PREVIEW = ROOT / "experiments" / "slint-preview"
PROGRESS = ROOT / "docs" / "progress"
BASE = "945f5daa5844f669f2ce590f52191c7480a1fff8"
PACKAGES = {
    "i-slint-core": ("1.19.1", "8764dedbc051cd5813c320dfe91e0c5be99169f171e1385c6fc183ae7e1b90ba"),
    "accesskit_unix": ("0.24.1", "30d5192871228c54f1b0fb4a85cef000e11a3804f25d2165f14afa0daa67f3f6"),
    "accesskit_atspi_common": ("0.21.1", "24f5baf62e34a4a6c30e3d697e4782f821a7337049c44c3b40576a27dfbb580d"),
    "atspi": ("0.29.0", "c77886257be21c9cd89a4ae7e64860c6f0eefca799bb79127913052bd0eefb3d"),
    "atspi-common": ("0.13.0", "20c5617155740c98003016429ad13fe43ce7a77b007479350a9f8bf95a29f63d"),
    "atspi-proxies": ("0.13.0", "2230e48787ed3eb4088996eab66a32ca20c0b67bbd4fd6cdfe79f04f1f04c9fc"),
}
LICENSE_FALLBACKS = {
    "accesskit_unix": {
        "license": "MIT OR Apache-2.0",
        "files": {
            "LICENSE-APACHE": (
                "docs/progress/f22-accesskit-license-files/LICENSE-APACHE",
                "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
            ),
            "LICENSE-MIT": (
                "docs/progress/f22-accesskit-license-files/LICENSE-MIT",
                "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
            ),
        },
    },
    "accesskit_atspi_common": {
        "license": "MIT OR Apache-2.0",
        "files": {
            "LICENSE-APACHE": (
                "docs/progress/f22-accesskit-license-files/LICENSE-APACHE",
                "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
            ),
            "LICENSE-MIT": (
                "docs/progress/f22-accesskit-license-files/LICENSE-MIT",
                "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
            ),
            "LICENSE.chromium": (
                "docs/progress/f22-accesskit-license-files/LICENSE.chromium",
                "845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308",
            ),
        },
    },
}
PATCHES = (
    "slint-zbus6-accesskit-integrated-candidate/accesskit-zbus6.patch",
    "slint-zbus6-atspi-candidate/atspi-common-zbus6.patch",
    "slint-zbus6-atspi-events-candidate/atspi-events-zbus6.patch",
    "slint-zbus6-atspi-proxies-candidate/atspi-proxies-zbus6.patch",
    "slint-zbus6-lockstep-events-candidate/atspi-lockstep-events-zbus6.patch",
)
ZERO_CONTEXT_PATCHES = {
    "slint-zbus6-lockstep-events-candidate/atspi-lockstep-events-zbus6.patch",
}
PATH_MAP = {
    "adapters/unix/": "accesskit_unix/",
    "adapters/atspi-common/": "accesskit_atspi_common/",
    "atspi-common/": "atspi-common/",
    "atspi-proxies/": "atspi-proxies/",
}
TARGETS = {
    "jiff": "1.1.0", "zbus": "6.6.0",
    "zbus-lockstep": "0.8.0", "zbus-lockstep-macros": "0.8.0",
    "zbus_xml": "6.1.0",
}
OBSOLETE = {"chrono", "zbus_names", "zvariant", "zvariant_derive"}
NEW_CHECKSUMS = {
    "jiff": "379ed44bd4e16d3926160e2b3a78b79ca0952ef5c037f124f554842ba272ef92",
    "zbus": "1e0ea2f1a9da0558d47969ca08a4bb5397aa0a2d1e700e599c72f2064b2c0abe",
    "zbus-lockstep": "74b7114716dbdd1f40493049c4efb0079ef17ba659d294051a7c9af3e66fc2f6",
    "zbus-lockstep-macros": "aa9062bd5eb46895500875a571d7859905ea777fddf5aab7da71964228b881fa",
    "zbus_xml": "c8599bfc7bac4950ed381837e6116769590609fdc6941f2a80ff6a1111e04170",
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def package_index(lock):
    entries = {}
    for package in lock["package"]:
        entries.setdefault(package["name"], []).append(package)
    return entries


def verify_baseline():
    index = package_index(read_toml(PREVIEW / "Cargo.lock"))
    for name, (version, checksum) in PACKAGES.items():
        matches = index.get(name, [])
        require(len(matches) == 1 and matches[0]["version"] == version
                and matches[0].get("checksum") == checksum,
                f"Unexpected baseline registry package: {name}")
    require(index.get("chrono", [{}])[0].get("version") == "0.4.45",
            "Baseline chrono changed")
    require(index.get("zbus", [{}])[0].get("version") == "5.19.0",
            "Baseline zbus changed")


def extract_package(cache, stage, name, version, checksum):
    filename = f"{name}-{version}.crate"
    candidates = sorted(cache.glob(f"*/{filename}"))
    candidates += [cache / filename] if (cache / filename).is_file() else []
    require(candidates, f"Missing exact archive {filename}; fetch baseline with Cargo")
    verified = [path for path in candidates if sha256(path) == checksum]
    require(verified, f"Checksum mismatch: {filename}")
    prefix = f"{name}-{version}"
    with tarfile.open(verified[0], "r:gz") as archive:
        members = archive.getmembers()
        require(sum(member.size for member in members) <= 256 * 1024 * 1024,
                f"Archive exceeds staging budget: {name}")
        for member in members:
            parts = Path(member.name).parts
            require(parts and parts[0] == prefix and ".." not in parts
                    and not Path(member.name).is_absolute()
                    and (member.isfile() or member.isdir()),
                    f"Unexpected archive entry: {member.name}")
        archive.extractall(stage, members=members, filter="data")
    source = stage / prefix
    manifest = read_toml(source / "Cargo.toml")
    require(manifest["package"]["name"] == name
            and manifest["package"]["version"] == version,
            f"Archive manifest mismatch: {name}")
    if not any(source.glob("LICENSE*")):
        fallback = LICENSE_FALLBACKS.get(name)
        require(fallback is not None, f"Missing license material: {name}")
        require(manifest["package"].get("license") == fallback["license"],
                f"Unexpected license declaration for fallback: {name}")
        for filename, (relative_path, expected_checksum) in fallback["files"].items():
            license_path = ROOT / relative_path
            require(license_path.is_file(), f"Missing verified license source: {filename}")
            require(sha256(license_path) == expected_checksum,
                    f"License checksum mismatch: {filename}")
            shutil.copyfile(license_path, source / filename)
    require(any(source.glob("LICENSE*")), f"Missing license material: {name}")
    source.rename(stage / name)


def toml_key(key):
    return json.dumps(key, ensure_ascii=False)


def toml_value(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(item) for item in value) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(
            f"{toml_key(key)} = {toml_value(item)}" for key, item in value.items()
        ) + " }"
    raise TypeError(f"Unsupported manifest value: {type(value)}")


def render_manifest(document):
    # Cargo accepts inline tables/arrays; round-trip every untouched field.
    lines = []
    for key, value in document.items():
        lines.append(f"{toml_key(key)} = {toml_value(value)}")
    output = "\n".join(lines) + "\n"
    require(tomllib.loads(output) == document, "Manifest round-trip mismatch")
    return output


def dependency(version, features=(), optional=False):
    result = {"version": version, "default-features": False}
    if features:
        result["features"] = list(features)
    if optional:
        result["optional"] = True
    return result


def modify_manifest(name, manifest):
    deps = manifest["dependencies"]
    features = manifest.setdefault("features", {})
    dev = manifest.get("dev-dependencies", {})
    if name == "i-slint-core":
        require("chrono" in deps and "jiff" not in deps, "Unexpected chrono manifest")
        del deps["chrono"]
        deps["jiff"] = dependency("=1.1.0", ["alloc"])
        old = features["std"]
        require("chrono/std" in old, "Unexpected Slint std feature")
        features["std"] = [item for item in old if not item.startswith("chrono/")] + [
            "jiff/std", "jiff/tz-system", "jiff/tzdb-bundle-platform",
            "jiff/tzdb-zoneinfo", "jiff/tzdb-concatenated",
        ]
    elif name == "accesskit_unix":
        require("zbus" in deps, "Missing AccessKit zbus")
        deps["zbus"] = dependency("=6.6.0", ["proxy", "service", "object-manager"])
        for obsolete in ("async-executor", "async-task"):
            require(obsolete in deps, f"Missing expected dependency {obsolete}")
            del deps[obsolete]
        features["async-io"] = ["dep:async-channel", "dep:futures-util", "zbus/default-rt"]
        features["tokio"] = ["dep:tokio", "dep:tokio-stream", "zbus/tokio"]
    elif name == "accesskit_atspi_common":
        require("zvariant" in deps, "Missing AccessKit wire dependency")
        del deps["zvariant"]
        deps["zbus"] = dependency("=6.6.0")
    elif name == "atspi-common":
        for obsolete in ("zbus_names", "zvariant"):
            require(obsolete in deps, f"Missing expected dependency {obsolete}")
            del deps[obsolete]
        deps["zbus"] = dependency("=6.6.0")
        deps["zbus-lockstep"] = {"version": "=0.8.0"}
        deps["zbus-lockstep-macros"] = {"version": "=0.8.0"}
        features["zbus"] = ["zbus/core"]
        if "zbus_xml" in dev:
            dev["zbus_xml"] = {"version": "=6.1.0"}
        if "zbus" in dev:
            dev["zbus"] = dependency("=6.6.0", ["core", "proxy", "default-rt"])
    elif name == "atspi-proxies":
        deps["zbus"] = dependency("=6.6.0", ["proxy", "default-rt"])
    elif name == "atspi":
        # The active preview uses proxies, not atspi-connection. Preserve the
        # optional API, but do not claim the inactive connection path is ported.
        deps["zbus"] = dependency("=6.6.0", optional=True)
        if "zbus" in dev:
            dev["zbus"] = dependency("=6.6.0", ["core", "proxy", "default-rt"])
    else:
        raise RuntimeError(f"Unexpected package {name}")
    package = manifest["package"]
    if name.startswith("atspi"):
        package["rust-version"] = "1.89.0"
    homepage = package.get("homepage")
    if homepage is not None and homepage == package.get("repository"):
        package.pop("homepage")
    for values in features.values():
        require(not any(item.split("/")[0].removeprefix("dep:") in OBSOLETE
                        for item in values), f"Obsolete feature in {name}")
    require(not (set(deps) & OBSOLETE), f"Obsolete direct dependency in {name}")
    return manifest


def map_path(path):
    for old, new in PATH_MAP.items():
        if path.startswith(old):
            return new + path[len(old):]
    raise RuntimeError(f"Unexpected patch path: {path}")


def source_patch(text, stage):
    output = []
    skipped = []
    for chunk in re.split(r"(?=^diff --git )", text, flags=re.MULTILINE):
        if not chunk.strip():
            continue
        header = chunk.splitlines()[0]
        match = re.fullmatch(r"diff --git a/(\S+) b/(\S+)", header)
        require(match and match[1] == match[2], f"Unexpected patch header: {header}")
        path = match[1]
        if path == "Cargo.toml" or path.endswith("/Cargo.toml"):
            continue  # normalized registry manifests are handled explicitly
        mapped = map_path(path)
        # Registry atspi-common excludes upstream integration tests by design.
        # Keep the original patch for upstream-workspace acceptance.
        if path == "atspi-common/tests/tests.rs" and not (stage / mapped).exists():
            skipped.append(path)
            continue
        require((stage / mapped).is_file(), f"Missing registry source: {mapped}")
        chunk = chunk.replace(f"diff --git a/{path} b/{path}",
                              f"diff --git a/{mapped} b/{mapped}", 1)
        chunk = chunk.replace(f"--- a/{path}\n", f"--- a/{mapped}\n", 1)
        chunk = chunk.replace(f"+++ b/{path}\n", f"+++ b/{mapped}\n", 1)
        output.append(chunk)
    return "".join(output), skipped


def apply_patches(stage):
    # The stage is deliberately on the vendor filesystem, inside the outer
    # checkout. Without an isolated Git root, git apply can silently skip
    # every path outside the outer repository's current-directory prefix.
    # A temporary repository lives only in the stage and is never published.
    subprocess.run(["git", "init", "--quiet", "--template=", str(stage)], check=True)
    git = ["git", f"--git-dir={stage / '.git'}", f"--work-tree={stage}"]
    seen = set()
    for path in PATCHES:
        patch, skipped = source_patch((PROGRESS / path).read_text(encoding="utf-8"), stage)
        for changed in re.findall(r"^diff --git a/(\S+) b/\S+", patch, re.MULTILINE):
            require(changed not in seen, f"Overlapping source patches: {changed}")
            seen.add(changed)
        require(patch.strip(), f"Empty source patch: {path}")
        for skip in skipped:
            print(f"Deferred upstream-only integration test: {skip}")
        for check in (True, False):
            args = git + ["apply"]
            if path in ZERO_CONTEXT_PATCHES:
                # The exact archive checksum above pins this one-line test correction.
                args.append("--unidiff-zero")
            if check:
                args.append("--check")
            args.append("-")
            subprocess.run(args, cwd=stage, input=patch.encode("utf-8"), check=True)
    date_file = stage / "i-slint-core" / "date_time.rs"
    original = subprocess.check_output(["git", "hash-object", str(date_file)], text=True).strip()
    require(original == "19ecfc22f7f39270bd3bf2105457fafadc741a69",
            "Unexpected Slint date_time.rs source blob")
    shutil.copyfile(PROGRESS / "slint-chrono-jiff-candidate" / "date_time.rs.txt", date_file)
    print(f"Applied {len(seen)} source paths plus calendar implementation")


def prepare(cache):
    verify_baseline()
    manifest_path = PREVIEW / "Cargo.toml"
    original = manifest_path.read_bytes()
    doc = tomllib.loads(original.decode("utf-8"))
    require("accessibility" in doc["dependencies"]["slint"]["features"],
            "Accessibility must remain enabled")
    require(set(doc["patch"]["crates-io"]).isdisjoint(PACKAGES),
            "Vendor patch already exists; use a fresh candidate worktree")
    vendor = PREVIEW / "vendor"
    require(all(not (vendor / name).exists() for name in PACKAGES),
            "Vendor destination already exists")
    portal = read_toml(vendor / "i-slint-backend-winit" / "Cargo.toml")
    require(any(
        isinstance(target, dict)
        and isinstance(target.get("dependencies", {}).get("zbus"), dict)
        and target["dependencies"]["zbus"].get("version") == "=6.6.0"
        for target in portal.get("target", {}).values()
    ), "Consolidated XDG zbus patch is absent")
    # Stage on the destination filesystem so publication never falls back to
    # copying a partially written package across volumes.
    with tempfile.TemporaryDirectory(prefix=".obdium-f22-", dir=vendor) as directory:
        stage = Path(directory)
        for name, (version, checksum) in PACKAGES.items():
            extract_package(cache, stage, name, version, checksum)
        apply_patches(stage)
        for name, (version, checksum) in PACKAGES.items():
            package = stage / name
            path = package / "Cargo.toml"
            # Retain registry .orig and original normalized manifest separately.
            shutil.copyfile(path, package / "Cargo.toml.registry")
            normalized = render_manifest(modify_manifest(name, read_toml(path)))
            with path.open("w", encoding="utf-8", newline="\n") as stream:
                stream.write(normalized)
            patch_note = (
                f"Registry package {name} {version}\n\nSHA-256: {checksum}\n\n"
                f"Baseline {BASE}. See docs/progress/2026-12-05-f22-integrated-migration.md.\n"
                "Original licensing retained. See the progress record for current validation.\n"
            )
            with (package / "OBDIUM-PATCH.md").open(
                "w", encoding="utf-8", newline="\n"
            ) as stream:
                stream.write(patch_note)
        additions = "".join(f'{name} = {{ path = "vendor/{name}" }}\n' for name in PACKAGES)
        updated = original.decode("utf-8").rstrip() + "\n" + additions
        check = tomllib.loads(updated)
        for name in PACKAGES:
            require(check["patch"]["crates-io"][name]["path"] == f"vendor/{name}",
                    f"Patch placement invalid: {name}")
        created = []
        temp = manifest_path.with_name("Cargo.toml.f22.tmp")
        require(not temp.exists(), "Temporary manifest already exists")
        try:
            for name in PACKAGES:
                require(not (vendor / name).exists(), f"Vendor destination appeared: {name}")
                os.rename(stage / name, vendor / name)
                created.append(vendor / name)
            with temp.open("x", encoding="utf-8", newline="\n") as stream:
                stream.write(updated)
            os.replace(temp, manifest_path)
        except Exception:
            if temp.exists():
                temp.unlink()
            for path in reversed(created):
                shutil.rmtree(path)
            raise
    print("Vendor sources staged. Cargo.lock unchanged; resolve and validate next.")


def verify_lock():
    index = package_index(read_toml(PREVIEW / "Cargo.lock"))
    require(not (set(index) & OBSOLETE),
            f"Old advisories still in lock: {sorted(set(index) & OBSOLETE)}")
    for name, version in TARGETS.items():
        entries = index.get(name, [])
        require(len(entries) == 1 and entries[0]["version"] == version
                and entries[0].get("checksum") == NEW_CHECKSUMS[name],
                f"Incorrect target resolution: {name}")
    for name, (version, _) in PACKAGES.items():
        entries = index.get(name, [])
        require(len(entries) == 1 and entries[0]["version"] == version
                and "source" not in entries[0],
                f"Vendor override not uniquely resolved: {name}")
    manifest = read_toml(PREVIEW / "Cargo.toml")
    require("accessibility" in manifest["dependencies"]["slint"]["features"],
            "Accessibility disabled")
    overrides = manifest.get("patch", {}).get("crates-io", {})
    for name in PACKAGES:
        require(overrides.get(name, {}).get("path") == f"vendor/{name}",
                f"Missing vendor override: {name}")
    # A list of correctly named packages is not enough: verify the actual
    # dependency edges from Slint to its calendar and Linux accessibility.
    edges = {
        "obdium-slint-preview": {"slint"},
        "slint": {"i-slint-core", "i-slint-backend-selector"},
        "i-slint-core": {"jiff"},
        "i-slint-backend-selector": {"i-slint-backend-winit"},
        "i-slint-backend-winit": {"zbus", "accesskit_winit"},
        "accesskit_winit": {"accesskit_unix"},
        "accesskit_unix": {"accesskit_atspi_common", "atspi", "zbus"},
        "accesskit_atspi_common": {"atspi-common", "zbus"},
        "atspi": {"atspi-common", "atspi-proxies"},
        "atspi-common": {"zbus", "zbus-lockstep", "zbus-lockstep-macros"},
        "atspi-proxies": {"atspi-common", "zbus"},
        "zbus-lockstep": {"zbus", "zbus_xml"},
        "zbus-lockstep-macros": {"zbus", "zbus_xml"},
        "zbus_xml": {"zbus"},
    }
    for parent, required in edges.items():
        entries = index.get(parent, [])
        require(len(entries) == 1, f"Missing or ambiguous graph package: {parent}")
        actual = {entry.split()[0] for entry in entries[0].get("dependencies", [])}
        require(required <= actual,
                f"Missing graph edges from {parent}: {sorted(required - actual)}")
        for child in required:
            require(len(index.get(child, [])) == 1,
                    f"Missing or ambiguous graph dependency: {child}")
    print("Target lock graph verified; this is NOT a RustSec audit or build.")


def self_test():
    sample = {"package": {"name": "fixture", "edition": "2021"},
              "dependencies": {"chrono": {"version": "0.4"}},
              "features": {"std": ["chrono/std", "serde/std"]},
              "target": {"cfg(unix)": {"dependencies": {"test": "1"}}}}
    modified = modify_manifest("i-slint-core", sample)
    require("chrono" not in modified["dependencies"], "chrono retained")
    require("jiff/std" in modified["features"]["std"], "Jiff feature missing")
    require("serde/std" in modified["features"]["std"], "unrelated feature lost")
    require(tomllib.loads(render_manifest(modified)) == modified, "serialization failed")
    require(map_path("adapters/unix/src/lib.rs") == "accesskit_unix/src/lib.rs",
            "AccessKit path mapping failed")
    try:
        map_path("unexpected/file")
    except RuntimeError:
        pass
    else:
        raise RuntimeError("Unknown patch path accepted")
    print("Assembly helper synthetic checks passed; no registry/compilation claim.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--prepare", action="store_true")
    group.add_argument("--verify-lock", action="store_true")
    group.add_argument("--self-test", action="store_true")
    parser.add_argument("--cache", type=Path, default=Path(
        os.environ.get("CARGO_HOME", str(Path.home() / ".cargo"))) / "registry" / "cache")
    args = parser.parse_args()
    if args.prepare:
        prepare(args.cache)
    elif args.verify_lock:
        verify_lock()
    else:
        self_test()


if __name__ == "__main__":
    main()
