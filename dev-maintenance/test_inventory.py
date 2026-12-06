import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import inventory as m


class InventoryTests(unittest.TestCase):
    def test_records_and_spaces(self):
        path = os.fsencode(os.path.abspath("checkout with spaces"))
        rows = m.parse_worktrees(b"worktree " + path + b"\0HEAD abc\0branch refs/heads/main\0\0worktree " + path + b"-two\0HEAD def\0detached\0locked reason\0\0")
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[1]["flags"], ["detached", "locked"])
        self.assertEqual(rows[0]["path"], os.fsdecode(path))

    def test_invalid_records(self):
        for raw in (b"garbage\0\0", b"worktree relative\0\0", b"worktree /missing-terminator\0"):
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                m.parse_worktrees(raw)

    def test_git_failure_not_empty_success(self):
        with patch.object(m, "command", return_value={"status": "unavailable"}):
            self.assertEqual(m.worktree_inventory(".")["status"], "unavailable")

    def test_real_git_worktree(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            def git(*args):
                env = {k: v for k, v in os.environ.items() if not k.upper().startswith("GIT_")}
                subprocess.run(["git", *args], cwd=root, env=env, check=True, capture_output=True)
            git("init", "-q")
            git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--allow-empty", "-qm", "test")
            other = Path(tmp) / "other space"
            git("worktree", "add", "--detach", str(other))
            (other / "keep").write_text("preserve")
            result = m.worktree_inventory(root)
            self.assertEqual(result["status"], "ok")
            self.assertEqual(len(result["worktrees"]), 2)
            self.assertTrue(all(x["disposal"] == "not_authorized_by_inventory" for x in result["worktrees"]))
            self.assertEqual((other / "keep").read_text(), "preserve")

    def test_docker_read_only(self):
        with patch.object(m, "command", side_effect=[{"status": "ok", "output": b"desktop-linux\n"}, {"status": "ok", "output": b'{"Type":"Images","Size":"2GB"}\n'}]) as call:
            result = m.docker_inventory(".")
        self.assertEqual(result["context"], "desktop-linux")
        self.assertEqual(result["disposal"], "not_authorized_by_inventory")
        self.assertEqual(call.call_args_list[1].args[0], ["docker", "system", "df", "--format", "{{json .}}"])

    def test_invalid_docker_output(self):
        with patch.object(m, "command", side_effect=[{"status": "ok", "output": b"default\n"}, {"status": "ok", "output": b"invalid"}]):
            self.assertEqual(m.docker_inventory(".")["status"], "unavailable")

    def test_timeout_not_success(self):
        with patch.object(m.subprocess, "run", side_effect=subprocess.TimeoutExpired("git", 30)):
            self.assertEqual(m.command(["git"], ".")["status"], "unavailable")


if __name__ == "__main__":
    unittest.main()
