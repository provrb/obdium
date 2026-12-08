#!/usr/bin/env python3
"""Run migrated dependency unit tests in an isolated disposable Cargo workspace.

This is additional evidence, not the application's locked CI or RustSec audit.
Requires a successfully assembled and resolved preview and Cargo/Rust.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib


ROOT = Path(__file__).resolve().parents[2]
PREVIEW = ROOT / "experiments" / "slint-preview"
SLINT_COMMON_VERSION = "1.19.1"
CALENDAR_FIXTURE_HASHES = {
    "sharedfontique/Inter-VariableFont.ttf":
        "c333e1de6d6241530a473f480cd1f59a2578cd509825828b89a751c09fb9b61c",
    "sharedfontique/Inter-VariableFont.ttf.license":
        "ca9503edfbd471111ee0beffef07104aa45c5ded6764ba3e8c1f381bcaa641c1",
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def test_patch_names(plan):
    names = {package for package, _, _, _ in plan}
    if "atspi-common" in names:
        names.add("atspi")
    if "i-slint-backend-winit" in names:
        names.update(("sctk-adwaita", "spin_on"))
    return names


def stage_calendar_fixture(preview, destination, registry_cache, fixture_hashes=None):
    """Restore the locked Slint font fixture omitted from the i-slint-core archive."""
    lock = tomllib.loads((preview / "Cargo.lock").read_text(encoding="utf-8"))
    packages = [item for item in lock["package"] if item["name"] == "i-slint-common"]
    require(len(packages) == 1 and packages[0]["version"] == SLINT_COMMON_VERSION
            and packages[0]["source"] == "registry+https://github.com/rust-lang/crates.io-index",
            "Missing or unexpected locked Slint common package")
    checksum = packages[0].get("checksum")
    require(isinstance(checksum, str) and len(checksum) == 64,
            "Missing locked Slint common checksum")

    filename = f"i-slint-common-{SLINT_COMMON_VERSION}.crate"
    archives = sorted(registry_cache.glob(f"*/{filename}"))
    verified = [archive_path for archive_path in archives if sha256(archive_path) == checksum]
    require(verified, f"Missing checksum-verified archive {filename}")
    archive_path = verified[0]
    expected_files = CALENDAR_FIXTURE_HASHES if fixture_hashes is None else fixture_hashes
    target_root = destination / "vendor" / "common"
    require(not target_root.exists(), "Calendar fixture destination already exists")
    for relative_path, expected_hash in expected_files.items():
        member_name = f"i-slint-common-{SLINT_COMMON_VERSION}/{relative_path}"
        with tarfile.open(archive_path, "r:gz") as archive:
            try:
                member = archive.getmember(member_name)
            except KeyError as error:
                raise RuntimeError(f"Missing locked calendar fixture: {relative_path}") from error
            require(member.isfile() and member.size <= 1024 * 1024,
                    f"Invalid calendar fixture entry: {relative_path}")
            stream = archive.extractfile(member)
            require(stream is not None, f"Unable to read calendar fixture: {relative_path}")
            content = stream.read(member.size + 1)
        require(hashlib.sha256(content).hexdigest() == expected_hash,
                f"Calendar fixture checksum mismatch: {relative_path}")
        target = target_root / relative_path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(content)


def test_plan(platform):
    calendar = ("i-slint-core", (), "date_time::tests", (
        "calendar_month_lengths_and_invalid_dates",
        "date_picker_formats_round_trip_and_invalid_input",
        "calendar_uses_local_date_at_utc_day_boundaries",
        "unknown_timezone_preserves_valid_utc_calendar_fallback",
    ))
    if platform == "win32":
        return [calendar]
    require(platform == "linux", "Only Linux and Windows are supported")
    return [calendar,
            ("atspi-common", ("wrappers", "zbus"), "", ("_type_signature",)),
            ("atspi-proxies", (), "", ()),
            ("accesskit_atspi_common", (), "", ("rectangle_preserves_wire_layout",)),
            ("accesskit_unix", ("async-io",), "", ("root_and_cache_paths_preserve_atspi_identity",)),
            ("i-slint-backend-winit", ("x11", "wayland", "renderer-software", "accessibility"),
             "xdg_desktop_settings::tests", (
                 "fallback_only_for_unknown_method",
                 "direct_and_legacy_portal_variants_preserve_color_scheme",
                 "portal_millisecond_values_preserve_gnome_and_kde_formats",
             ))]


def stage_workspace(preview, destination, plan):
    doc = tomllib.loads((preview / "Cargo.toml").read_text(encoding="utf-8"))
    require("accessibility" in doc["dependencies"]["slint"]["features"], "Accessibility disabled")
    overrides = doc["patch"]["crates-io"]
    members = {item[0] for item in plan}
    selected = test_patch_names(plan)
    require(selected <= set(overrides), "Missing migrated package overrides")
    paths = {}
    for name in sorted(selected):
        value = overrides[name]
        require(value == {"path": f"vendor/{name}"}, f"Unexpected patch override: {name}")
        source = preview / "vendor" / name
        require(source.is_dir() and not source.is_symlink(), f"Missing or linked package: {name}")
        require(not any(path.is_symlink() for path in source.rglob("*")),
                f"Linked files in vendor package: {name}")
        target = destination / "vendor" / name
        shutil.copytree(source, target, ignore=shutil.ignore_patterns("target", ".git", "Cargo.lock"))
        if name == "i-slint-backend-winit":
            manifest_path = target / "Cargo.toml"
            manifest_text = manifest_path.read_text(encoding="utf-8")
            marker = "[dev-dependencies]\n"
            require(manifest_text.count(marker) == 1,
                    "Expected one published i-slint-backend-winit dev-dependencies table")
            test_dependency = (
                'slint = { version = "=1.19.1", default-features = false, '
                'features = ["std", "compat-1-2", "backend-winit", "renderer-software", '
                '"raw-window-handle-06", "unstable-winit-030"] }\n'
            )
            with manifest_path.open("w", encoding="utf-8", newline="\n") as stream:
                stream.write(manifest_text.replace(marker, marker + test_dependency, 1))
        pkg = tomllib.loads((target / "Cargo.toml").read_text(encoding="utf-8"))["package"]
        require(pkg["name"] == name, f"Package identity mismatch: {name}")
        paths[name] = target / "Cargo.toml"
    member_paths = [f"vendor/{name}" for name in sorted(members)]
    excluded = [f"vendor/{name}" for name in sorted(set(paths) - members)]
    manifest = (f"[workspace]\nresolver = \"3\"\nmembers = {json.dumps(member_paths)}\n"
                f"exclude = {json.dumps(excluded)}\n\n[patch.crates-io]\n")
    manifest += "".join(f'{name} = {{ path = "vendor/{name}" }}\n' for name in sorted(paths))
    (destination / "Cargo.toml").write_text(manifest, encoding="utf-8")
    # Cargo, not this script, resolves the test workspace's additional dev deps.
    shutil.copyfile(preview / "Cargo.lock", destination / "Cargo.lock")
    return paths


def verify_metadata(metadata, paths, plan):
    required = {item[0] for item in plan}
    if "atspi-common" in required:
        required.add("atspi")
    packages = metadata["packages"]
    for name in required:
        matches = [p for p in packages if p["name"] == name]
        require(len(matches) == 1, f"Missing or duplicate test package: {name}")
        pkg = matches[0]
        require(pkg["source"] is None and Path(pkg["manifest_path"]).resolve() == paths[name].resolve(),
                f"Registry fallback or wrong path for {name}")
    for name, version in {"jiff": "1.1.0", "zbus": "6.6.0", "zbus-lockstep": "0.8.0",
                          "zbus-lockstep-macros": "0.8.0", "zbus_xml": "6.1.0"}.items():
        matches = [p for p in packages if p["name"] == name]
        mandatory = name == "jiff" or "atspi-common" in required
        require((not matches and not mandatory) or
                (len(matches) == 1 and matches[0]["version"] == version),
                f"Wrong test dependency version: {name}")
    if "i-slint-backend-winit" in required:
        matches = [p for p in packages if p["name"] == "slint"]
        require(len(matches) == 1 and matches[0]["version"] == SLINT_COMMON_VERSION,
                "Missing or unexpected Slint test dependency")
    old = {"chrono", "zvariant", "zvariant_derive", "zbus_names"}
    require(not (old & {p["name"] for p in packages}), "Old migration dependencies in test graph")


def workspace_features(plan):
    return [f"{package}/{feature}" for package, features, _, _ in plan for feature in features]


def run_tests(workspace, paths, plan):
    def cargo(*args, capture=False):
        return subprocess.run(["cargo", *args], cwd=workspace, check=True, text=True,
                              stdout=subprocess.PIPE if capture else None)
    metadata_args = ["metadata", "--format-version", "1"]
    features = workspace_features(plan)
    if features:
        metadata_args += ["--features", ",".join(features)]
    metadata = json.loads(cargo(*metadata_args, capture=True).stdout)
    verify_metadata(metadata, paths, plan)
    for package, features, pattern, expected in plan:
        if package == "atspi-common":
            # zbus-lockstep embeds absolute XML paths in generated tests.
            cargo("clean", "-p", package)
        args = ["test", "--locked", "-p", package, "--lib"]
        if features:
            args += ["--features", ",".join(features)]
        if pattern:
            args.append(pattern)
        listing = cargo(*args, "--", "--list", capture=True).stdout
        print(listing, end="", flush=True)
        names = [line.removesuffix(": test") for line in listing.splitlines() if line.endswith(": test")]
        for suffix in expected:
            require(any(name.endswith(suffix) for name in names), f"Missing expected test: {package}/{suffix}")
        if not names:
            print(f"{package}: compilation only; no unit tests discovered", flush=True)
        cargo(*args)
    print("Selected dependency checks passed; run native locked CI and RustSec separately.")


def self_test():
    with tempfile.TemporaryDirectory(prefix="obdium-f22-fixture-") as temp:
        root = Path(temp)
        preview = root / "preview"
        dest = root / "workspace"
        dest.mkdir()
        plan = test_plan("linux")
        names = sorted(test_patch_names(plan))
        workspace_manifest = '[dependencies.slint]\nfeatures = ["accessibility"]\n[patch.crates-io]\n'
        for name in names:
            path = preview / "vendor" / name
            path.mkdir(parents=True)
            package_manifest = f'[package]\nname = "{name}"\nversion = "1.0.0"\n'
            if name == "i-slint-backend-winit":
                package_manifest += "\n[dev-dependencies]\n"
            (path / "Cargo.toml").write_text(package_manifest)
            workspace_manifest += f'{name} = {{ path = "vendor/{name}" }}\n'
        (preview / "Cargo.toml").write_text(workspace_manifest)
        registry_cache = root / "registry-cache"
        registry = registry_cache / "fixture"
        registry.mkdir(parents=True)
        archive_path = registry / f"i-slint-common-{SLINT_COMMON_VERSION}.crate"
        fixture_data = {
            "sharedfontique/Inter-VariableFont.ttf": b"fixture font bytes",
            "sharedfontique/Inter-VariableFont.ttf.license": b"fixture OFL notice",
        }
        prefix = f"i-slint-common-{SLINT_COMMON_VERSION}"
        with tarfile.open(archive_path, "w:gz") as archive:
            for relative_path, content in fixture_data.items():
                item = tarfile.TarInfo(f"{prefix}/{relative_path}")
                item.size = len(content)
                archive.addfile(item, io.BytesIO(content))
        package_checksum = sha256(archive_path)
        lock = ("version = 4\n\n[[package]]\n"
                'name = "i-slint-common"\n'
                f'version = "{SLINT_COMMON_VERSION}"\n'
                'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                f'checksum = "{package_checksum}"\n')
        (preview / "Cargo.lock").write_text(lock, encoding="utf-8")
        paths = stage_workspace(preview, dest, plan)
        winit_manifest = tomllib.loads(paths["i-slint-backend-winit"].read_text(encoding="utf-8"))
        require(winit_manifest["dev-dependencies"]["slint"]["version"] == "=1.19.1",
                "Missing restored Slint workspace test dependency")
        fixture_hashes = {path: hashlib.sha256(content).hexdigest()
                          for path, content in fixture_data.items()}
        stage_calendar_fixture(preview, dest, registry_cache, fixture_hashes)
        for relative_path, content in fixture_data.items():
            require((dest / "vendor" / "common" / relative_path).read_bytes() == content,
                    f"Calendar fixture was not staged: {relative_path}")
        staged = tomllib.loads((dest / "Cargo.toml").read_text())
        require(len(staged["workspace"]["members"]) == len(plan), "Workspace membership mismatch")
        require("vendor/atspi" in staged["workspace"]["exclude"], "Optional wrapper became a test root")
        require((dest / "Cargo.lock").read_text() == (preview / "Cargo.lock").read_text(), "Seed lock changed")
        packages = [{"name": name, "source": None, "manifest_path": str(path)} for name, path in paths.items()]
        packages += [{"name": name, "version": version} for name, version in {
            "jiff": "1.1.0", "zbus": "6.6.0", "zbus-lockstep": "0.8.0",
            "zbus-lockstep-macros": "0.8.0", "zbus_xml": "6.1.0"}.items()]
        packages.append({"name": "slint", "version": SLINT_COMMON_VERSION})
        verify_metadata({"packages": packages}, paths, plan)
        victim = next(item for item in packages if item["name"] == "atspi-common")
        victim["source"] = "registry+fixture"
        try:
            verify_metadata({"packages": packages}, paths, plan)
        except RuntimeError as error:
            require("Registry fallback" in str(error), "Unexpected metadata rejection")
        else:
            raise RuntimeError("Registry fallback accepted")
        victim["source"] = None
        packages.append({"name": "zvariant", "version": "5.15.1"})
        try:
            verify_metadata({"packages": packages}, paths, plan)
        except RuntimeError as error:
            require("Old migration dependencies" in str(error), "Unexpected legacy rejection")
        else:
            raise RuntimeError("Old wire crate accepted")
        require("i-slint-backend-winit/accessibility" in workspace_features(plan), "Feature plan lost accessibility")
        require(len(test_plan("win32")) == 1, "Windows should only test calendar here")
    print("Vendor test-workspace fixture passed; no Rust test execution claimed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    require(shutil.which("cargo") is not None, "Cargo unavailable; run on the Rust build host")
    from prepare_f22_migration import verify_lock
    verify_lock()
    plan = test_plan(sys.platform)
    with tempfile.TemporaryDirectory(prefix="obdium-f22-tests-") as temp:
        workspace = Path(temp)
        paths = stage_workspace(PREVIEW, workspace, plan)
        cargo_home = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
        stage_calendar_fixture(PREVIEW, workspace, cargo_home / "registry" / "cache")
        run_tests(workspace, paths, plan)


if __name__ == "__main__":
    main()
