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

## Audit at 2026-12-19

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

## Not run on this Linux host

- `rf doctor`, the component grid, `rf demo`/benchmark smoke, `rf trial`, and any Desktop visual checks: these
  need Windows/PowerShell and the Windows toolchain. They are **not verified** here.
- OpenCode Desktop/other GUI hosts: not applicable to this check.
