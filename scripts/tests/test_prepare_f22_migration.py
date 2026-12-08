"""Offline assembly fixtures; does not compile Rust or use real registry data."""
import importlib.util
import io
from pathlib import Path
import tarfile
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "dependencies/prepare_f22_migration.py"
SPEC = importlib.util.spec_from_file_location("f22_migration", SCRIPT)
f22 = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(f22)


def manifest(name, version):
    deps = {"keep": {"version": "1"}}
    features = {"default": []}
    dev = {}
    if name == "i-slint-core":
        deps["chrono"] = {"version": "0.4"}
        features["std"] = ["chrono/std", "chrono/clock", "chrono/wasmbind", "keep/std"]
    elif name == "accesskit_unix":
        deps.update({"zbus": {"version": "5"}, "async-executor": {"version": "1"},
                     "async-task": {"version": "4"}, "atspi": {"version": "0.29"}})
    elif name == "accesskit_atspi_common":
        deps["zvariant"] = {"version": "5"}
    elif name == "atspi-common":
        deps.update({"zbus_names": {"version": "4"}, "zvariant": {"version": "5"},
                     "zbus": {"version": "5", "optional": True},
                     "zbus-lockstep": {"version": "0.5"},
                     "zbus-lockstep-macros": {"version": "0.5"}})
        features["zbus"] = ["dep:zbus"]
        dev = {"zbus": {"version": "5"}, "zbus_xml": {"version": "5"}}
    elif name in ("atspi", "atspi-proxies"):
        deps["zbus"] = {"version": "5"}
        deps["atspi-common"] = {"version": "0.13"}
    return {"package": {"name": name, "version": version, "edition": "2021"},
            "dependencies": deps, "features": features, "dev-dependencies": dev}


def write_archive(path, prefix, files):
    with tarfile.open(path, "w:gz") as archive:
        for name, value in files.items():
            data = value.encode("utf-8")
            entry = tarfile.TarInfo(prefix + "/" + name)
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))


def lock_text(entries):
    return "\n".join("[[package]]\n" + f22.render_manifest(entry) for entry in entries)


def fixture_patch(path):
    return (f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n"
            "@@ -1 +1 @@\n-old\n+new\n")


class MigrationTest(unittest.TestCase):
    def test_all_normalized_manifest_ports(self):
        for name, (version, _) in f22.PACKAGES.items():
            with self.subTest(name=name):
                original = manifest(name, version)
                if name == "atspi-proxies":
                    original["package"].update({
                        "homepage": "https://github.com/odilia-app/atspi",
                        "repository": "https://github.com/odilia-app/atspi",
                    })
                updated = f22.modify_manifest(name, original)
                rendered = f22.render_manifest(updated)
                self.assertNotIn("\r", rendered)
                self.assertEqual(f22.tomllib.loads(rendered), updated)
                self.assertEqual(updated["dependencies"]["keep"], {"version": "1"})
                self.assertFalse(set(updated["dependencies"]) & f22.OBSOLETE)
                if name == "i-slint-core":
                    self.assertEqual(updated["dependencies"]["jiff"]["version"], "=1.1.0")
                    self.assertIn("keep/std", updated["features"]["std"])
                else:
                    self.assertEqual(updated["dependencies"]["zbus"]["version"], "=6.6.0")
                if name == "atspi-proxies":
                    self.assertNotIn("homepage", updated["package"])

    def test_archive_rejects_bad_checksum_and_traversal(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            stage = root / "stage"
            stage.mkdir()
            archive = root / "fixture-1.0.0.crate"
            write_archive(archive, "fixture-1.0.0", {"../outside": "bad"})
            with self.assertRaisesRegex(RuntimeError, "Checksum mismatch"):
                f22.extract_package(root, stage, "fixture", "1.0.0", "wrong")
            with self.assertRaisesRegex(RuntimeError, "Unexpected archive entry"):
                f22.extract_package(root, stage, "fixture", "1.0.0", f22.sha256(archive))
            self.assertEqual(list(stage.iterdir()), [])

    def test_missing_accesskit_licenses_use_verified_upstream_material(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            cache = root / "cache"
            cache.mkdir()
            stage = root / "stage"
            stage.mkdir()
            license_root = root / "licenses"
            license_root.mkdir()
            license_files = {
                "LICENSE-APACHE": b"Apache license fixture\n",
                "LICENSE-MIT": b"MIT license fixture\n",
                "LICENSE.chromium": b"Chromium BSD license fixture\n",
            }
            fallbacks = {}
            for name, content in license_files.items():
                path = license_root / name
                path.write_bytes(content)
                fallbacks[name] = (f"licenses/{name}", f22.sha256(path))

            version = "0.21.1"
            package_manifest = manifest("accesskit_atspi_common", version)
            package_manifest["package"]["license"] = "MIT OR Apache-2.0"
            archive = cache / f"accesskit_atspi_common-{version}.crate"
            write_archive(archive, f"accesskit_atspi_common-{version}", {
                "Cargo.toml": f22.render_manifest(package_manifest),
                "src/lib.rs": "// fixture\n",
            })
            fallback = {"license": "MIT OR Apache-2.0", "files": fallbacks}
            with patch.object(f22, "ROOT", root), \
                    patch.object(f22, "LICENSE_FALLBACKS", {"accesskit_atspi_common": fallback}):
                f22.extract_package(cache, stage, "accesskit_atspi_common", version,
                                    f22.sha256(archive))
                staged = stage / "accesskit_atspi_common"
                for name, content in license_files.items():
                    self.assertEqual((staged / name).read_bytes(), content)

                bad_stage = root / "bad-stage"
                bad_stage.mkdir()
                broken_fallback = {"license": "MIT OR Apache-2.0", "files": {
                    **fallbacks,
                    "LICENSE-MIT": (fallbacks["LICENSE-MIT"][0], "0" * 64),
                }}
                with patch.object(f22, "LICENSE_FALLBACKS",
                                  {"accesskit_atspi_common": broken_fallback}):
                    with self.assertRaisesRegex(RuntimeError, "License checksum mismatch"):
                        f22.extract_package(cache, bad_stage, "accesskit_atspi_common", version,
                                            f22.sha256(archive))

    def test_full_fixture_assembly_preserves_lock_and_original_manifests(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            # Reproduce the actual nested stage inside a Git worktree. A git
            # apply invoked from the stage must not silently skip its paths.
            subprocess.run(["git", "init", "--quiet", "--template=", str(root)], check=True)
            preview = root / "preview"
            vendor = preview / "vendor"
            portal = vendor / "i-slint-backend-winit"
            portal.mkdir(parents=True)
            progress = root / "progress"
            progress.mkdir()
            cache = root / "cache"
            cache.mkdir()
            (portal / "Cargo.toml").write_text('[target."cfg(unix)".dependencies.zbus]\nversion = "=6.6.0"\n')
            preview_manifest = '[dependencies.slint]\nfeatures = ["accessibility"]\n[patch.crates-io]\n'
            (preview / "Cargo.toml").write_text(preview_manifest)
            fixtures = {
                "accesskit_unix": ("adapters/unix/src/lib.rs", "src/lib.rs"),
                "accesskit_atspi_common": ("adapters/atspi-common/src/lib.rs", "src/lib.rs"),
                "atspi-common": ("atspi-common/src/lib.rs", "src/lib.rs"),
                "atspi-proxies": ("atspi-proxies/src/lib.rs", "src/lib.rs"),
            }
            package_specs, entries, paths = {}, [], []
            for name, (version, _) in f22.PACKAGES.items():
                archive = cache / f"{name}-{version}.crate"
                files = {"Cargo.toml": f22.render_manifest(manifest(name, version)), "LICENSE": "fixture"}
                if name in fixtures:
                    upstream, registry = fixtures[name]
                    files[registry] = "old\n"
                    path = f"{name}.patch"
                    (progress / path).write_text(fixture_patch(upstream))
                    paths.append(path)
                if name == "i-slint-core":
                    files["date_time.rs"] = "original calendar\n"
                write_archive(archive, f"{name}-{version}", files)
                checksum = f22.sha256(archive)
                package_specs[name] = (version, checksum)
                entries.append({"name": name, "version": version, "checksum": checksum})
            entries += [{"name": "chrono", "version": "0.4.45"}, {"name": "zbus", "version": "5.19.0"}]
            original_lock = lock_text(entries)
            (preview / "Cargo.lock").write_text(original_lock)
            date = progress / "slint-chrono-jiff-candidate"
            date.mkdir()
            (date / "date_time.rs.txt").write_text("replacement calendar\n")
            original_check_output = f22.subprocess.check_output
            # Only replace the pinned real upstream date hash in this synthetic fixture.
            def fixture_hash(args, **kwargs):
                if args[:2] == ["git", "hash-object"]:
                    self.assertEqual(Path(args[2]).read_text(), "original calendar\n")
                    return "19ecfc22f7f39270bd3bf2105457fafadc741a69\n"
                return original_check_output(args, **kwargs)
            with patch.multiple(f22, PREVIEW=preview, PROGRESS=progress,
                                PACKAGES=package_specs, PATCHES=tuple(paths)), \
                    patch.object(f22.subprocess, "check_output", side_effect=fixture_hash):
                f22.prepare(cache)
                self.assertEqual((preview / "Cargo.lock").read_text(), original_lock)
                self.assertFalse(list(vendor.glob(".obdium-f22-*")))
                for name in package_specs:
                    self.assertTrue((vendor / name / "Cargo.toml.registry").is_file())
                    self.assertTrue((vendor / name / "LICENSE").is_file())
                for name, (_, registry) in fixtures.items():
                    self.assertEqual((vendor / name / registry).read_text(), "new\n")
                self.assertEqual((vendor / "i-slint-core/date_time.rs").read_text(), "replacement calendar\n")
                with self.assertRaisesRegex(RuntimeError, "Old advisories still in lock"):
                    f22.verify_lock()
                with self.assertRaisesRegex(RuntimeError, "Vendor patch already exists"):
                    f22.prepare(cache)

    def test_lock_gate_rejects_old_crates_and_wrong_checksums(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Cargo.toml").write_text(
                '[dependencies.slint]\nfeatures = ["accessibility"]\n[patch.crates-io]\n'
                + "".join(f'{name} = {{ path = "vendor/{name}" }}\n' for name in f22.PACKAGES)
            )
            good = [{"name": name, "version": version, "checksum": f22.NEW_CHECKSUMS[name]}
                    for name, version in f22.TARGETS.items()]
            good += [{"name": name, "version": version} for name, (version, _) in f22.PACKAGES.items()]
            # A synthetic lock with all target versions but no edges must fail.
            with patch.object(f22, "PREVIEW", root):
                (root / "Cargo.lock").write_text(lock_text(good))
                with self.assertRaisesRegex(RuntimeError, "Missing or ambiguous graph package"):
                    f22.verify_lock()
                edges = {
                    "obdium-slint-preview": ["slint"],
                    "slint": ["i-slint-core", "i-slint-backend-selector"],
                    "i-slint-core": ["jiff"],
                    "i-slint-backend-selector": ["i-slint-backend-winit"],
                    "i-slint-backend-winit": ["zbus", "accesskit_winit"],
                    "accesskit_winit": ["accesskit_unix"],
                    "accesskit_unix": ["accesskit_atspi_common", "atspi", "zbus"],
                    "accesskit_atspi_common": ["atspi-common", "zbus"],
                    "atspi": ["atspi-common", "atspi-proxies"],
                    "atspi-common": ["zbus", "zbus-lockstep", "zbus-lockstep-macros"],
                    "atspi-proxies": ["atspi-common", "zbus"],
                    "zbus-lockstep": ["zbus", "zbus_xml"],
                    "zbus-lockstep-macros": ["zbus", "zbus_xml"],
                    "zbus_xml": ["zbus"],
                }
                by_name = {entry["name"]: entry for entry in good}
                for name, children in edges.items():
                    if name not in by_name:
                        by_name[name] = {"name": name, "version": "1.0.0"}
                        good.append(by_name[name])
                    by_name[name]["dependencies"] = children
                (root / "Cargo.lock").write_text(lock_text(good))
                f22.verify_lock()
                by_name["accesskit_winit"]["dependencies"] = []
                (root / "Cargo.lock").write_text(lock_text(good))
                with self.assertRaisesRegex(RuntimeError, "Missing graph edges"):
                    f22.verify_lock()
                by_name["accesskit_winit"]["dependencies"] = edges["accesskit_winit"]
                (root / "Cargo.lock").write_text(lock_text(good + [{"name": "zvariant", "version": "5.15.1"}]))
                with self.assertRaisesRegex(RuntimeError, "Old advisories"):
                    f22.verify_lock()
                good[0]["checksum"] = "bad"
                (root / "Cargo.lock").write_text(lock_text(good))
                with self.assertRaisesRegex(RuntimeError, "Incorrect target resolution"):
                    f22.verify_lock()


if __name__ == "__main__":
    unittest.main()
