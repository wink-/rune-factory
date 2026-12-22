# Rune pin policy and drift gate

## Standing rule

> **Any Rune SHA/pin bump in our stack triggers a rune-factory re-evaluation.** — approved by Oracle, 2026-12-19.

A pin bump is a routine dependency refresh with a verification gate, not an incidental edit. Do not change a
Rune `rev` as a side effect of another change.

## Pin policy decision

- **Track a full `dev` SHA, not a release tag.** Rune moves faster than release tags, and `rf trial` requires a
  full 40-character commit. A tag may be appropriate for an external application's own lockfile, but it is not
  Factory's canonical pin.
- **Canonical source of truth:** `templates/desktop-app/crates/pulse-studio/.rune-pin.json`. Generated projects
  copy this pin and its lockfile through `rf new`; rebuild `rf` after changing it. Existing apps keep their own
  locked revision.
- **Mirror:** `components/.rune-pin.json` must have the same `rev` and `required_patches`. The Rune `rev` entries
  in `components/Cargo.toml`, `templates/desktop-app/crates/pulse-studio/Cargo.toml`, the root and components
  lockfiles, and the template Studio lockfile must all match. The CLI embeds both pin files at compile time.
- **One change:** update both pin files, the manifests/lockfiles, and the rebuilt CLI together. Do not copy a
  patch list from a different app.

## Drift check

```sh
python scripts/check-rune-pins.py --offline              # consistency only; no network
python scripts/check-rune-pins.py --upstream-ref dev     # consistency + upstream drift
python scripts/check-rune-pins.py --upstream-ref <sha> --offline
python scripts/check-rune-pins.py --upstream-ref dev --max-ahead 250 --strict
python -B scripts/test_rune_pins.py                     # offline fixture tests
```

- **Consistency errors always fail** (exit 1): missing/invalid pin files, mismatched pins, mismatched Cargo
  `rev` entries, or a Rune reference without a full SHA.
- **Upstream drift is a warning by default** because a bump requires the Windows gate. The report includes the
  canonical pin, both pin files, the number of Cargo Rune references, the upstream SHA, `ahead_by`, and a compare
  URL. `--strict` makes drift beyond `--max-ahead` exit 1. `--json` emits one report.
- **No network in tests.** `--offline` skips a non-SHA upstream ref; a full SHA can be compared offline.
  `--upstream-ahead` injects a commit distance for fixtures and offline reports. CI runs the offline tests and
  the upstream check (`GITHUB_TOKEN` is used for the GitHub compare API when available).
- **Weekly reminder.** The `Rune pin drift` workflow (`.github/workflows/rune-pin-drift.yml`) runs the check against
  `dev` every Monday at 07:00 UTC with `--max-ahead 250`. `scripts/pin-drift-issue.py` reads its report and keeps one
  issue up to date: opened or edited in place, with the distance, the pin's age and the compare link, while the
  drift is beyond the threshold; closed, with a comment, when it is not. The issue is found again by a marker in its
  body, so there is never more than one. Runs are queued one at a time, so a dispatch cannot overlap the schedule
  and open a second. A consistency error leaves the issues alone and fails the run. It reminds
  and bumps nothing: a bump still needs the gate below. `workflow_dispatch` takes `max-ahead` and `dry-run`. Tests:
  `python -B scripts/test_pin_drift_issue.py` (offline).

## Pin `d8452f85`, 2026-12-19

The refresh to one frozen `dev` commit was rehearsed on GitHub-hosted runners and then verified with the
[re-evaluation gate](#re-evaluation-gate-windows-after-a-bump) on a Windows machine with an AMD Radeon RX 6600 XT.
The record is in [verification.md](verification.md#verified-at-d8452f85-dec-19-2026).

| Item | Value |
| --- | --- |
| Pin | `d8452f85de5887ea20a6bed4a20c79f641682170` (upstream PR [#10337](https://github.com/anomalyco/rune/pull/10337), merged 2026-12-19T16:05Z) |
| Template pin, components pin | both the pin; `required_patches` is `[]` in both |
| Cargo Rune references | 123 across the 6 manifests/lockfiles; all match the pin |
| `rune pins sync --rev <pin>` | exit 0 in both workspaces on a copy of `main` at `933508a`: the two `rev`s updated, the five `[patch.crates-io]` entries removed (upstream's root manifest has none at this revision, and the five patched crates are gone from its tree), the pin files written and both lockfiles refreshed. `rune pins check` then reports "Rune pins agree" |
| Lockfiles | `components/Cargo.lock` 450 → 124 packages and the Studio's 432 → 89, with `rune` on upstream's default features |
| Upstream `dev` | the pin itself at the freeze (16:48Z); 19 commits further at 19:14Z; 21 commits further (`d58f7ea879c0fd0757fbf0556172a854e539e528`) when the Windows gate ran. The drift check reports a warning from then on, as it does between any two refreshes |
| Upstream CI at the pin | the PR's checks were green (check, clippy, hygiene, wasm-check, clippy-wasm, wasm-check-companions, windows-check); `www` on the push was green and its scheduled deploy failed; android was green. The scheduled "Linux and Windows tests" fails on it: Linux shards 1–4, Windows foundation 8197 passed / 11 failed, kit-and-web-apps 3951 passed / 22 failed (among them Kit's table resize, switch focus, scroll bar, swipe row and tree tests, and `rune-kit` markdown), tools 243 passed / 1 failed, shard 2 cancelled. Every completed scheduled run in the 14 hours before failed as well. Those Kit failures did not show up in this repository's gate |
| GitHub-hosted gate | green: the offline Windows gate with the installed CLI and skill, and the browser job in headless Chromium on the cpu renderer |
| Windows gate | passed on one host: the offline and rendered `scripts/check.ps1`, the rendered `scripts/check-components.ps1`, `rf demo` both ways, a self-trial, the golden comparison, its re-baseline and the rerun that found no difference, and the browser checks in Chrome on WebGPU. The before/after `rf trial` stops at a compile error in the starter of `main`, a limit of the method across this API change; see the record |
| Status | verified pin since 2026-12-19. Not covered: a screen reader, the interactive Windows shell paths, other hosts and GPUs. A lean feature set and the `app-webgl` variant are separate decisions |

## Audit at 2026-12-19, pin `8aff10c`


| Item | Value |
| --- | --- |
| Template pin | `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007` |
| Components pin | `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007` |
| Cargo Rune references | 75 across 6 manifests/lockfiles; all match the pin |
| Upstream `dev` at audit time | `4cba9d5a828c16cd4b6905a7cab3fcdac2c3848e` (latest query; advanced from 2104 to 2106 during the audit) |
| Distance | 2106 commits ahead, 0 behind at the latest query |
| Status | `drift` warning; internal consistency `ok` |

No pin bump is included in the drift-check change because the Windows re-evaluation gate was not run.

## Re-evaluation gate (Windows, after a bump)

Run these from the repository root on the Windows machine with Rustup first on `PATH`:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo +1.99.1 install --locked --git https://github.com/anomalyco/rune --rev <new-sha> rune-cli
cargo install --locked --path crates/factory-cli
rf doctor --json
pwsh -NoProfile -File scripts/check.ps1
pwsh -NoProfile -File scripts/check-components.ps1
rf demo desk-watch --no-render
rf trial <new-sha>
python scripts/check-rune-pins.py --upstream-ref dev
```

Also run the visual Desktop matrix (`rf demo desk-watch` with rendering, `rf gallery`, and the affected scenes)
and inspect the PNGs. Record the results in [verification.md](verification.md). Do not start an interactive
desktop, tray loop, or `rune dev`; use the headless `--no-render`/`--snap`/`--tree` entry points.

`rf trial` compares exact pixels, so across two pins it is a report to read and not a gate to pass: a pin that
redraws text changes pixels on every scene, and `trial.json` then says `failed` with each changed pair named.
When the new pin needs changes in the starter, build `rf` from the base commit and give the trial the branch's
diff of the starter: `rf trial <new-sha> --starter-patch starter.patch`, with `starter.patch` from
`git diff --binary <base>..<head> -- templates/desktop-app`. The candidate is patched and then repinned.
`rf trial --compare BEFORE AFTER` compares two app folders that were built earlier, and builds nothing.

## Not run on this Linux host

- `rf doctor`, the component grid, `rf demo`/benchmark smoke, `rf trial`, and any Desktop visual checks: these
  need Windows/PowerShell and the Windows toolchain. They are **not verified** here.
- OpenCode Desktop/other GUI hosts: not applicable to this check.
