"""Offline tests for scripts/pin-drift-issue.py. No network is used: a fake stands in for the GitHub API."""

from datetime import datetime, timezone
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

SCRIPT = Path(__file__).with_name("pin-drift-issue.py")
SPEC = importlib.util.spec_from_file_location("pin_drift_issue", SCRIPT)
drift = importlib.util.module_from_spec(SPEC)
assert SPEC.loader
SPEC.loader.exec_module(drift)

PIN = "d8452f85de5887ea20a6bed4a20c79f641682170"
DEV = "4cba9d5a828c16cd4b6905a7cab3fcdac2c3848e"
RUNE = "https://github.com/anomalyco/rune"
REPO = "wink-/rune-factory"
NOW = datetime(2026, 12, 22, 7, 0, 11, tzinfo=timezone.utc)
ISSUES = f"/repos/{REPO}/issues"


def report(status: str, ahead=None, behind=0) -> dict:
    return {
        "status": status,
        "canonical_rev": PIN,
        "max_ahead": 250,
        "issues": [],
        "upstream": {
            "sha": DEV if status != "error" else None,
            "ahead_by": ahead,
            "behind_by": behind if status != "error" else None,
            "compare_url": f"{RUNE}/compare/{PIN}...{DEV}" if status != "error" else None,
        },
    }


def issue(number: int, *, marker: bool = True, pull: bool = False) -> dict:
    item = {"number": number, "title": "old title", "body": ("x\n" + drift.MARKER + "\n") if marker else "no marker", "state": "open"}
    if pull:
        item["pull_request"] = {"url": "ignored"}
    return item


class FakeGitHub:
    """Answers the requests the script makes, and remembers every call."""

    def __init__(self, open_items=(), refuse: str | None = None, commit_date: str = "2026-12-19T16:05:34Z") -> None:
        self.open_items = list(open_items)
        self.refuse = refuse
        self.commit_date = commit_date
        self.calls: list[tuple[str, str, object]] = []
        self.next_number = 20

    def request(self, method: str, path: str, data=None):
        self.calls.append((method, path, data))
        if self.refuse and method in self.refuse:
            raise drift.Issue(f"GitHub API {method} {path}: 403 Resource not accessible")
        if method == "GET" and path.startswith(ISSUES + "?"):
            return self.open_items[:100]
        if method == "GET" and path == f"/repos/anomalyco/rune/commits/{PIN}":
            return {"commit": {"committer": {"date": self.commit_date}}}
        if method == "POST" and path == ISSUES:
            self.next_number += 1
            return {"number": self.next_number}
        if method == "PATCH":
            return {"number": int(path.rsplit("/", 1)[1])}
        return {}

    def writes(self) -> list[tuple[str, str, object]]:
        return [call for call in self.calls if call[0] != "GET"]


class DriftIssueTests(unittest.TestCase):
    def apply(self, github, state: dict, *, dry_run: bool = False) -> tuple[int, list[str]]:
        return drift.apply(github, REPO, state, rune="anomalyco/rune", server="https://github.com", now=NOW, commit="0123456789abcdef", dry_run=dry_run)

    def test_drift_opens_one_issue_when_there_is_none(self):
        github = FakeGitHub()
        code, notes = self.apply(github, report("drift", ahead=2106))
        self.assertEqual(code, 0)
        self.assertEqual([call[:2] for call in github.writes()], [("POST", ISSUES)])
        method, path, data = github.writes()[0]
        self.assertEqual(data["title"], f"Rune pin drift: upstream `dev` is 2,106 commits ahead of the pin `d8452f85`")
        for expected in (drift.MARKER, f"`{PIN}`, committed 2026-12-19, 2 days old", f"`{DEV}`", "2,106 commits ahead", f"{RUNE}/compare/{PIN}...{DEV}", "more than 250 commits ahead", "re-evaluation gate on Windows](https://github.com/wink-/rune-factory/blob/main/docs/rune-pins.md#re-evaluation-gate-windows-after-a-bump)", "at commit `0123456`"):
            self.assertIn(expected, data["body"])
        self.assertEqual(notes[-1], "opened #21: " + data["title"])

    def test_drift_edits_the_open_issue_in_place(self):
        github = FakeGitHub([issue(12)])
        code, notes = self.apply(github, report("drift", ahead=2106, behind=3))
        self.assertEqual(code, 0)
        self.assertEqual([call[:2] for call in github.writes()], [("PATCH", ISSUES + "/12")])
        self.assertIn("2,106 commits ahead of and 3 commits behind the pin `d8452f85`", github.writes()[0][2]["title"])
        self.assertIn(", 3 commits behind", github.writes()[0][2]["body"])
        self.assertEqual(notes[-1], "edited #12: " + github.writes()[0][2]["title"])

    def test_drift_without_a_distance_is_still_reported(self):
        github = FakeGitHub()
        code, _ = self.apply(github, report("drift"))
        self.assertEqual(code, 0)
        data = github.writes()[0][2]
        self.assertEqual(data["title"], "Rune pin drift: upstream `dev` has moved from the pin `d8452f85`")
        self.assertIn("commit distance unavailable", data["body"])

    def test_one_commit_is_singular(self):
        github = FakeGitHub()
        self.apply(github, report("drift", ahead=1))
        self.assertIn("is 1 commit ahead of the pin", github.writes()[0][2]["title"])

    def test_ok_closes_the_open_issue_with_a_comment(self):
        github = FakeGitHub([issue(12)])
        code, notes = self.apply(github, report("ok", ahead=19))
        self.assertEqual(code, 0)
        self.assertEqual([call[:2] for call in github.writes()], [("PATCH", ISSUES + "/12"), ("POST", ISSUES + "/12/comments")])
        self.assertEqual(github.writes()[0][2], {"state": "closed"})
        self.assertIn("no more than 250 commits ahead of the pin `d8452f85` (19 commits ahead)", github.writes()[1][2]["body"])
        self.assertEqual(notes[-1], "closed #12")

    def test_ok_with_no_issue_writes_nothing(self):
        github = FakeGitHub([issue(2, marker=False)])
        code, notes = self.apply(github, report("ok", ahead=0))
        self.assertEqual(code, 0)
        self.assertEqual(github.writes(), [])
        self.assertEqual(notes[-1], "the pin is within the threshold and no drift issue is open")

    def test_an_error_report_writes_nothing_and_fails(self):
        github = FakeGitHub([issue(12)])
        state = report("error")
        state["issues"] = ["pin.json: rev must be a full 40-character lowercase commit SHA"]
        code, notes = self.apply(github, state)
        self.assertEqual(code, 1)
        self.assertEqual(github.writes(), [])
        self.assertEqual(notes[0], "the check reported `error`; nothing was written")
        self.assertEqual(notes[1], "  pin.json: rev must be a full 40-character lowercase commit SHA")

    def test_dry_run_writes_nothing(self):
        for state, opening, expected in ((report("drift", ahead=2106), [], "would open an issue: Rune pin drift"), (report("drift", ahead=2106), [issue(12)], "would edit #12: Rune pin drift"), (report("ok"), [issue(12)], "would close #12")):
            with self.subTest(opening=opening, state=state["status"]):
                github = FakeGitHub(opening)
                code, notes = self.apply(github, state, dry_run=True)
                self.assertEqual(code, 0)
                self.assertEqual(github.writes(), [])
                self.assertTrue(notes[-1].startswith(expected), notes)

    def test_the_oldest_marked_issue_is_used_and_the_others_named(self):
        github = FakeGitHub([issue(30), issue(12, marker=False), issue(25)])
        code, notes = self.apply(github, report("drift", ahead=2106))
        self.assertEqual(code, 0)
        self.assertEqual(github.writes()[0][1], ISSUES + "/25")
        self.assertEqual(notes[1], "1 other open issue(s) carry the marker, #30; the oldest is used")

    def test_a_pull_request_with_the_marker_is_no_issue(self):
        github = FakeGitHub([issue(9, pull=True)])
        code, _ = self.apply(github, report("drift", ahead=2106))
        self.assertEqual(code, 0)
        self.assertEqual(github.writes()[0][:2], ("POST", ISSUES))

    def test_an_unknown_commit_date_is_said(self):
        github = FakeGitHub(commit_date=None)
        code, _ = self.apply(github, report("drift", ahead=2106))
        self.assertEqual(code, 0)
        self.assertIn(f"`{PIN}`, unknown", github.writes()[0][2]["body"])

    def test_a_refused_write_fails(self):
        # Creating and commenting are POSTs; editing and closing are PATCHes.
        for refuse, opening, status in (("POST", [], "drift"), ("POST", [issue(12)], "ok"), ("PATCH", [issue(12)], "drift"), ("PATCH", [issue(12)], "ok")):
            with self.subTest(refuse=refuse, status=status):
                github = FakeGitHub(opening, refuse=refuse)
                with self.assertRaises(drift.Issue):
                    self.apply(github, report(status, ahead=2106))
                # It stopped at the refusal: the refused write is the last one attempted.
                self.assertEqual(github.writes()[-1][0], refuse)

    def test_a_refused_comment_leaves_the_issue_closed(self):
        github = FakeGitHub([issue(12)], refuse="POST")
        with self.assertRaises(drift.Issue):
            self.apply(github, report("ok"))
        self.assertEqual(github.writes()[0][2], {"state": "closed"})

    def test_the_workflow_never_runs_twice_at_once(self):
        # Two runs that overlapped could both find no drift issue and each open one; the workflow queues them.
        workflow = (SCRIPT.parents[1] / ".github/workflows/rune-pin-drift.yml").read_text(encoding="utf-8")
        self.assertIn("\nconcurrency:\n  group: rune-pin-drift\n  cancel-in-progress: false\n", workflow)

    def reminder_step(self) -> str:
        workflow = (SCRIPT.parents[1] / ".github/workflows/rune-pin-drift.yml").read_text(encoding="utf-8")
        return next(block for block in workflow.split("\n      - ") if "pin-drift-issue.py" in block)

    def test_the_reminder_step_declares_the_bash_shell(self):
        # The step pipes the script into the step summary. The default shell of a step is `bash -e` without
        # pipefail, and a pipeline then has the status of `tee`; `shell: bash` adds pipefail.
        self.assertRegex(self.reminder_step(), r"(?m)^        shell: bash$")

    @unittest.skipIf(sys.platform == "win32" or not shutil.which("bash"), "the demonstration needs bash")
    def test_a_pipe_into_tee_masks_a_failure_unless_pipefail(self):
        # The step's own command line, with a script that fails, under the default shell and under `shell: bash`.
        run = re.search(r"(?m)^        run: (.*)$", self.reminder_step()).group(1)
        with tempfile.TemporaryDirectory() as tmp:
            stub = Path(tmp) / "python"
            stub.write_text("#!/bin/sh\necho 'error: the reminder failed' >&2\nexit 1\n", encoding="utf-8")
            stub.chmod(0o755)
            env = dict(os.environ, PATH=tmp + os.pathsep + os.environ.get("PATH", ""), DRY_RUN="false", GITHUB_STEP_SUMMARY=str(Path(tmp) / "summary.md"))
            masked = subprocess.run(["bash", "-e", "-c", run], env=env, capture_output=True, encoding="utf-8", errors="replace")
            propagated = subprocess.run(["bash", "-eo", "pipefail", "-c", run], env=env, capture_output=True, encoding="utf-8", errors="replace")
        self.assertEqual(masked.returncode, 0, "the default shell no longer masks a failure, so this demonstration needs a new premise")
        self.assertEqual(propagated.returncode, 1)
        self.assertIn("error: the reminder failed", propagated.stderr)

    def test_the_rune_repository_comes_from_the_compare_link(self):
        self.assertEqual(drift.rune_repository(report("drift")), "anomalyco/rune")
        self.assertEqual(drift.rune_repository(report("error")), "anomalyco/rune")

    def test_main_reads_the_report_and_dry_runs(self):
        import contextlib
        import io
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "report.json"
            path.write_text(json.dumps(report("drift", ahead=2106)), encoding="utf-8")
            github = FakeGitHub()
            out = io.StringIO()
            with mock.patch.object(drift, "GitHub", return_value=github), contextlib.redirect_stdout(out):
                code = drift.main([str(path), "--dry-run"])
            self.assertEqual(code, 0)
            self.assertEqual(github.writes(), [])
            self.assertIn("would open an issue", out.getvalue())

    def test_main_fails_on_a_report_it_cannot_read(self):
        import contextlib
        import io
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(drift.main(["no-such-report.json"]), 1)


if __name__ == "__main__":
    unittest.main()
