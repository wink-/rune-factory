# Rune pin policy and drift gate

> **Status: parked (2026-12-30).** This repository is retired; the Rune pin is frozen, the drift reminder workflow is disabled, and the standing rule below no longer triggers re-evaluations here. Blood `pkg/ui` is the lab's forward UI path.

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
  `rev` entries, or a Rune reference without a full SHA. The Cargo files are read as TOML: a dependency is
  found wherever Cargo lets one be declared, on one line, as a table with `rev` on its own or as the
  replacement of a `[patch]` table; a `branch`, a `tag` or a commit SHA in a comment is not a pin; each
  lockfile is read by its `[[package]]` sources, by the `rev` each asks for and by the commit each resolved
  to. The script needs Python 3.11 or later.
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
| Status | verified pin since 2026-12-19. Not covered: a screen reader, the interactive Windows shell paths, other hosts and GPUs. A lean feature set is a separate decision; the `app-webgl` variant has been retired since |

## Lean feature set, measured 2026-12-22

The defaults stay. Dropping what nothing in this repository uses was measured on a branch that was not kept,
with this repository's own Windows and browser jobs on GitHub-hosted runners:

| Bundle | WASM, raw | WASM, gzip |
| --- | --- | --- |
| `app` | 22,953,764 → 22,517,739 bytes (−1.90%) | 8,637,326 → 8,475,420 (−1.87%) |
| `suite` | 22,972,506 → 22,540,605 bytes (−1.88%) | 8,639,943 → 8,479,655 (−1.86%) |

The raw figures are of the files `scripts/build-web.ps1` writes; the gzip figures are of the same files
compressed at level 6.

What was dropped: fifteen of the sixty-four default entries of Rune's manifest at the pin, with what they pull:
`media`, `web-video`, `windows-media`, `macos-media`, `bmp`, `gif`, `ico`, `jpeg`, `icc`, `pdf-preview`, `webp`,
`spellcheck`, `hunspell`, `macos-standard-menus` and `web-browser`. Nothing here uses them: the only image
assets are PNG, and no source, template or check plays media, spell-checks, opens a web view or reads a PDF.

What the measurement showed:

- **The offline Windows gate and the browser job passed** on the leaner set: the template, a generated app and
  the components through `scripts/check.ps1 -NoRender`, and the grid, interaction and inspector checks in
  headless Chromium on the cpu renderer.
- **Only the dropped families changed.** `cargo tree -e features` before and after, on the Windows and the
  WebAssembly target: three packages leave (`rune-media-av`, `rune-media-surface`, `rune-spell`), nothing is
  turned on, and every feature that goes off belongs to the families above, 57 in 18 packages on Windows and
  73 in 19 on WebAssembly, where `web-sys` also loses the bindings they used. The text, GPU, damage and shader
  features that were kept are all still resolved. The two lockfiles lose `rune-spell` and `rune-hunspell`.
- **It buys under 2%.** Of the 4.65 MB between the 22.95 MB of the defaults and the 18.3 MB of the seven-feature
  set at `8aff10c`, this cut recovers 0.44 MB. The rest is in the rendering, accessibility and layout features
  that were kept on purpose because they can move a pixel.

Why it is not taken:

- **An explicit list to maintain.** Cargo lets a dependent turn `default` off but not subtract from it, and it
  refuses a sub-crate's default (`rune-core/default`) in a dependent's `features`. The cut is therefore
  `default-features = false` with 38 names in each manifest, plus `tooling` in the Studio's. The names have to
  be re-derived from upstream's manifest at every pin bump, and a new default feature upstream would arrive
  unenabled without anyone noticing.
- **It changes what a generated app can do.** No JPEG, WebP, GIF or ICO decoding, no media playback, no spell
  check and no PDF preview in every app made from the template.
- **One run is still owed.** A rendered run on a Windows machine with a GPU, `scripts/check.ps1
  -CompareImages`, was not made on the leaner set; the hosted jobs draw on the cpu renderer.

A cut that wants more than this has to take features that can move a pixel, one at a time, each with the
golden comparison. To repeat the measurement: rewrite the `rune` dependency of `components/Cargo.toml` and of
the Studio manifest to `default-features = false` and the kept names, run `cargo metadata` in both to prune the
lockfiles, then `scripts/build-web.ps1` and `scripts/check-web.ps1`.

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
