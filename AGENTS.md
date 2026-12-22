# Rune Factory — Workspace Guidelines

Always-on engineering and agent-harness rules for `rune-factory`. Keep all Rust crates compliant with `#![forbid(unsafe_code)]` / `unsafe_code = "deny"` unless an isolated platform crate explicitly documents and audits an FFI boundary.

## Toolchain & Dual-Workspace Layout

- **Prepend Rustup to `PATH`**: Always run `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"` before direct `cargo` commands so standalone GNU Cargo never shadows Rustup.
- **Dual-Workspace Separation**: Keep fast logic, protocol, bridge, sidecar, and CLI crates in the root workspace (`<app>-core`, `<app>-runtime`, `<app>-cli`) and isolate heavy GUI crates (`crates/<app>-studio`, Rune / `wgpu` / `parley`) into excluded sub-workspaces so non-UI changes iterate and test in seconds.
- **Keep Lockfiles & Manifests in Sync**: Any change to shared crate APIs or version bumps MUST verify and update all workspace `Cargo.toml` / `Cargo.lock` pairs and `CHANGELOG.md`.
- **Module Size Hygiene**: Split growing state, runtime, and view modules before any source file crosses ~30 KB (`~800 lines`). Do not allow monolithic "god files" to accumulate in Rune UI crates.

## Rune pin policy and drift gate

- **Standing rule (approved 2026-12-19):** any Rune SHA/pin bump triggers a rune-factory re-evaluation. Do not bump a pin as a side effect of another change.
- **Policy:** Factory tracks a full 40-character Rune **`dev` SHA**, not a release tag, because upstream moves faster than tags and `rf trial` needs a full commit. External apps may choose their own pin policy.
- **Single source of truth:** `templates/desktop-app/crates/pulse-studio/.rune-pin.json` is canonical for templates and generated projects. `components/.rune-pin.json` mirrors it. Both pins, the Rune `rev` entries in `components/Cargo.toml` and the Studio manifest, their lockfiles, and the CLI-embedded pins must change together.
- **Check:** `python scripts/check-rune-pins.py --offline` validates pin/Cargo consistency. `python scripts/check-rune-pins.py --upstream-ref dev` reports upstream drift; drift is a warning by default because a bump requires the Windows re-evaluation gate. Add `--strict` to fail on drift beyond `--max-ahead`. Tests: `python -B scripts/test_rune_pins.py` (offline).
  A weekly workflow, `Rune pin drift`, keeps one issue up to date with the distance while `dev` is more than 250
  commits ahead (`scripts/pin-drift-issue.py`, tests `python -B scripts/test_pin_drift_issue.py`). It is a reminder,
  not a gate.
- **Re-evaluation gate (Windows):** after a bump, rebuild the matching Rune CLI and `rf`, run `rf doctor`, `scripts/check.ps1`, `scripts/check-components.ps1`, a benchmark/demo smoke (`rf demo desk-watch --no-render`), and `rf trial <new-sha>`; record evidence in `docs/verification.md`. Do not fake these checks on Linux. See `docs/rune-pins.md`.

## Builder vs. Holdout Isolation

- **Holdout Scenarios Are Read-Only to Builders**: Coding agents executing inside the Inner Loop MUST NOT edit external holdout scenario files, digital-twin fixtures, or sidecar policy rules to force a failing verification run green. If a holdout check fails, fix the implementation or escalate an ambiguous spec to the human operator.

## Headless Rune Testing & Windows Desktop Safety

- **No Unattended GUI / Tray Launches**: Never start interactive or `--tray` desktop executables via agent commands (`WinSta0\exebox-*` isolates the window and claims HID/instance locks invisibly). Verify GUI crates exclusively through `--list-scenes`, `--version`, `--snap <out.png> --scene <name>`, `--tree <temp-file> --scene <name>` (deleting `<temp-file>` afterward), and offline `Runtime<S>` bounds/interaction unit tests.
- **Prefer the Unified Gate**: Run the repository's unified verification script (dual strict `clippy --all-targets -- -D warnings`, unit/replay tests, AST/schema checks, mock E2E) before pushing or merging.

## PR & Release Discipline

- **Inspect Inline Review Threads**: Before merging any PR, check inline code-review bot/peer comments (`gh api repos/<owner>/<repo>/pulls/<n>/comments`) alongside green CI checks and `mergeable == MERGEABLE`.
- **Automated Deterministic Packaging**: Never hand-assemble release ZIPs; use the verified packaging script so manifest parity, `THIRD-PARTY-NOTICES.txt`, binary SHA-256 verification, and extracted CLI smoke checks run automatically.
