#!/usr/bin/env python3
"""Check Rune Factory's Rune pins for internal consistency and upstream drift.

The canonical pin is the desktop template's Studio pin, which generated projects copy. The
components workspace pin must match it, and every Rune ``rev`` in the Cargo manifests and
lockfiles must match that same full commit. Upstream drift is reported separately: Rune ``dev``
moves quickly, and a bump is a Windows re-evaluation gate, not something this script performs.

The Cargo files are read as TOML, never as lines. A dependency on the Rune repository is found
wherever Cargo lets one be declared (``dependencies``, ``dev-dependencies``,
``build-dependencies``, under ``workspace`` or a target, or as the replacement of a ``patch``
table), whether it is written on one line or as a table with ``rev`` on its own; a lockfile is
read by its ``[[package]]`` tables, by the ``rev`` of each source and by the commit that source
resolved to after the ``#``. What counts is the ``rev`` field: a comment holding a commit SHA is
nothing, and ``branch`` or ``tag`` is not a pin.

Examples:
  python scripts/check-rune-pins.py --offline
  python scripts/check-rune-pins.py --upstream-ref dev
  python scripts/check-rune-pins.py --upstream-ref <40-char-sha> --json
  python scripts/check-rune-pins.py --upstream-ref dev --max-ahead 250 --strict

Exit status: 0 for consistent pins (upstream drift is a warning unless --strict), 1 for a
consistency error or strict drift, 2 for a usage error. Tests use fixtures and never need network.
Needs Python 3.11 or later, for tomllib.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

try:
    import tomllib
except ImportError:  # Python before 3.11; named in the report rather than raised
    tomllib = None
from typing import Any

RUNE_REPO = "https://github.com/anomalyco/rune"
SHA_RE = re.compile(r"\b[0-9a-f]{40}\b")
FULL_SHA_RE = re.compile(r"^[0-9a-f]{40}$")
DEFAULT_PINS = (
    "templates/desktop-app/crates/pulse-studio/.rune-pin.json",
    "components/.rune-pin.json",
)
DEFAULT_CARGO = (
    "components/Cargo.toml",
    "templates/desktop-app/crates/pulse-studio/Cargo.toml",
    "Cargo.lock",
    "components/Cargo.lock",
    "templates/desktop-app/Cargo.lock",
    "templates/desktop-app/crates/pulse-studio/Cargo.lock",
)
CANONICAL_PIN = DEFAULT_PINS[0]


class Issue(Exception):
    """A check failure that should be reported without a traceback."""


def repo_url(value: str) -> str:
    return value.rstrip("/").removesuffix(".git")


def read_json(path: Path) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as error:
        raise Issue(f"{path}: pin file is missing") from error
    except json.JSONDecodeError as error:
        raise Issue(f"{path}: invalid JSON: {error}") from error


def load_pin(path: Path, expected_repo: str) -> dict[str, Any]:
    data = read_json(path)
    if not isinstance(data, dict):
        raise Issue(f"{path}: pin must be a JSON object")
    repo = data.get("repo")
    rev = data.get("rev")
    patches = data.get("required_patches", [])
    if not isinstance(repo, str) or repo_url(repo) != expected_repo:
        raise Issue(f"{path}: repo must be {expected_repo}")
    if not isinstance(rev, str) or not FULL_SHA_RE.fullmatch(rev):
        raise Issue(f"{path}: rev must be a full 40-character lowercase commit SHA")
    if not isinstance(patches, list) or not all(isinstance(item, str) and item for item in patches):
        raise Issue(f"{path}: required_patches must be an array of non-empty strings")
    if len(set(patches)) != len(patches):
        raise Issue(f"{path}: required_patches contains duplicates")
    return {
        "path": str(path),
        "repo": repo_url(repo),
        "rev": rev,
        "required_patches": patches,
    }


def load_pins(root: Path, pin_paths: list[str], canonical: str, expected_repo: str) -> tuple[list[dict[str, Any]], dict[str, Any], list[str]]:
    issues: list[str] = []
    pins: list[dict[str, Any]] = []
    canonical_path = (root / canonical).resolve()
    if canonical not in pin_paths:
        issues.append(f"canonical pin {canonical} is not in --pin list")
    for relative in pin_paths:
        path = (root / relative).resolve()
        try:
            pin = load_pin(path, expected_repo)
            pin["path"] = relative
            pins.append(pin)
        except Issue as error:
            issues.append(str(error))
    canonical_pin = next((pin for pin in pins if (root / pin["path"]).resolve() == canonical_path), None)
    if canonical_pin is None:
        return pins, {}, issues
    for pin in pins:
        if pin["rev"] != canonical_pin["rev"]:
            issues.append(f"{pin['path']}: rev {pin['rev']} differs from canonical {canonical_pin['rev']}")
        if pin["required_patches"] != canonical_pin["required_patches"]:
            issues.append(f"{pin['path']}: required_patches differ from canonical {canonical}")
    return pins, canonical_pin, issues


DEPENDENCY_SECTIONS = ("dependencies", "dev-dependencies", "build-dependencies")


class Ref:
    """One reference to the Rune repository: where it is declared, how it names its commit, and, for a
    lockfile package, the commit Cargo resolved it to (what follows the ``#`` of its source)."""

    __slots__ = ("where", "rev", "follows", "locked")

    def __init__(self, where: str, rev: str | None, follows: str | None, locked: str | None = None) -> None:
        self.where = where
        self.rev = rev
        self.follows = follows  # "branch dev" or "tag v1.0", when a name is followed instead of a revision
        self.locked = locked


def read_toml(path: Path) -> dict[str, Any]:
    if tomllib is None:
        raise Issue(f"{path}: reading TOML needs Python 3.11 or later; this is Python {sys.version.split()[0]}")
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as error:
        raise Issue(f"{path}: Cargo file is missing") from error
    except (OSError, UnicodeDecodeError) as error:
        raise Issue(f"{path}: cannot be read: {error}") from error
    except tomllib.TOMLDecodeError as error:
        raise Issue(f"{path}: invalid TOML: {error}") from error


def revision_of(spec: dict[str, Any]) -> tuple[str | None, str | None]:
    """The revision a dependency spec or a source names, and the branch or tag it follows instead."""
    rev = spec.get("rev")
    if not isinstance(rev, str):
        rev = None
    follows = None
    for key in ("branch", "tag"):
        value = spec.get(key)
        if isinstance(value, str):
            follows = f"{key} {value}"
    return rev, follows


def is_rune(url: str) -> bool:
    return repo_url(url) == RUNE_REPO


def query_of(text: str) -> dict[str, Any]:
    """The parameters of the query of a URL or of a lockfile source, in the shape of a dependency spec."""
    return {key: values[0] for key, values in urllib.parse.parse_qs(text).items()}


def dependency_refs(prefix: str, table: dict[str, Any]) -> list[Ref]:
    """The entries of a dependency table that pull their crate from the Rune repository."""
    refs: list[Ref] = []
    for name, spec in table.items():
        if isinstance(spec, dict) and isinstance(spec.get("git"), str) and is_rune(spec["git"]):
            rev, follows = revision_of(spec)
            refs.append(Ref(f"{prefix}{name}", rev, follows))
    return refs


def patch_refs(prefix: str, patch: dict[str, Any]) -> list[Ref]:
    """The references to the Rune repository in a ``[patch]`` table: a source that is the repository, and
    a replacement dependency pulled from it, whatever source that replacement patches."""
    refs: list[Ref] = []
    for source, replacements in patch.items():
        if not isinstance(source, str):
            continue
        base, _, query = source.partition("?")
        if is_rune(base):
            rev, follows = revision_of(query_of(query))
            refs.append(Ref(f"{prefix}{base}", rev, follows))
        if isinstance(replacements, dict):
            refs.extend(dependency_refs(f"{prefix}{base}.", replacements))
    return refs


def manifest_refs(doc: dict[str, Any]) -> list[Ref]:
    """Every dependency on the Rune repository a manifest declares, with the table it is declared in."""
    refs: list[Ref] = []
    roots = [("", doc), ("workspace.", doc.get("workspace"))]
    targets = doc.get("target")
    if isinstance(targets, dict):
        roots.extend((f"target.{name}.", table) for name, table in targets.items())
    for prefix, root in roots:
        if not isinstance(root, dict):
            continue
        for section in DEPENDENCY_SECTIONS:
            table = root.get(section)
            if isinstance(table, dict):
                refs.extend(dependency_refs(f"{prefix}{section}.", table))
        patch = root.get("patch")
        if isinstance(patch, dict):
            refs.extend(patch_refs(f"{prefix}patch.", patch))
    return refs


def lockfile_refs(doc: dict[str, Any]) -> list[Ref]:
    """Every package a lockfile locks to the Rune repository, by its source."""
    refs: list[Ref] = []
    packages = doc.get("package")
    for package in packages if isinstance(packages, list) else []:
        if not isinstance(package, dict) or not isinstance(package.get("source"), str):
            continue
        source = package["source"]
        # `git+https://github.com/anomalyco/rune?rev=<sha>` and, after a `#`, the commit Cargo resolved to.
        if not source.startswith("git+"):
            continue
        url, _, query = source[4:].partition("#")[0].partition("?")
        if not is_rune(url):
            continue
        locked = source.rpartition("#")[2] or None
        rev, follows = revision_of(query_of(query))
        name = package.get("name", "?")
        version = package.get("version", "?")
        refs.append(Ref(f"package {name} {version}", rev, follows, locked))
    return refs


def cargo_rune_refs(path: Path) -> list[Ref]:
    """The references to the Rune repository in one Cargo file, read as TOML."""
    doc = read_toml(path)
    return lockfile_refs(doc) if path.name.endswith(".lock") else manifest_refs(doc)


def check_cargo(root: Path, cargo_paths: list[str], canonical_rev: str | None) -> tuple[list[dict[str, Any]], int, list[str]]:
    issues: list[str] = []
    files: list[dict[str, Any]] = []
    total = 0
    for relative in cargo_paths:
        path = root / relative
        if not path.is_file():
            issues.append(f"{relative}: Cargo file is missing")
            continue
        try:
            refs = cargo_rune_refs(path)
        except Issue as error:
            issues.append(str(error))
            continue
        files.append({"path": relative, "rune_refs": len(refs)})
        for ref in refs:
            total += 1
            # A source with no query names its commit after the `#`.
            rev = ref.rev if ref.rev is not None or ref.follows is not None else ref.locked
            if rev is None and ref.follows is None:
                issues.append(f"{relative}: {ref.where} names no revision: carry the pin as rev")
                continue
            if rev is None:
                issues.append(f"{relative}: {ref.where} follows {ref.follows}, not a full commit SHA")
            elif not FULL_SHA_RE.fullmatch(rev):
                issues.append(
                    f"{relative}: {ref.where}: Rune rev {rev} is not a full 40-character lowercase commit SHA"
                )
            elif ref.follows is not None:
                issues.append(f"{relative}: {ref.where} gives a rev and {ref.follows}; keep the rev alone")
            elif canonical_rev is not None and rev != canonical_rev:
                issues.append(f"{relative}: {ref.where}: Rune rev {rev} differs from canonical pin {canonical_rev}")
            # What a lockfile resolved to is what gets built, so it must be the pin even where the rev is.
            locked = ref.locked
            if locked is None or ref.follows is not None or locked == rev:
                continue
            if not FULL_SHA_RE.fullmatch(locked):
                issues.append(
                    f"{relative}: {ref.where} is locked to {locked}, not a full 40-character lowercase commit SHA"
                )
            elif canonical_rev is not None and locked != canonical_rev:
                issues.append(f"{relative}: {ref.where} is locked to {locked}, not the canonical pin {canonical_rev}")
    if total == 0:
        issues.append("no Rune references found in the checked Cargo files")
    return files, total, issues


def resolve_ref(ref: str, repo: str, offline: bool) -> tuple[str | None, str, str | None]:
    """Return (sha, source, error). A full SHA is usable offline; a branch needs git ls-remote."""
    if FULL_SHA_RE.fullmatch(ref):
        return ref, "injected", None
    if offline:
        return None, "skipped", None
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0")
    for candidate in (f"refs/heads/{ref}", f"refs/tags/{ref}", ref):
        try:
            result = subprocess.run(
                ["git", "ls-remote", "--exit-code", repo, candidate],
                text=True,
                capture_output=True,
                env=env,
                timeout=30,
                check=False,
            )
        except (OSError, subprocess.SubprocessError) as error:
            return None, "error", f"cannot read Rune ref {ref}: {error}"
        if result.returncode == 0:
            sha = result.stdout.split()[0] if result.stdout.split() else ""
            if FULL_SHA_RE.fullmatch(sha):
                return sha, "git", None
    return None, "error", f"cannot read Rune ref {ref}: not found"


def github_compare(pin: str, upstream: str, repo: str) -> tuple[int | None, int | None, str | None]:
    name = repo.removeprefix("https://github.com/")
    url = f"https://api.github.com/repos/{name}/compare/{pin}...{upstream}"
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "rune-factory-pin-check"}
    token = os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(url, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            data = json.loads(response.read().decode("utf-8"))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as error:
        return None, None, f"cannot read GitHub compare {url}: {error}"
    ahead = data.get("ahead_by")
    behind = data.get("behind_by")
    if not isinstance(ahead, int) or not isinstance(behind, int):
        return None, None, f"GitHub compare {url} did not return ahead_by/behind_by"
    return ahead, behind, None


def build_report(args: argparse.Namespace) -> tuple[dict[str, Any], int]:
    root = Path(args.root).resolve()
    expected_repo = repo_url(args.repo)
    pin_paths = args.pin or list(DEFAULT_PINS)
    cargo_paths = args.cargo or list(DEFAULT_CARGO)
    pins, canonical_pin, issues = load_pins(root, pin_paths, args.canonical, expected_repo)
    canonical_rev = canonical_pin.get("rev") if canonical_pin else None
    cargo_files, cargo_refs, cargo_issues = check_cargo(root, cargo_paths, canonical_rev)
    issues.extend(cargo_issues)

    upstream: dict[str, Any] = {"ref": args.upstream_ref, "sha": None, "same": None, "ahead_by": None, "behind_by": None, "source": "skipped"}
    drift = False
    if args.upstream_ref:
        sha, source, error = resolve_ref(args.upstream_ref, args.repo, args.offline)
        upstream["source"] = source
        if error:
            issues.append(error)
        elif sha:
            upstream["sha"] = sha
            upstream["compare_url"] = f"{RUNE_REPO}/compare/{canonical_rev}...{sha}" if canonical_rev else None
            upstream["same"] = bool(canonical_rev and canonical_rev == sha)
            if canonical_rev and canonical_rev != sha:
                drift = True
                if args.upstream_ahead is not None:
                    upstream["ahead_by"] = args.upstream_ahead
                    upstream["source"] = "injected-count"
                elif args.offline:
                    upstream["source"] = "skipped-count"
                else:
                    ahead, behind, api_error = github_compare(canonical_rev, sha, args.repo)
                    upstream["ahead_by"] = ahead
                    upstream["behind_by"] = behind
                    if api_error:
                        issues.append(f"upstream compare unavailable: {api_error}")
            elif canonical_rev:
                upstream["ahead_by"] = 0
                upstream["behind_by"] = 0
    else:
        upstream["source"] = "skipped"

    ahead = upstream["ahead_by"]
    # A different SHA with zero commits ahead is a divergent/rewritten ref, not a current pin.
    beyond = drift and (ahead is None or ahead == 0 or ahead > args.max_ahead or (upstream["behind_by"] or 0) > 0)
    if beyond and ahead is not None:
        issues.append(
            f"upstream {args.upstream_ref} is {ahead} commits ahead of pin {canonical_rev}; max-ahead is {args.max_ahead}"
        )
    elif beyond:
        issues.append(
            f"upstream {args.upstream_ref} ({upstream['sha']}) differs from pin {canonical_rev}; commit distance unavailable"
        )

    consistency_errors = [issue for issue in issues if not issue.startswith("upstream ")]
    if consistency_errors:
        status = "error"
        exit_code = 1
    elif beyond:
        status = "drift"
        exit_code = 1 if args.strict else 0
    elif args.upstream_ref and upstream["source"] == "skipped":
        status = "skipped"
        exit_code = 0
    else:
        status = "ok"
        exit_code = 0
    warning = beyond and not consistency_errors and not args.strict
    report = {
        "ok": status in ("ok", "skipped"),
        "status": status,
        "warning": warning,
        "canonical_pin": args.canonical,
        "canonical_rev": canonical_rev,
        "pins": pins,
        "cargo": {"files": cargo_files, "rune_refs": cargo_refs},
        "upstream": upstream,
        "max_ahead": args.max_ahead,
        "issues": issues,
        "exit_code": exit_code,
    }
    return report, exit_code


def parser() -> argparse.ArgumentParser:
    result = argparse.ArgumentParser(
        description="Check Rune Factory's Rune pins for internal consistency and upstream drift.",
        epilog=(
            "Examples:\n"
            "  python scripts/check-rune-pins.py --offline\n"
            "  python scripts/check-rune-pins.py --upstream-ref dev\n"
            "  python scripts/check-rune-pins.py --upstream-ref <sha> --json\n"
            "  python scripts/check-rune-pins.py --upstream-ref dev --max-ahead 250 --strict\n\n"
            "Upstream drift is a warning by default because a pin bump requires the Windows re-evaluation gate. "
            "Use --strict to make it fail. Internal pin/Cargo disagreement always fails."
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    result.add_argument("--root", default=str(Path(__file__).resolve().parents[1]), help="repository root (default: this script's repository)")
    result.add_argument("--pin", action="append", help="pin file to check, relative to --root (repeatable; default: template and components)")
    result.add_argument("--canonical", default=CANONICAL_PIN, help="canonical pin for generated projects (default: template Studio pin)")
    result.add_argument("--cargo", action="append", help="Cargo manifest/lockfile to check, relative to --root (repeatable)")
    result.add_argument("--repo", default=RUNE_REPO, help="expected Rune repository URL")
    result.add_argument("--upstream-ref", default="dev", help="upstream ref: dev, a tag, or a full 40-character SHA")
    result.add_argument("--offline", action="store_true", help="never use the network; a non-SHA upstream ref is skipped")
    result.add_argument("--upstream-ahead", type=int, help="inject the upstream commit distance for tests/offline reports")
    result.add_argument("--max-ahead", type=int, default=0, help="allowed commits upstream may be ahead of the pin (default: 0)")
    result.add_argument("--strict", action="store_true", help="exit 1 when upstream drift exceeds --max-ahead")
    result.add_argument("--json", action="store_true", help="print one JSON report instead of text")
    return result


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    if args.upstream_ahead is not None and args.upstream_ahead < 0:
        parser().error("--upstream-ahead must be zero or positive")
    if args.max_ahead < 0:
        parser().error("--max-ahead must be zero or positive")
    try:
        report, code = build_report(args)
    except Issue as error:
        if args.json:
            print(json.dumps({"ok": False, "status": "error", "issues": [str(error)], "exit_code": 1}, indent=2))
        else:
            print(f"error: {error}", file=sys.stderr)
        return 1
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(f"Rune pin check: {report['status']}")
        print(f"  canonical: {report['canonical_pin']} = {report['canonical_rev'] or '(invalid)'}")
        for pin in report["pins"]:
            print(f"  pin: {pin['path']} = {pin['rev']}")
        print(f"  Cargo: {report['cargo']['rune_refs']} Rune reference(s) across {len(report['cargo']['files'])} file(s)")
        upstream = report["upstream"]
        if upstream.get("sha"):
            distance = upstream.get("ahead_by")
            detail = f"{distance} commit(s) ahead" if isinstance(distance, int) else "commit distance unavailable"
            print(f"  upstream {args.upstream_ref}: {upstream['sha']} ({detail}; max-ahead {args.max_ahead})")
        else:
            print(f"  upstream {args.upstream_ref}: {upstream.get('source', 'skipped')}")
        for issue in report["issues"]:
            print(f"  {'warning' if issue.startswith('upstream ') else 'error'}: {issue}")
        if report["warning"]:
            print("  note: upstream drift is a warning because a bump requires the Windows re-evaluation gate; use --strict to fail.")
    return report["exit_code"]


if __name__ == "__main__":
    raise SystemExit(main())
