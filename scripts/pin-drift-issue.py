#!/usr/bin/env python3
"""Keep one issue up to date with how far upstream Rune has moved from the pinned commit.

Reads the JSON report of ``check-rune-pins.py --upstream-ref dev`` and acts on its verdict:

- ``drift``: open the drift issue, or edit the one that is open. Its title and body carry the distance,
  the pin's age and the compare link. There is one such issue, found by a marker in its body.
- ``ok``: close it, with a comment, when it is open.
- ``error``: nothing is written and the exit status is 1, so a broken check is not taken for a quiet week.

The issue reminds. It does not bump a pin, and it is not the Windows re-evaluation gate.

Exit status: 0 when the issue matches the report, 1 when the report is an error or GitHub refused a request.
With ``--dry-run`` nothing is written, and what would have been is printed. Needs Python 3.11 or later.
The repository is read from ``GITHUB_REPOSITORY`` and the token from ``GITHUB_TOKEN``.
"""

import argparse
from datetime import datetime, timezone
import json
import os
import sys
import urllib.error
import urllib.request
from typing import Any

MARKER = "<!-- rune-factory: rune-pin-drift -->"
WORKFLOW = "Rune pin drift"


class Issue(Exception):
    """A failure that should be reported without a traceback."""


class GitHub:
    """What this script needs of the REST API: one method, so a test can stand in for it."""

    def __init__(self, token: str | None, api: str = "https://api.github.com") -> None:
        self.api = api.rstrip("/")
        self.headers = {
            "Accept": "application/vnd.github+json",
            "User-Agent": "rune-factory-pin-drift",
            "X-GitHub-Api-Version": "2022-11-28",
        }
        if token:
            self.headers["Authorization"] = f"Bearer {token}"

    def request(self, method: str, path: str, data: dict[str, Any] | None = None) -> Any:
        body = json.dumps(data).encode("utf-8") if data is not None else None
        headers = dict(self.headers)
        if body is not None:
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(self.api + path, data=body, method=method, headers=headers)
        try:
            with urllib.request.urlopen(request, timeout=20) as response:
                text = response.read().decode("utf-8")
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace")[:300]
            raise Issue(f"GitHub API {method} {path}: {error.code} {detail}") from error
        except (urllib.error.URLError, TimeoutError, OSError) as error:
            raise Issue(f"GitHub API {method} {path}: {error}") from error
        return json.loads(text) if text.strip() else None


def count(number: int, thing: str) -> str:
    return f"{number:,} {thing}{'' if number == 1 else 's'}"


def drift_issue(github: Any, repository: str) -> tuple[dict[str, Any] | None, list[int]]:
    """The open issue that carries the marker, and the numbers of any others that do."""
    found: list[dict[str, Any]] = []
    page = 1
    while True:
        items = github.request("GET", f"/repos/{repository}/issues?state=open&per_page=100&page={page}")
        found.extend(item for item in items if "pull_request" not in item and MARKER in (item.get("body") or ""))
        if len(items) < 100:
            break
        page += 1
    found.sort(key=lambda item: item["number"])
    return (found[0] if found else None), [item["number"] for item in found[1:]]


def pin_age(github: Any, rune: str, pin: str | None, now: datetime) -> str:
    """When the pinned commit was made, and how many days ago."""
    if not pin:
        return "unknown"
    try:
        commit = github.request("GET", f"/repos/{rune}/commits/{pin}")
        date = datetime.fromisoformat(commit["commit"]["committer"]["date"].replace("Z", "+00:00"))
    except (Issue, AttributeError, KeyError, TypeError, ValueError):
        return "unknown"
    days = max(0, (now - date).days)
    return f"committed {date:%Y-%m-%d}, {count(days, 'day')} old"


def facts(report: dict[str, Any], github: Any, rune: str, now: datetime) -> dict[str, Any]:
    """What the issue says, from the report."""
    upstream = report.get("upstream") or {}
    ahead, behind = upstream.get("ahead_by"), upstream.get("behind_by")
    distance = "commit distance unavailable" if not isinstance(ahead, int) else f"{count(ahead, 'commit')} ahead"
    if isinstance(ahead, int) and isinstance(behind, int) and behind:
        distance += f", {count(behind, 'commit')} behind"
    return {
        "pin": report.get("canonical_rev"),
        "pin_age": pin_age(github, rune, report.get("canonical_rev"), now),
        "sha": upstream.get("sha"),
        "ahead": ahead if isinstance(ahead, int) else None,
        "behind": behind if isinstance(behind, int) and behind else 0,
        "distance": distance,
        "compare": upstream.get("compare_url"),
        "threshold": report.get("max_ahead"),
    }


def title(seen: dict[str, Any]) -> str:
    pin = (seen["pin"] or "?")[:8]
    if seen["ahead"] is None:
        moved = f"has moved from the pin `{pin}`"
    else:
        moved = f"is {count(seen['ahead'], 'commit')} ahead of" + (f" and {count(seen['behind'], 'commit')} behind" if seen["behind"] else "")
        moved += f" the pin `{pin}`"
    return f"Rune pin drift: upstream `dev` {moved}"


def body(seen: dict[str, Any], repository: str, server: str, checked: str, commit: str) -> str:
    gate = f"{server}/{repository}/blob/main/docs/rune-pins.md#re-evaluation-gate-windows-after-a-bump"
    compare = seen["compare"] or "unavailable"
    return "\n".join(
        [
            MARKER,
            "Upstream Rune `dev` has moved from the commit this repository pins.",
            "",
            "| | |",
            "| --- | --- |",
            f"| Pin | `{seen['pin']}`, {seen['pin_age']} |",
            f"| Upstream `dev` | `{seen['sha']}` |",
            f"| Distance | {seen['distance']} |",
            f"| Compare | {compare} |",
            "",
            f"The `{WORKFLOW}` workflow checks this every Monday at 07:00 UTC and edits this issue in place while `dev` is"
            f" more than {seen['threshold']} commits ahead of the pin or has diverged from it. It closes the issue when"
            " neither is true.",
            "",
            "It is a reminder, not a gate: a pin bump needs the [re-evaluation gate on Windows](" + gate + "), and the"
            " standing rule is that any Rune pin bump triggers a re-evaluation.",
            "",
            f"Checked {checked} at commit `{commit[:7]}` of this repository.",
        ]
    )


def closing(seen: dict[str, Any]) -> str:
    return (
        f"Upstream `dev` is no more than {seen['threshold']} commits ahead of the pin `{(seen['pin'] or '?')[:8]}`"
        f" ({seen['distance']}). Closing; the `{WORKFLOW}` workflow keeps checking every Monday."
    )


def apply(github: Any, repository: str, report: dict[str, Any], *, rune: str, server: str, now: datetime, commit: str, dry_run: bool) -> tuple[int, list[str]]:
    """Make the drift issue match the report. Returns (exit status, what was done, one line each)."""
    status = report.get("status")
    if status not in ("ok", "drift"):
        return 1, [f"the check reported `{status}`; nothing was written"] + [f"  {line}" for line in report.get("issues", [])]
    current, others = drift_issue(github, repository)
    seen = facts(report, github, rune, now)
    notes = [f"pin `{(seen['pin'] or '?')[:8]}`, {seen['pin_age']}; upstream `dev` `{(seen['sha'] or '?')[:8]}`: {seen['distance']}"]
    if others:
        notes.append(f"{len(others)} other open issue(s) carry the marker, #{', #'.join(map(str, others))}; the oldest is used")
    checked = now.strftime("%Y-%m-%dT%H:%M:%SZ")
    if status == "drift":
        data = {"title": title(seen), "body": body(seen, repository, server, checked, commit)}
        if current is None:
            if dry_run:
                notes.append("would open an issue: " + data["title"])
            else:
                created = github.request("POST", f"/repos/{repository}/issues", data)
                notes.append(f"opened #{created['number']}: {data['title']}")
        elif dry_run:
            notes.append(f"would edit #{current['number']}: " + data["title"])
        else:
            github.request("PATCH", f"/repos/{repository}/issues/{current['number']}", data)
            notes.append(f"edited #{current['number']}: " + data["title"])
    elif current is None:
        notes.append("the pin is within the threshold and no drift issue is open")
    elif dry_run:
        notes.append(f"would close #{current['number']}")
    else:
        # Closed first: an issue closed without its comment is harmless, a comment about closing on an open one is not.
        github.request("PATCH", f"/repos/{repository}/issues/{current['number']}", {"state": "closed"})
        github.request("POST", f"/repos/{repository}/issues/{current['number']}/comments", {"body": closing(seen)})
        notes.append(f"closed #{current['number']}")
    return 0, notes


def rune_repository(report: dict[str, Any]) -> str:
    """`owner/name` of the Rune repository, from the compare link of the report."""
    compare = (report.get("upstream") or {}).get("compare_url") or ""
    parts = compare.removeprefix("https://github.com/").split("/")
    return "/".join(parts[:2]) if len(parts) > 2 else "anomalyco/rune"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Keep one issue up to date with how far upstream Rune has moved from the pinned commit.")
    parser.add_argument("report", help="the JSON report of scripts/check-rune-pins.py --upstream-ref dev --json")
    parser.add_argument("--dry-run", action="store_true", help="print what would be written and write nothing")
    args = parser.parse_args(argv)
    try:
        report = json.loads(open(args.report, encoding="utf-8").read())
    except (OSError, json.JSONDecodeError) as error:
        print(f"error: cannot read the report {args.report}: {error}", file=sys.stderr)
        return 1
    repository = os.environ.get("GITHUB_REPOSITORY", "wink-/rune-factory")
    github = GitHub(os.environ.get("GITHUB_TOKEN"), os.environ.get("GITHUB_API_URL", "https://api.github.com"))
    try:
        code, notes = apply(
            github,
            repository,
            report,
            rune=rune_repository(report),
            server=os.environ.get("GITHUB_SERVER_URL", "https://github.com"),
            now=datetime.now(timezone.utc),
            commit=os.environ.get("GITHUB_SHA", "unknown"),
            dry_run=args.dry_run,
        )
    except Issue as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print("\n".join(notes))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
