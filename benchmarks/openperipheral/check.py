"""Run the read-only compatibility checks and print a shareable JSON summary."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
PIN = "dbe04be337a7072e7ed16dee5e01a266c13c2b87"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def git(app, *args):
    return subprocess.check_output(["git", "--no-optional-locks", "-C", app, *args])


def fingerprint(app):
    """Cover tracked bytes, unstaged changes, new non-ignored files and HEAD."""
    paths = git(app, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    data = hashlib.sha256()
    for raw in sorted(set(paths.rstrip(b"\0").split(b"\0"))):
        path = app / os.fsdecode(raw)
        data.update(raw + b"\0")
        if path.is_symlink():
            data.update(os.fsencode(os.readlink(path)))
        elif path.is_file():
            data.update(hashlib.sha256(path.read_bytes()).digest())
        else:
            data.update(b"absent")
    return git(app, "rev-parse", "HEAD").decode().strip(), data.hexdigest()


def snapshots(rf, base):
    old, new = base / "trees", base / "trees-after"
    paired = rf("audit", "compare", old, new, status=1)
    require(not paired["only_in_after"] and not paired["only_in_before"], "unpaired trees")
    require(len(paired["scenes"]) == 12, "expected 12 paired field captures")
    require(all(not pair["capture_mismatch"] for pair in paired["scenes"].values()), "capture mismatch")
    totals = {}
    for phase in ("before", "after"):
        values = [scene[phase] for scene in paired["scenes"].values()]
        totals[phase] = {key: sum(v.get(key, 0) for v in values)
                         for key in sorted({k for v in values for k in v})}
    require(totals["before"]["missing_focus"] == 836, "baseline keyboard count changed")
    require(totals["before"]["horizontal_overflow"] == 41, "baseline layout count changed")
    require(totals["before"]["ambiguous_state_name"] == 14, "state-only name count changed")
    grouped = rf("audit", "layout", "--tree", old, "--group", status=1)
    require(sum(g["count"] for g in grouped["groups"]) == grouped["findings"], "lost occurrences")
    require(any(f["key"] == "venus-btn-9" and f["kind"] == "possible_occlusion"
                and f["details"]["owner"] == "venus-thumb-card"
                and f["details"]["other"] == "venus-inspector"
                for f in grouped["scenes"]["narrow-venus-buttons"]["findings"]), "covered thumb key")
    for mode in ("accessibility", "layout"):
        require(rf("audit", mode, "--tree", new)["findings"] == 0, f"{mode} regression")
    switch = rf("inspect", "--tree", new, "--scene", "settings", "--key", "settings-hud-toasts")
    control, = switch["scenes"]["settings"]["controls"]
    require(control["role"] == "switch" and "focus" in control["actions"], "wrong saved control")
    check = rf("verify", "--tree", new, "--scene", "narrow-venus-buttons", status=1)
    findings = check["scenes"]["narrow-venus-buttons"]["findings"]
    require(any(f["kind"] == "low_contrast" and f["key"] == "nav-tab-buttons/#0"
                and f["details"]["ratio"] == 3.744 for f in findings), "missed measured contrast")
    added = [finding for pair in paired["scenes"].values() for finding in pair["new"]]
    require(len(added) == 4 and all(f[0] == "low_contrast" for f in added), "unexpected new findings")
    png = rf("diff", base / "before", base / "after", status=1)
    require(png["only_in_after"] == ["light-g13.png", "light-venus-sensor.png"]
            and not png["only_in_before"] and png["changed"] == 18, "incorrect PNG report")
    common = rf("diff", "--intersection", base / "before", base / "after", status=1)
    require(common["intersection"] and common["files"] == png["files"], "different shared pairs")
    return {"tree_pairs": len(paired["scenes"]), "measurements": totals,
            "new_findings": paired["regressions"], "resolved_findings": paired["resolved"],
            "png_pairs_changed": png["changed"], "added_pngs": png["only_in_after"]}


def run(app, binary, captures):
    def rf(*args, status=0):
        out = subprocess.run([binary, *args, "--json"], cwd=app, capture_output=True, timeout=180)
        require(out.returncode == status, f"{args[0]} exit {out.returncode}: {out.stderr.decode(errors='replace')}")
        return json.loads(out.stdout)

    manifest = "crates/op-studio/Cargo.toml"
    scan = rf("discover")
    ui, = [package for package in scan["apps"] if package["package"] == "op-studio"]
    require(Path(ui["manifest"]).samefile(app / manifest), "wrong excluded workspace")
    require(ui["rev"] == PIN and ui["tooling_requested"] and not ui["kit"], "unexpected Rune stack")
    require(any((app / s).samefile(app / "scripts/check.ps1") for s in scan["scripts"]), "missing native gate")
    scenes = next(target["scenes"] for target in ui["bins"] if target["name"] == "op-studio")
    require({"venus-buttons", "settings", "g13-gesture"} <= set(scenes), "scene detection failed")
    require(rf("doctor", "--project")["ok"], "project doctor failed")
    plan = rf("adopt", "--dry-run", "--bin", "op-studio")
    require(plan["dry_run"] and Path(plan["profile"]["manifest"]) == Path(manifest), "incorrect preview")
    lookup = rf("api", "El", "--manifest-path", manifest, "--limit", "1")
    require(lookup["rev"] == PIN and lookup["matches"][0]["path"] == "crates/rune/src/el.rs",
            "wrong API match")
    require(rf("api", "El::focusable")["rev"] == PIN, "automatic excluded pin lookup failed")
    methods = rf("api", "Cx", "--methods", "--manifest-path", manifest)
    require({"Cx::system_dark", "Cx::layout_with", "Cx::focus_ring"} <=
            {m["symbol"] for m in methods["matches"]}, "missing Cx methods")
    summary = rf("api", "Cx::layout_with")
    require(summary["matches"][0]["docs"].endswith("first frame already has the right value.")
            and summary["next"] and summary["matches"][0]["url"], "incomplete method summary")
    require("TreeUpdate" in rf("api", "Runtime::accessibility_tree")["matches"][0]["code"],
            "typed accessibility API missing")
    diff = rf("api", "--diff", PIN + ".." + scan["bundled"])
    require(any(item["symbol"] == "Cx::window_size" for item in diff["added"]), "missing revision change")
    sample = rf("sample", "accessibility")["sample"]
    require(sample["requires"] == ["rune"] and PIN in sample["tested_revisions"], "raw sample metadata")
    report = {"rune": PIN, "factory_rune": scan["bundled"], "package": ui["package"],
              "literal_scenes": len(scenes), "cx_methods": methods["total"],
              "window_size_added": True, "raw_accessibility_sample": True,
              "captures": snapshots(rf, captures) if captures else None}
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, default=ROOT.parent / "openperipheral-rs")
    parser.add_argument("--rf", type=Path, default=ROOT / "target/release" / ("rf.exe" if os.name == "nt" else "rf"))
    parser.add_argument("--captures", type=Path, help="Directory containing trees, trees-after, before and after")
    args = parser.parse_args()
    app = args.app.resolve(strict=True)
    binary = args.rf.resolve(strict=True)
    require((app / "crates/op-studio/Cargo.toml").is_file(), "expected the OpenPeripheral repository root")
    require(not binary.is_relative_to(app), "build rf outside the app")
    initial = fingerprint(app)
    try:
        result = run(app, binary, args.captures.resolve(strict=True) if args.captures else None)
    finally:
        require(initial == fingerprint(app), "application changed during the benchmark")
    result.update(app_commit=initial[0], source_unchanged=True)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
