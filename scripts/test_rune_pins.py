"""Offline tests for scripts/check-rune-pins.py. No network is used."""

from contextlib import redirect_stderr, redirect_stdout
import importlib.util
from io import StringIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name("check-rune-pins.py")
SPEC = importlib.util.spec_from_file_location("check_rune_pins", SCRIPT)
check = importlib.util.module_from_spec(SPEC)
assert SPEC.loader
SPEC.loader.exec_module(check)

PIN = "a" * 40
OTHER = "b" * 40
CARGO = "c" * 40


def pin_json(rev: str) -> str:
    return json.dumps(
        {
            "repo": "https://github.com/anomalyco/rune",
            "rev": rev,
            "required_patches": ["naga", "parley_engine", "sctk-adwaita", "wgpu-hal", "winit"],
        }
    )


def cargo_text(rev: str) -> str:
    return (
        'rune = { git = "https://github.com/anomalyco/rune", rev = "' + rev + '" }\n'
        'winit = { git = "https://github.com/anomalyco/rune", rev = "' + rev + '" }\n'
    )


def lock_text(rev: str) -> str:
    return 'source = "git+https://github.com/anomalyco/rune?rev=' + rev + "#" + rev + '"\n'


def make_repo(root: Path, *, component_rev: str = PIN, cargo_rev: str = PIN, invalid_pin: bool = False) -> None:
    template = root / "templates/desktop-app/crates/pulse-studio"
    components = root / "components"
    template.mkdir(parents=True)
    components.mkdir(parents=True)
    (template / ".rune-pin.json").write_text(pin_json("not-a-sha" if invalid_pin else PIN), encoding="utf-8")
    (components / ".rune-pin.json").write_text(pin_json(component_rev), encoding="utf-8")
    (template / "Cargo.toml").write_text(cargo_text(cargo_rev), encoding="utf-8")
    (components / "Cargo.toml").write_text(cargo_text(cargo_rev), encoding="utf-8")
    for path in (
        root / "Cargo.lock",
        components / "Cargo.lock",
        root / "templates/desktop-app/Cargo.lock",
        template / "Cargo.lock",
    ):
        path.write_text(lock_text(cargo_rev), encoding="utf-8")


class PinCheckTests(unittest.TestCase):
    def run_check(self, root: Path, *args: str) -> tuple[int, dict]:
        output = StringIO()
        with redirect_stdout(output), redirect_stderr(StringIO()):
            code = check.main(["--root", str(root), "--json", *args])
        return code, json.loads(output.getvalue())

    def test_consistent_pins_offline(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            code, report = self.run_check(root, "--offline")
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "skipped")
            self.assertEqual(report["canonical_rev"], PIN)
            self.assertEqual(report["issues"], [])
            self.assertEqual(report["cargo"]["rune_refs"], 8)

    def test_pin_mismatch_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root, component_rev=OTHER)
            code, report = self.run_check(root, "--offline")
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "error")
            self.assertTrue(any("differs from canonical" in issue for issue in report["issues"]))

    def test_cargo_rev_mismatch_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root, cargo_rev=CARGO)
            code, report = self.run_check(root, "--offline")
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "error")
            self.assertTrue(any("differs from canonical pin" in issue for issue in report["issues"]))

    def test_invalid_pin_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root, invalid_pin=True)
            code, report = self.run_check(root, "--offline")
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "error")
            self.assertTrue(any("full 40-character" in issue for issue in report["issues"]))

    def test_injected_same_sha_is_ok(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            code, report = self.run_check(root, "--offline", "--upstream-ref", PIN)
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "ok")
            self.assertTrue(report["upstream"]["same"])
            self.assertEqual(report["upstream"]["ahead_by"], 0)

    def test_injected_drift_warns_by_default_and_fails_strict(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            code, report = self.run_check(root, "--offline", "--upstream-ref", OTHER, "--upstream-ahead", "2100")
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "drift")
            self.assertFalse(report["ok"])
            self.assertTrue(report["warning"])
            self.assertEqual(report["upstream"]["ahead_by"], 2100)
            self.assertTrue(any("2100 commits ahead" in issue for issue in report["issues"]))
            code, report = self.run_check(
                root, "--offline", "--upstream-ref", OTHER, "--upstream-ahead", "2100", "--strict"
            )
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "drift")
            self.assertFalse(report["warning"])

    def test_threshold_allows_bounded_drift(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            code, report = self.run_check(
                root, "--offline", "--upstream-ref", OTHER, "--upstream-ahead", "5", "--max-ahead", "10"
            )
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "ok")
            self.assertFalse(report["warning"])
            code, report = self.run_check(
                root, "--offline", "--upstream-ref", OTHER, "--upstream-ahead", "5", "--max-ahead", "4", "--strict"
            )
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "drift")

    def test_offline_does_not_run_git(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            with patch("subprocess.run", side_effect=AssertionError("network call")):
                code, report = self.run_check(root, "--offline", "--upstream-ref", "dev")
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "skipped")

    def test_help_mentions_usage(self):
        output = StringIO()
        with redirect_stdout(output), self.assertRaises(SystemExit) as raised:
            check.main(["--help"])
        self.assertEqual(raised.exception.code, 0)
        self.assertIn("Check Rune Factory's Rune pins", output.getvalue())
        self.assertIn("--strict", output.getvalue())

    def test_rejects_negative_threshold(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_repo(root)
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit) as raised:
                check.main(["--root", str(root), "--max-ahead", "-1"])
            self.assertEqual(raised.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
