import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import worktree_job as m


class WorktreeTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.pool = self.root / "pool"
        self.pool.mkdir()
        m.git(self.repo, "init", "-q")
        m.git(self.repo, "config", "user.name", "Test")
        m.git(self.repo, "config", "user.email", "test@example.invalid")
        (self.repo / ".gitignore").write_text("ignored\n")
        (self.repo / "tracked").write_text("original")
        m.git(self.repo, "add", ".")
        m.git(self.repo, "commit", "-qm", "initial")
        self.sha = m.git(self.repo, "rev-parse", "HEAD").decode().strip()

    def run_code(self, code):
        return m.run(self.repo, self.sha, [sys.executable, "-S", "-c", code], self.pool)

    def test_clean_success_and_failure(self):
        for code in (0, 7):
            self.assertEqual(self.run_code(f"raise SystemExit({code})"), code)
            self.assertEqual(list(self.pool.iterdir()), [])

    def test_dirty_and_ignored_preserved(self):
        for name in ("untracked", "ignored", "tracked"):
            self.assertEqual(self.run_code(f"from pathlib import Path; Path({name!r}).write_text('keep')"), 1)
        retained = list(self.pool.glob("*/checkout"))
        self.assertEqual(len(retained), 3)
        self.assertEqual((self.repo / "tracked").read_text(), "original")
        for name in ("untracked", "ignored", "tracked"):
            self.assertTrue(any((p / name).is_file() and (p / name).read_text() == "keep" for p in retained))

    def test_new_commit_preserved(self):
        code = "import subprocess; subprocess.check_call(['git','commit','--allow-empty','-qm','new'])"
        self.assertEqual(self.run_code(code), 1)
        worktree = next(self.pool.glob("*/checkout"))
        self.assertNotEqual(m.git(worktree, "rev-parse", "HEAD").decode().strip(), self.sha)

    def test_reset_commit_preserved(self):
        code = "import subprocess; subprocess.check_call(['git','commit','--allow-empty','-qm','new']); subprocess.check_call(['git','reset','--hard','HEAD~1'])"
        self.assertEqual(self.run_code(code), 1)
        self.assertEqual(len(list(self.pool.glob("*/checkout"))), 1)

    def test_invalid_ref_rejected(self):
        with self.assertRaises(ValueError):
            m.run(self.repo, "HEAD", [sys.executable], self.pool)
        self.assertEqual(list(self.pool.iterdir()), [])

    def test_failed_dispatch_preserves(self):
        with self.assertRaises(FileNotFoundError):
            m.run(self.repo, self.sha, [str(self.root / "missing")], self.pool)
        self.assertEqual(len(list(self.pool.glob("*/checkout"))), 1)

    def test_git_environment_isolation(self):
        with patch.dict(os.environ, {"GIT_DIR": str(self.root / "missing")}):
            self.assertEqual(self.run_code("pass"), 0)
        self.assertEqual(list(self.pool.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
