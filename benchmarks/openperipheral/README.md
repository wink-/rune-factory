# OpenPeripheral compatibility benchmark

This is Factory's first external app benchmark. OpenPeripheral uses Rune directly in an excluded Studio workspace with its own verification scripts. The runner never builds or launches the app, runs its scripts, writes a profile, changes dependencies or copies user code or captures into Factory.

## Reproduce

Use Python 3.9+, Git and Rustup. Both full Rune revisions in [the reference result](results.json) must already be checked out in Cargo's Git cache. Build Factory in this checkout.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo build --locked --release -p factory-cli
python benchmarks/openperipheral/check.py --app ../openperipheral-rs
```

The default app location is a sibling named `openperipheral-rs`. Use `--rf <absolute-path>` to select another build. The runner hashes tracked and non-ignored untracked files and compares that fingerprint and HEAD before and after the trial. Ignored build outputs and timestamps are outside the fingerprint. Avoid concurrent edits. JSON goes to stdout.

The source checks cover the excluded workspace, exact locked Rune revision, declared features, scene discovery, native script location, project diagnostics, dry-run adoption, definition ranking, method lookup, a cached API difference and the plain Rune sample. A source-only run reports `captures: null`.

For the full replay, pass the original field test's scratch directory with `--captures <directory>`. It contains `trees/` and `trees-after/` with 12 paired JSON files, plus `before/` and `after/` with 18 and 20 PNGs respectively. Keep these user-owned inputs external. A fresh checkout alone cannot reproduce the historical captures. The runner checks successes and expected nonzero results so a CLI that always reports success fails the trial.

## Reference run

The application was at `3be6cbf` during the source checks. The historical captures came from the earlier trial starting at `89189da`. Factory found 20 literal scenes and 54 indexed methods on `Cx`. It detected the addition of `Cx::window_size` between the two Rune revisions.

| Measurement across 12 tree pairs | Before | After |
| --- | ---: | ---: |
| Enabled interactive instances | 850 | 856 |
| Missing focus actions | 836 | 0 |
| Missing names | 52 | 0 |
| Ambiguous state-only control names | 14 | 0 |
| Possible controls behind panels | 37 | 0 |
| Elements beyond horizontal bounds | 41 | 0 |
| Unreachable controls flagged | 9 | 0 |
| Low contrast candidates | 218 | 222 |

The counts include repeated controls across viewports. Filtering disabled controls explains the difference from the original inventory of 864 after-state instances. The comparator detected four new contrast findings across Settings and DPI controls. The selected navigation label still measured 3.744 against a 4.5 threshold. Contrast uses declared text and fill colors and needs visual review. All 18 paired PNGs changed. The two additional light scenes were reported separately.

The current replay uses Factory's `8aff10c` pin and the same historical trees. A reported occlusion is a center point inside a later opaque panel. Inspect the image to confirm. These twelve pairs are separate from the independent 36-case trial. Regrouping that trial’s saved JSON with `rf audit group` preserved 3,412 instances across 363 groups, including 36 for one sidebar label.

A passing benchmark means the CLI found the expected evidence and left the app unchanged. It says nothing about hardware behavior, full keyboard reachability or accessibility conformance. See [audit limitations](../../docs/existing-apps.md).
