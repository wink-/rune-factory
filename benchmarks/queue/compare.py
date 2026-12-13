"""Recompute the repair queue comparison from saved evidence or fresh trial IDs."""
import hashlib
import json
from pathlib import Path
import re
import sys

here = Path(__file__).resolve().parent
root = here.parents[1]


def load(path):
    return json.loads(path.read_bytes())


def verify_digest(path, expected, text=False):
    data = path.read_bytes()
    variants = [data]
    if text:
        lf = data.replace(b"\r\n", b"\n")
        variants.extend([lf, lf.replace(b"\n", b"\r\n")])
    if not any(hashlib.sha256(raw).hexdigest().upper() == expected for raw in variants):
        raise ValueError(f"Hash mismatch for {path}")


def read_trial(name, archived):
    if not re.fullmatch("[a-z]{3,16}", name):
        raise ValueError(f"Invalid trial ID {name}")
    folder = root / "build/benchmark" / name
    if archived:
        score = load(here / "results" / f"{name}.json")
        events = score["events"]
        for scene in ("light", "dark", "narrow"):
            image = root / "docs/gallery" / f"queue-{name}-{scene}.png"
            verify_digest(image, score["images"][scene])
    else:
        score = load(folder / "score.json")
        events = [json.loads(line) for line in (folder / "events.jsonl").read_text(encoding="utf-8-sig").splitlines()]
    verify_digest(here / "brief.md", score["brief"], text=True)
    verify_digest(here / "acceptance.rs", score["tests"], text=True)
    builds = [e for e in events if e["step"] == "build"]
    start = events[0]["utc"]
    first = next(e["utc"] for e in builds if e["ok"])
    finish = max(e["utc"] for e in events if e["step"] == "finish" and e["ok"])
    metrics = dict(id=name, firstBuild=builds[0]["ok"], failedChecks=sum(not e["ok"] for e in events),
                   buildSeconds=(first - start) / 1000, verifiedSeconds=(finish - start) / 1000)
    if events[0]["step"] != "start" or any(score[k] != v for k, v in metrics.items()):
        raise ValueError(f"{name} events and score disagree")
    cases = score["acceptance"]
    if len(cases) != 8 or not set(cases.values()) <= {"ok", "FAILED"}:
        raise ValueError(f"{name} has incomplete acceptance evidence")
    if (score["exitCode"] == 0) != all(v == "ok" for v in cases.values()):
        raise ValueError(f"{name} exit status and case outcomes disagree")
    return score


def compare(ids):
    trials = [read_trial(name, not ids) for name in ids or ("alder", "birch", "cedar")]
    if any(t["acceptance"].keys() != trials[0]["acceptance"].keys() for t in trials):
        raise ValueError("Acceptance case names differ")
    print("Trial       First   Build (s)  Final (s)  Failed checks  Cases  Visual  Lines")
    for t in trials:
        passed = sum(value == "ok" for value in t["acceptance"].values())
        visual = f'{sum(t["visual"].values())}/4' if "visual" in t else "pending"
        first = "pass" if t["firstBuild"] else "fail"
        print(f'{t["id"]:<11} {first:5}   {t["buildSeconds"]:8.3f}  {t["verifiedSeconds"]:9.3f}'
              f'  {t["failedChecks"]:13}  {passed:3}/8  {visual:>6}  {t["rustLines"]:5}')


if __name__ == "__main__":
    compare(sys.argv[1:])
