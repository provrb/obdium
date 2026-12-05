#!/usr/bin/env python3
"""Run migrated dependency unit tests in an isolated disposable Cargo workspace.

This is additional evidence, not the application's locked CI or RustSec audit.
Requires a successfully assembled and resolved preview and Cargo/Rust.
"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib


ROOT = Path(__file__).resolve().parents[2]
PREVIEW = ROOT / "experiments" / "slint-preview"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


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
    require(members <= set(overrides), "Missing migrated package overrides")
    paths = {}
    for name, value in sorted(overrides.items()):
        require(value == {"path": f"vendor/{name}"}, f"Unexpected patch override: {name}")
        source = preview / "vendor" / name
        require(source.is_dir() and not source.is_symlink(), f"Missing or linked package: {name}")
        require(not any(path.is_symlink() for path in source.rglob("*")),
                f"Linked files in vendor package: {name}")
        target = destination / "vendor" / name
        shutil.copytree(source, target, ignore=shutil.ignore_patterns("target", ".git", "Cargo.lock"))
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
        names = sorted({item[0] for item in plan} | {"atspi", "spin_on"})
        manifest = '[dependencies.slint]\nfeatures = ["accessibility"]\n[patch.crates-io]\n'
        for name in names:
            path = preview / "vendor" / name
            path.mkdir(parents=True)
            (path / "Cargo.toml").write_text(f'[package]\nname = "{name}"\nversion = "1.0.0"\n')
            manifest += f'{name} = {{ path = "vendor/{name}" }}\n'
        (preview / "Cargo.toml").write_text(manifest)
        (preview / "Cargo.lock").write_text("fixture lock\n")
        paths = stage_workspace(preview, dest, plan)
        staged = tomllib.loads((dest / "Cargo.toml").read_text())
        require(len(staged["workspace"]["members"]) == len(plan), "Workspace membership mismatch")
        require("vendor/atspi" in staged["workspace"]["exclude"], "Optional wrapper became a test root")
        require((dest / "Cargo.lock").read_text() == (preview / "Cargo.lock").read_text(), "Seed lock changed")
        packages = [{"name": name, "source": None, "manifest_path": str(path)} for name, path in paths.items()]
        packages += [{"name": name, "version": version} for name, version in {
            "jiff": "1.1.0", "zbus": "6.6.0", "zbus-lockstep": "0.8.0",
            "zbus-lockstep-macros": "0.8.0", "zbus_xml": "6.1.0"}.items()]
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
        run_tests(workspace, paths, plan)


if __name__ == "__main__":
    main()
