import importlib.util
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location(
    "inventory_f22_licenses",
    Path(__file__).resolve().parents[1] / "dependencies" / "inventory_f22_licenses.py",
)
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class InventoryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "crate"
        self.root.mkdir()
        self.source = "registry+https://github.com/rust-lang/crates.io-index"
        self.entry = {"name": "fixture", "version": "1.0.0", "source": self.source, "checksum": "a" * 64}
        self.package = {**self.entry, "manifest_path": str(self.root / "Cargo.toml"), "license": "MIT", "id": "fixture-id"}
        self.lock = {"package": [self.entry]}
        self.metadata = {"packages": [self.package], "resolve": {"root": "fixture-id", "nodes": [{"id": "fixture-id", "deps": []}]}}

    def build(self, target=None):
        return MODULE.build_inventory(self.lock, self.metadata, target or self.metadata, "fixture-target")

    def test_inventory_and_hashes(self):
        (self.root / "LICENSE").write_text("fixture license", encoding="utf-8")
        (self.root / "LICENSES").mkdir()
        (self.root / "LICENSES" / "font.txt").write_text("fixture font", encoding="utf-8")
        report = self.build()
        row = report["packages"][0]
        self.assertEqual(report["locked_count"], 1)
        self.assertEqual(row["license"], "MIT")
        self.assertEqual(row["review_flags"], [])
        self.assertEqual([x["path"] for x in row["license_files"]], ["LICENSE", "LICENSES/font.txt"])
        self.assertEqual(len(row["license_files"][0]["sha256"]), 64)
        self.assertNotIn(str(self.root), str(report))

    def test_unresolved_lock_entry_preserved(self):
        self.lock["package"].append({"name": "inactive", "version": "0.1.0"})
        report = self.build()
        self.assertEqual(report["locked_count"], 2)
        self.assertIn("not_resolved_in_metadata", report["packages"][1]["review_flags"])
        self.assertEqual(report["packages"][1]["target_graph_roles"], [])

    def test_missing_license_flagged(self):
        self.package["license"] = None
        row = self.build()["packages"][0]
        self.assertIn("no_license_expression", row["review_flags"])
        self.assertIn("no_license_file_found", row["review_flags"])

    def test_outside_license_not_read(self):
        outside = self.root.parent / "LICENSE"
        outside.write_text("private fixture", encoding="utf-8")
        self.package["license_file"] = "../LICENSE"
        row = self.build()["packages"][0]
        self.assertEqual(row["license_files"], [])
        self.assertIn("license_file_unavailable_or_outside_package", row["review_flags"])

    def test_wrong_locked_identity_rejected(self):
        self.package["version"] = "9.0.0"
        with self.assertRaises(ValueError):
            self.build()

    def test_duplicate_identity_rejected(self):
        self.metadata["packages"].append(self.package.copy())
        with self.assertRaises(ValueError):
            self.build()

    def test_wrong_target_identity_rejected(self):
        with self.assertRaises(ValueError):
            self.build({**self.metadata, "packages": [{**self.package, "name": "wrong"}]})

    def test_graph_distinguishes_build_and_dev(self):
        child = {"name": "child", "version": "1.0.0"}
        self.lock["package"].append(child)
        self.metadata["packages"].append({**child, "id": "child-id", "manifest_path": str(self.root / "Cargo.toml"), "license": "MIT"})
        self.metadata["resolve"]["nodes"][0]["deps"] = [{"pkg": "child-id", "dep_kinds": [{"kind": "build"}, {"kind": "dev"}]}]
        self.metadata["resolve"]["nodes"].append({"id": "child-id", "deps": []})
        self.assertEqual(self.build()["packages"][0]["target_graph_roles"], ["build", "dev"])

    def test_missing_registry_checksum_flagged(self):
        self.entry.pop("checksum")
        self.assertIn("missing_registry_checksum", self.build()["packages"][0]["review_flags"])


if __name__ == "__main__":
    unittest.main()
