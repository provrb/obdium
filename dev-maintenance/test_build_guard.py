from pathlib import Path
import os
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

import build_guard as m


class GuardTests(unittest.TestCase):
    def test_lock_excludes_other_process_and_releases(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "guard.lock"
            child = "import sys; from pathlib import Path; import build_guard as g;\ntry:\n with g.exclusive(Path(sys.argv[1])): pass\nexcept g.Busy: sys.exit(75)"
            def run():
                return subprocess.run([sys.executable, "-B", "-c", child, str(path)], cwd=Path(m.__file__).parent, check=False).returncode
            with m.exclusive(path):
                self.assertEqual(run(), 75)
            self.assertEqual(run(), 0)
            self.assertTrue(path.is_file())

    def test_lock_releases_after_exception(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "guard.lock"
            with self.assertRaises(RuntimeError):
                with m.exclusive(path):
                    raise RuntimeError("failed")
            with m.exclusive(path):
                self.assertTrue(path.exists())

    def test_low_space_blocks_dispatch(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"LOCALAPPDATA": tmp}), patch.object(m.shutil, "disk_usage", return_value=SimpleNamespace(free=24*m.m.GB)), patch.object(m.m, "run_job") as run:
            with self.assertRaises(m.Busy):
                m.guarded_run(Path(tmp), "apollo", ["unused"])
            run.assert_not_called()

    def test_eligible_command_runs_with_lock(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"LOCALAPPDATA": tmp}), patch.object(m.shutil, "disk_usage", return_value=SimpleNamespace(free=26*m.m.GB)), patch.object(m.m, "run_job", return_value=7) as run:
            self.assertEqual(m.guarded_run(Path(tmp), "obdium", ["unused"]), 7)
            run.assert_called_once()


if __name__ == "__main__":
    unittest.main()
