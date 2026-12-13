"""Portable isolation and matrix tests. The fake runner never launches a GUI."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import rune_capture as capture


class CaptureTests(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.out = self.root / "result"
        self.argv = ["--rf", sys.executable, "--exe", sys.executable, "--out", str(self.out),
                     "--scenes", "a", "b", "c", "d", "e", "f", "--themes", "light", "dark",
                     "--sizes", "820x680", "1180x740", "1440x860", "--scale", "1",
                     "--settle", "on", "--unset", "RF_SECRET", "--data-env", "MY_DATA"]

    def test_child_cannot_overwrite_ambient_sentinel_via_redirected_variable(self):
        path = self.root / "preset"
        path.write_text("original")
        code = ("import os,pathlib; d=pathlib.Path(os.environ['LOCALAPPDATA']); "
                "(d/'preset').write_text('test'); print(d)")
        env = dict(os.environ, LOCALAPPDATA=str(self.root))
        actual = subprocess.check_output(
            [sys.executable, "-B", str(Path(__file__).with_name("isolated_test.py")),
             "--", sys.executable, "-c", code], env=env, text=True).strip()
        self.assertEqual(path.read_text(), "original")
        self.assertNotEqual(Path(actual), self.root)
        self.assertFalse(Path(actual).exists())

    def test_preview_is_read_only_and_checks_all_cases(self):
        preview = StringIO()
        with patch("subprocess.run") as run, redirect_stdout(preview):
            self.assertEqual(capture.execute(capture.parse(self.argv)), 0)
            run.assert_not_called()
        self.assertFalse(self.out.exists())
        commands = [json.loads(line) for line in preview.getvalue().splitlines()]
        self.assertEqual(len(commands), 73)
        self.assertEqual(commands[0][1], "--tree")
        self.assertEqual(commands[1][1], "--snap")
        self.assertEqual(commands[-1][1:3], ["audit", "all"])

    def run_matrix(self, failure=None):
        scratch = []

        def fake(cmd, *, env, **kwargs):
            self.assertNotIn("RF_SECRET", env)
            self.assertTrue(Path(env["MY_DATA"]).is_dir())
            scratch.append(Path(env["TEMP"]))
            if cmd[1] == "audit":
                stems = sorted(p.stem for p in Path(cmd[4]).glob("*.json"))
                self.assertEqual(len(stems), 36)
                output = dict(ok=True, findings=0, groups=[], scenes={s: {} for s in stems})
                return subprocess.CompletedProcess(cmd, 0, json.dumps(output).encode())
            self.assertIn("--settle", cmd)
            path = Path(cmd[2])
            size = list(map(int, cmd[cmd.index("--size")+1].split("x")))
            if cmd[1] == "--tree":
                if failure == "interrupt":
                    raise KeyboardInterrupt
                if failure == "missing":
                    return subprocess.CompletedProcess(cmd, 0)
                if failure == "resize":
                    size[0] += 1
                path.write_text(json.dumps(dict(viewport=size, dark_system="dark" in cmd, scale=1)))
            else:
                self.assertEqual(cmd[1], "--snap")
                path.write_bytes(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" + struct.pack(">II", *size)
                                 + b"IEND\xaeB\x60\x82")
            return subprocess.CompletedProcess(cmd, 0)

        with patch.dict(os.environ, RF_SECRET="sensitive"), patch("subprocess.run", side_effect=fake):
            try:
                with redirect_stdout(StringIO()):
                    capture.execute(capture.parse(self.argv + ["--run"]))
            finally:
                self.assertTrue(scratch)
                self.assertFalse(any(p.exists() for p in scratch))

    def test_complete_then_refuse_overwrite(self):
        self.run_matrix()
        self.assertEqual(len(json.loads((self.out / "audit.json").read_text())["scenes"]), 36)
        with self.assertRaises(FileExistsError):
            capture.execute(capture.parse(self.argv + ["--run"]))

    def test_interruption_and_invalid_inputs(self):
        for error, kind in (("interrupt", KeyboardInterrupt), ("missing", OSError), ("resize", ValueError)):
            self.out = self.root / error
            self.argv[self.argv.index("--out")+1] = str(self.out)
            with self.assertRaises(kind):
                self.run_matrix(error)
            meta = json.loads((self.out / "manifest.json").read_text())
            self.assertEqual(meta["status"], "interrupted" if error == "interrupt" else "failed")
            self.assertEqual(meta["cases"]["a-820x680-light"]["status"], meta["status"])
            self.assertEqual(meta["cases"]["f-1440x860-dark"]["status"], "pending")
            self.assertFalse((self.out / "audit.json").exists())


if __name__ == "__main__":
    unittest.main()
