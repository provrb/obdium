import os
from pathlib import Path
import sys
import tempfile
import unittest
import uuid
from unittest.mock import patch

import maintenance as m


class MaintenanceTests(unittest.TestCase):
    def setUp(self):
        self.sandbox = tempfile.TemporaryDirectory()
        self.addCleanup(self.sandbox.cleanup)
        self.root = Path(self.sandbox.name) / "managed"
        self.root.mkdir()

    def job(self, ready=True):
        job = self.root / uuid.uuid4().hex
        (job / "temp").mkdir(parents=True)
        (job / "temp" / "payload").write_bytes(b"abc")
        if ready:
            (job / "ready").write_text(job.name, encoding="ascii")
        return job

    def test_preview_then_cleanup(self):
        job = self.job()
        self.assertEqual(m.cleanup(self.root)[0]["bytes"], 3)
        self.assertTrue(job.exists())
        self.assertEqual(m.cleanup(self.root, True)[0]["status"], "removed")
        self.assertFalse(job.exists())
        self.assertEqual(m.cleanup(self.root, True), [])

    def test_unconfirmed_and_claimed_preserved(self):
        a, b = self.job(False), self.job()
        (b / "cleaning").mkdir()
        self.assertEqual({r["reason"] for r in m.cleanup(self.root, True)}, {"unconfirmed", "claimed"})
        self.assertTrue(a.exists() and b.exists())

    def test_unexpected_content_and_wrong_marker_preserved(self):
        a, b = self.job(), self.job()
        (a / "unexpected").write_text("keep")
        (b / "ready").write_text("wrong")
        self.assertEqual({r["status"] for r in m.cleanup(self.root, True)}, {"blocked", "retained"})
        self.assertTrue(a.exists() and b.exists())

    def test_link_does_not_remove_external_file(self):
        outside = self.root.parent / "outside"
        outside.write_text("keep")
        job = self.job()
        try:
            (job / "temp" / "link").symlink_to(outside)
        except OSError as exc:
            self.skipTest(str(exc))
        self.assertEqual(m.cleanup(self.root, True)[0]["status"], "blocked")
        self.assertEqual(outside.read_text(), "keep")
        self.assertTrue(job.exists())

    def test_run_success_and_failure(self):
        for code in (0, 7):
            result = m.run_job(self.root, [sys.executable, "-c", "import os,pathlib,sys; pathlib.Path(os.environ['DEV_MAINT_TASK_DIR'],'x').write_text('temp'); sys.exit(int(sys.argv[1]))", str(code)])
            self.assertEqual(result, code)
            self.assertEqual(list(self.root.iterdir()), [])

    def test_interruption_retains_data(self):
        with patch.object(m.subprocess, "run", side_effect=KeyboardInterrupt):
            with self.assertRaises(KeyboardInterrupt):
                m.run_job(self.root, ["unused"])
        self.assertEqual(m.cleanup(self.root, True)[0]["status"], "retained")

    def test_scope_isolated(self):
        with patch.dict(os.environ, {"LOCALAPPDATA": str(self.root)}):
            self.assertNotEqual(m.scope(self.root, "apollo"), m.scope(self.root, "fixflow"))
            self.assertNotEqual(m.scope(self.root, "apollo"), m.scope(self.root.parent, "apollo"))

    def test_failed_cleanup_releases_claim(self):
        job = self.job()
        with patch.object(m.shutil, "rmtree", side_effect=PermissionError("locked")):
            self.assertEqual(m.cleanup(self.root, True)[0]["status"], "blocked")
        self.assertTrue((job / "ready").exists())
        self.assertFalse((job / "cleaning").exists())
        self.assertEqual(m.cleanup(self.root, True)[0]["status"], "removed")

    def test_audit_skips_links_without_counting_external_data(self):
        directory = self.root / "audit"
        directory.mkdir()
        (directory / "regular").write_bytes(b"abc")
        outside = self.root / "outside"
        outside.write_bytes(b"x" * 100)
        try:
            (directory / "link").symlink_to(outside)
        except OSError as exc:
            self.skipTest(str(exc))
        result = m.audit_size(directory)
        self.assertEqual(result["bytes"], 3)
        self.assertEqual(result["status"], "partial")
        self.assertEqual(result["skipped"], 1)

    def test_audit_budget_is_explicit(self):
        for i in range(3):
            (self.root / str(i)).write_bytes(b"abc")
        result = m.audit_size(self.root, max_entries=1)
        self.assertEqual(result["bytes"], 3)
        self.assertEqual(result["status"], "partial")
        self.assertTrue(result["limit_reached"])

    def test_preflight_does_not_scan_large_caches(self):
        with patch.object(m, "audit", side_effect=AssertionError("unexpected traversal")), patch.object(m, "free_space", return_value={"free_bytes": 24*m.GB, "managed_free_bytes": 30*m.GB}), patch.object(sys, "argv", ["maintenance.py", "--profile", "apollo", "preflight", "--heavy"]), patch("builtins.print"):
            self.assertEqual(m.main(), 1)

    def test_shared_cache_paths_are_read_only(self):
        cache = self.root / "cargo"
        (cache / "registry").mkdir(parents=True)
        (cache / "registry" / "keep").write_bytes(b"abc")
        with patch.dict(os.environ, {"CARGO_HOME": str(cache), "npm_config_cache": str(self.root / "npm")}):
            result = m.audit(self.root, "apollo", self.root / "managed")
        entry = next(x for x in result["paths"] if x["path"] == str(cache / "registry"))
        self.assertEqual(entry["scope"], "shared-read-only")
        self.assertEqual(entry["bytes"], 3)
        self.assertEqual(m.cleanup(self.root / "managed", True), [])
        self.assertTrue((cache / "registry" / "keep").exists())


if __name__ == "__main__":
    unittest.main()
