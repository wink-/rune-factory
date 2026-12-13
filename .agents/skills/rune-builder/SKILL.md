---
name: rune-builder
description: Build, extend, debug and verify Rust desktop and WebAssembly browser apps using Anomaly's Rune UI (anomalyco/rune). Use for Laravel Rust grid integration, Rune Kit and Rune Extras components, desktop design systems, data grids, interactive charts and dashboards, keyboard shortcuts and rebinding, async applications, pinned API lookup, Rune upgrades, layout and accessibility failures, and headless tests. Excludes the Rune scripting language and game content.
---

# Rune Builder

Start with the requested behavior. Identify one user action, its visible result and a failure or boundary case. Keep the app's own terminology and visual language. For a small repair, isolate and reproduce that failure before editing.

## Find the right starting point

- **Browser apps** — see [Rune in a browser](references/browser.md) for the web target, Laravel Rust, paged and continuously scrolling grids, per-user access, exports and renderer benchmarks.
- **Existing app** — start with `rf discover --json`, `rf doctor --project` and, when useful, `rf adopt --dry-run`. Inspect the reported UI manifest, Rune lock, dependency list, tests and entry point. Before the first native test or gate, trace constructor, demo, config, schema, device, service and child-process effects. Use disposable data paths as described in [verification](references/verification.md). Keep its project structure. Check `rf api El::focusable --manifest-path <ui-Cargo.toml>` or `rf api Cx --methods` before using another revision's APIs. See [existing workspaces](references/workspaces.md). On older Factory versions use the application's locked source and native tests.
- **New desktop project** — if Rune Factory is available, use `rf new <lowercase-name>` in the intended parent directory. The result is a working offline dashboard. Replace its demo model, views, replay, scenes and assertions with the requested product. Keep the sample only when requested. For a plain Rune project, use the upstream CLI and a pinned revision. See [workspaces](references/workspaces.md).
- **Component work** — use `rf samples <words>` and `rf sample <id>` to find and read tested examples. Check the module's dependencies and shared state before adapting it. Read [components and design](references/components.md) for sample locations and layout decisions.
- **Reusable components** — check `rf extras --json` for the available APIs, constraints and Rune revision. Follow [component development](references/component-development.md) to choose a native primitive or a Rune Extras composition and evaluate reuse. For grids, read [data tables](references/data-tables.md). For scaling or timing claims, see [performance](references/performance.md).
- **Charts and dashboards** — read [charts and linked grids](references/charts.md) for Rune canvas geometry, accessible readouts, row selection, server aggregation, zooming and dense series. Test the action after hovering and verify the resulting records.
- **Application design and integration** — read [application patterns](references/application-patterns.md) for a shared desktop frame, responsive layouts, async results, live data, files, task editors and executable graphs. Prefer the host app’s design system when it already has one.
- **Commands and shortcuts** — read [keyboard shortcuts](references/keyboard-shortcuts.md) for native dispatch, configurable keys, command palettes and focus protection. Test both a new binding and the retired one with the actual control focused.
- **API or pin questions** — use `rf api TextInput --json` or substitute one Rust identifier. Read the definition and matching examples from the reported checkout. Check the reported SHA against the UI lock. Use `rf upstream` for a requested freshness check. Follow [workspaces and revisions](references/workspaces.md) for trial upgrades.

Use `rf doctor` with Factory 0.3 or later to check the pinned tools before a new build. Try `rf demo` for a new, verified example, or `rf demo --no-render` on a headless CI host. Older projects keep their own scripts. Without Factory, use the app's locked Rune source, native tests and trusted tooling entry points.

## Make the change

Keep deterministic domain behavior testable without Rune. Compose views from state with stable keys. Model loading, empty and error states where the operation can actually produce them. Use [state and events](references/state.md) for callbacks, workers, retained identity and scene setup.

## Verify what the user will see

1. Run focused logic tests during implementation. In a generated app, `rf check` checks the fast workspace and replay. For existing apps, keep the native gate. Use `rf sample accessibility` for a standalone keyboard test using Rune without Kit.
2. Exercise the real controls in offline Rune runtime tests. After returning focus, type immediately without clicking again. Keep keyboard-only cases free of pointer helpers. For saved captures, run `rf audit all --tree <file-or-directory>` and compare directories with `rf audit compare before after --json`. In generated projects reproduce a scene with `rf verify --scene <name>` and finish with `rf verify`. Run `rf gallery` after changing gallery examples.
3. For UI changes, render affected scenes headlessly and **open the resulting PNGs**. Inspect hierarchy, text, spacing, clipping and light/dark contrast. Fix defects and repeat. Follow [headless verification](references/verification.md) for safe commands, troubleshooting, and release checks.
4. Report what passed, where the evidence lives and any unverified behavior. Preserve external holdouts and approved baselines. Record new candidate images separately.

For unattended work, use only verified headless entry points. Never start a desktop window, tray loop, `rune dev` or live device listener to check the UI. Keep network, hardware, credentials and OS hooks out of demo scenes.
