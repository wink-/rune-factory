# Print Desk reuse evaluation

A separate evaluator started from a fresh `rf new print-desk` scaffold using the revised Rune Builder guidance and the public Rune Extras API. The evaluator supplied a different domain, data, controls and composition. The [four source files](press/main.rs) are the resulting Studio example. The original dashboard and gallery remain intact.

## Reproduce the trial

Run `pwsh -NoProfile -File scripts/check-components.ps1` from the Factory root. The script creates a unique project under `build/reuse`, adds a relative development dependency on `rune-extras` and copies only the example adapter and its tests. It checks the pin, resolves the two new path packages offline, then runs locked Clippy, runtime tests and a headless build. Each new scaffold exercises the current generator. Replaying this fixture is a regression check. Use a new domain for a future independent evaluation.

Open `build/components.html` to compare the two applications. The guide links all 37 showcase and 17 Print Desk scenes. The report in `build/components.json` records the generated consumer path, viewport, checked accessibility nodes, image paths and hashes. The [19 Print Desk tests](press/tests.rs) exercise behavior, bounds at eight widths and in-memory names for all fourteen views.

| Component | Observable result in the print shop |
| --- | --- |
| Grid | Editing P-222 rejects zero copies. A change from 250 to 510 copies updates filter membership. Selection survives search. |
| Query | Over 400 copies on matte or silk narrows eight jobs to three. Searching Bay narrows those to P-219. All instead of Any yields no matches. |
| Inspector | Search for bleed, apply 6 mm and reset to the 3 mm default. |
| Tree | Collapse eleven visible entries to three stations and expand to reach Studio 02. |
| Dock | Maximize Paper, then restore the previous geometry and selected stock cell. |
| Palette | An unknown command yields an empty state. Escape dismisses. Typing `prstp` then Enter opens Print steps at 640 points. |
| Form | Missing fields or zero copies block submission. A saved job for 240 menus becomes P-226. |
| Sheet | Shift+Right extends B2 through C2. Editing C2 changes its accessible name and Undo restores 2200. |
| Timeline | Reject packing before binding is complete. Accept moving it from day 14 to 16 and undo. |
| Graph | Add a fourth step, undo, then redo with both original connections intact. |

## Findings applied to the library and skill

1. The installed CLI available to the first evaluator lacked `rf extras`. Source fallback allowed the trial to continue. The CLI now embeds the catalog and UI modules, and the gate compares the embedded code against every file.
2. The consumer initially had to reconstruct a grid to apply rules or add a job. [Public record, predicate and insertion APIs](../rune-extras-core/src/data.rs) now preserve the existing sort and UI state. [The consumer](press/orders.rs) exercises their composition.
3. A named graph could collapse to zero height. The [showcase tests](../showcase/src/tests.rs) verify canvas dimensions and drag a node through multiple updates before one undo. Both applications use bounded parents and a dotted graph background.
4. A light switch track was barely visible and the timeline used frame units. The host changes the inactive track, the schedule labels tasks in the lanes and the footer explains the frame mapping. The skill now calls for visual review alongside accessibility assertions.
5. Undoing a multi-cell paste restored the contents while leaving the next edit aimed at the lower-right cell. Undo now restores the previous range and active cell together. An offline interaction immediately edits the original cell.
6. Checking the UI library alone exposed a feature dependency masked by the showcase. At this Rune pin, Windows jump-list code requires `PROPVARIANT`, supplied through the AccessKit adapter's `Win32_System_Variant` feature. The library enables accessibility itself. The gate builds the library alone before the entire UI workspace.

## Performance evidence

Release-mode [model measurement](../rune-extras-core/examples/extras_measure.rs) on Windows x86-64, Ryzen 7 5700X, Rust 1.99.1, December 12, 2026. All values below are microseconds. Each size has one index build, one ascending numeric sort and 60 changing text searches, including misses and resets. Data generation precedes timing. The model uses two columns. The search columns report the upper median and nearest-rank p95. Timing depends on the machine and other workloads.

| Rows | Index | Sort | Median search | p95 search |
| ---: | ---: | ---: | ---: | ---: |
| 1,000 | 607 | 78 | 15 | 46 |
| 10,000 | 5,915 | 804 | 133 | 502 |
| 100,000 | 43,801 | 7,329 | 3,223 | 5,801 |

Repeat with Rustup first on PATH using `cargo run --locked --release -p rune-extras-core --example extras_measure`. The component gate writes a fresh `build/components-performance.csv`. Compiling another target during this run created background load. The preceding full gate measured 1,583 µs median and 3,656 µs p95 search at 100,000 rows. Avoid treating absolute times as a portable threshold.

A separate debug Runtime check mounted 336 elements initially in a 1040 × 690 showcase with 100,000 five-column service records. End revealed the final record and a search returned to a single visible row. This tests virtualization independently of model speed. Neither measurement establishes frame rate or end-to-end typing latency.

## Limits and next experiments

The data is local and simulated. Print Desk runs in memory. No production service, printer, OS clipboard round trip, assistive-technology session or interactive desktop session was exercised. The spreadsheet renders its full fixed rectangle and accepts plain TSV. The schedule assumes one predecessor per task and uses integer days. Graph history retains up to 100 committed states. Large remote datasets, formulas, calendars, external persistence and arbitrary workflow execution require separate requirements and tests.

For a new skill revision, give a fresh consumer a different task and judge the result through actions and failure recovery. Record missing APIs and assumptions before offering hints. Compare those observations to the [skill criteria](../../.agents/skills/rune-builder/references/component-development.md), fix shared defects and keep reproducible regressions. Update examples and references together. Keep approved baselines and external holdouts independent.
