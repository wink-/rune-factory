# Changelog

## Unreleased

- `scripts/check-rune-pins.py` reads the Cargo manifests and lockfiles as TOML instead of scanning lines, a
  finding of the automated review of #3. A dependency written as a table with its `rev` on its own line is no
  longer reported as having no SHA, and `rev = "dev"` no longer passes because a trailing comment holds the
  pin. A dependency that follows a branch or a tag, or names no revision, is named with its table, and the
  replacement of a `[patch]` table is a reference like any other; lockfile packages are read by the `rev` of
  their source and by the commit each resolved to. The script needs Python 3.11 or later. On this repository
  the count is what it was: 123 references across 6 files.

- Moved the starter and Rune Extras to [Rune `d8452f8`](https://github.com/anomalyco/rune/commit/d8452f85de5887ea20a6bed4a20c79f641682170). Upstream no longer ships the five patched crates (`winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal`, `naga`), so `rune pins sync` removes the `[patch.crates-io]` entries and the pins record no required patches. `rune` takes upstream's default features, with `tooling` added where the gate needs it, and Rune Kit's widgets are enabled per crate (`table`, `shell-layout`, `extra-widgets`, `menu`). The template's tests read `Action`, `Role` and `Toggled` from `rune::a11y` and use `rune_json::Value`. The gate's `rf api` lookups name the crate that defines each item, and the browser checks leave Rune's focus proxies out of their role queries. Verified with the Windows re-evaluation gate on one host with an AMD Radeon RX 6600 XT, and on GitHub-hosted Windows and Chromium. The five golden images are re-baselined for text antialiasing only. The before/after `rf trial` cannot cross this API change, and a screen reader and the interactive Windows shell paths were not exercised. See [docs/verification.md](docs/verification.md).

- Added `scripts/check-rune-pins.py` and offline fixture tests for the standing Rune pin rule. It validates the
  template/components pins and every Rune `rev` in the Cargo manifests/lockfiles, reports upstream `dev` drift
  with `ahead_by` and a compare URL, supports `--offline`/`--json`/`--strict`/`--max-ahead`, and runs in CI as a
  warning until the Windows re-evaluation gate is completed. Documented the policy in `AGENTS.md`, `PLAN.md`,
  `README.md` and `docs/rune-pins.md`; the 2026-12-19 audit found pin `8aff10c` consistent and about 2,100
  commits behind upstream `dev` (`4cba9d5b` at the latest audit query).

- Retired the `app-webgl` and `suite-webgl` builds. At the pinned Rune revision `rune/webgl` is an empty feature and the
  web platform has no WebGL path, so the second build was the first by another name: a browser without WebGPU draws on
  the CPU canvas from the same module. `scripts/build-web.ps1` builds once; the Dispatch and gallery packages carry one
  module; the three loaders fetch one module, without an adapter probe first. `?renderer=webgl` is no longer read, and the
  browser checks keep their no-WebGPU case, which must draw on the CPU.

- Added `rf trial <commit> --starter-patch FILE`, which applies a `git diff` of `templates/desktop-app` to the
  candidate before it is repinned, so that a trial can cross a pin that needs changes in the starter; and
  `rf trial --compare BEFORE AFTER`, which compares two app folders that were built earlier without a build.
  The docs now say that across two pins the comparison is a report to read: it fails on any changed pixel. Both
  options are tested on fixtures; the patched trial has not run on a Windows machine with a GPU.

- Added the `Rune pin drift` workflow, which runs the pin check against upstream `dev` every Monday at 07:00 UTC and
  keeps one issue up to date with the distance, the pin's age and the compare link while `dev` is more than 250
  commits ahead, and closes it when it is not. `scripts/pin-drift-issue.py` holds the logic and is tested offline; a
  consistency error leaves the issues alone and fails the run. The workflow reminds and bumps nothing.

## 0.3.4

- Added an inclusive date range picker to Rune Extras with strict civil-date entry, a keyboard calendar, presets, and explicit Apply. The fictional Trade log runs in the desktop showcase and as a local WASM demo.
- Pinned the starter and Rune Extras to [Rune `8aff10c`](https://github.com/anomalyco/rune/commit/8aff10c78deeaf4ed558d179a70cfb9a8c8eb007). Existing apps retain their locked revisions. The Dock divider now fits its keyboard-accessible handle. Portfolio time labels follow the measured chart width.
- Added panel occlusion and ambiguous name checks, Rune overflow diagnostics, grouped reports, matched capture tooling, isolated test data and a standalone keyboard recovery test. API results now include first paragraphs and configuration gates. Unknown flags identify the option and command.

- Added `rf discover`, project diagnostics, optional adoption, locked checks for existing apps and inspection of saved trees. The first [external compatibility benchmark](benchmarks/openperipheral/README.md) uses OpenPeripheral read-only.
- Added accessibility, layout, solid-color contrast and regression audits. PNG comparisons now report missing and extra files by name and support JSON and intersection mode.
- Added command help, public method lookup and cached API comparisons, dependency metadata, a keyboard-only Rune test without Kit and updated Rune Builder guidance. The CLI now uses Syn with source locations.

- Added an experimental `<rune-grid>` custom element with a TypeScript API, an embeddable WASM build and a [100,000-row comparison with AG Grid Community](benchmarks/standalone/README.md). The standalone package includes the fonts and licenses and requires a same-origin asset directory.
- Rune Extras columns accept runtime schemas. `Column::new` and `.editable()` accept capturing callbacks. Code accessing fields directly should borrow the owned `String` IDs and titles and use the builder for boxed callbacks. The components workspace now includes `grid-element`.
- Added four new reusable Rune Extras components not present in Rune: `Kanban` (`Board` with WIP limits, priority tones, search, tag filters, quick-add and undo/redo), `TagPicker` (`TokenSet` with removable tone-coded chips, fuzzy suggestions, custom creation, limits and Backspace removal), `Wizard` (`Stepper` with progress rail, per-step validation gates, optional skips and completed-step jumping) and `TransferList` (`Transfer` dual-pane shuttle picker with independent search, multi-select, locked required items, capacity caps, reordering and undo/redo). All four include pure-Rust core models, shortcut catalogs, dark/light showcase scenes and independent Print Desk reuse checks.
- Hardened the four workflow components after an independent review. A step wizard no longer finishes past a required step that was revisited and failed or edited: forward jumps wait for every earlier step, and the last step re-checks each completed one, including when it is skipped. Kanban and transfer reordering moves a record past its nearest visible neighbour and leaves hidden records in place, and bulk actions count only what a filter shows. Enter activates custom button rows and focus follows a moved or removed record. The tag picker adds the highlighted suggestion or exactly the typed tag. Status lines are named live regions on theme surfaces that keep AA contrast, compact boards stack their lanes, and containers wrap at narrow widths. The keyboard check now runs inside the unified gate and fails on any unlisted test. The PowerShell checks read tool output as UTF-8, so a non-ASCII label no longer compares as stale under a legacy console code page.
- Sped up the scene captures behind `rf verify` and `rf gallery`. One offscreen run now writes each scene's tree and PNG instead of two, and up to four runs overlap. The Showcase's 35 scenes take about 17 seconds where they took 78, with identical pixels. Set `RF_SCENE_JOBS` to change how many runs overlap; machines with fewer than eight logical processors use fewer.

- Hardened the workflow and standalone grid work: audit comparisons now preserve settle and scene capture conditions, failed scene batches clean all temporary trees, standalone grid edits queue without loss, startup failures reject commands promptly, and Kanban tag keys cannot collide. Keyboard gating now accounts for root-level and doc-tests; verification counts and example names were refreshed.
- Refined the workflow visuals: the wizard body is a centered, width-bounded card with a stronger progress bar and a tinted selected channel button; tag suggestions and transfer panes size to their content with bounded internal scrolling instead of filling the viewport.
- Reduced grid overhead: the standalone grid publishes state only when it changes, the remote grid avoids cloning whole records per visible cell, ASCII search indexes lowercase in place instead of allocating twice, and `rune-extras` feature-gates optional components so lean consumers request only the grid. Each optional component has a matching Cargo feature, and `default = ["full"]` keeps every component for existing consumers.
- Corrected the accessibility contract for the Tags and Transfer pickers in the catalog and the Print Desk consumer check. Their scrollable roots report `scroll-view`, which is how Rune resolves any scrolling box, so the rendered layout audit passes again for every scene.

## 0.3.3

- Dispatch remembers adjusted widths, column order and hidden columns in this browser. Use **Columns → Reset columns** to restore the original layout without clearing the search. Samples, API snapshots and live pages have separate preferences.
- Added `ColumnPersistence` and `ColumnPreferences` to Rune Extras. Builders can opt out of remembering each setting independently. Explicit saved views still capture the complete layout. Updated the embedded grid modules and the Factory and components lockfiles.

## 0.3.2

- Grid search highlights matching text by default. Choose All terms or Phrase and switch highlighting on or off independently. Dispatch remembers these preferences in the browser. The shared grid exposes `GridSearchOptions`, `GridText` and a new `grid/search.rs` module. Older layouts use the defaults.
- Moved sorting and column visibility into a compact panel anchored to Columns. Each action stays next to the corresponding column name on wide screens.
- Workbench and Dispatch support the optional `phrase` query flag in PostgreSQL. Updated the Factory and components lockfiles for the patch release.

## 0.3.1

- Grid search now finds rows containing every space-separated term, in any order and across columns. For example, `off port` matches Aster Office shipments to Portland. The same rule applies to the browser demo, local grids and database-backed Dispatch.

## 0.3.0

- Released the Factory CLI and the Rune Builder skill under MIT. Generated projects include the license. The starter version remains independent at 0.1.0.
- Added `rf doctor` to check prerequisites and `rf demo` to create and verify an example in one command. The public gallery pairs searchable Rust examples with a live browser grid.
- Added Windows installation checks, a Chromium test job, dependency caches and a verified Windows CLI archive with notices and SHA-256 checksums.

- Added read-only `rf inspect` for verified scene controls and shipped keyboard and accessibility checks with generated apps. Studio's test manifest and lock now include `serde_json`.
- Added command metadata and dispatch sources to Rune Extras. Workbench uses one availability check for toolbar, keyboard, palette and grid requests. Busy refresh and row editing now agree across those paths. Optional `Update.writing` and `Update.exporting` fields keep availability in sync with host jobs. The optional inspector records up to 32 requests and aggregate changes in memory.
- Focus follows new and removed query rules on desktop and in browser filters. Added headless checks for both input paths and a browser fixture that runs without a database.

- Added `rune-charts-core` to the fast workspace and `rune-charts` and `rune-dashboard` to the UI workspace. Updated their lockfiles. Workbench enables the optional dashboard feature on `rune-grid`. The grid exposes a command listener for actions that can occur without a repaint.
- Added 19 chart types, row sparklines, an editor, linked filtering, rebindable commands and saved two-panel layouts across the six web apps. Added a ratio field to the shared protocol, tenant-scoped Laravel Rust chart projections and checksummed migration 2 for inventory measures and price history. The server dependency set is unchanged.
- Added native and browser chart tests, reduction and cursor benchmarks, and a Rune Builder reference for charts and dashboard integration.

- Added `rune-grid-protocol` in the fast workspace, `rune-grid` and `grid-apps` in the UI workspace and `rune-laravel` in the standalone server workspace. Updated all three lockfiles and the standalone build.
- Added Workbench browser apps for holdings, inventory, CRM, ledger and service operations plus continuous Dispatch. They share a 192-row window, saved views and shortcuts, multi-column sort, filters, subtotals, batch edits and background CSV exports.
- Added per-user keys, three roles, tenant-scoped data, audit history, revision streams and a checksummed grid migration. Extended the local release gate and Rune Builder guidance for scroll boundaries, access checks and performance measurements.

- Added the standalone Dispatch template with Laravel Rust 0.3.0, its own Cargo lockfile, indexed PostgreSQL pages, reader and editor access, atomic versioned edits, live refresh and CSV and Excel downloads. Added local setup and release preparation scripts.
- Added `Grid::windowed`, `Grid::replace_window`, busy state and rectangular cell selection to Rune Extras. The Factory CLI exports the grid submodule. Dispatch adds range paste, versioned undo and redo, grouped totals, saved layouts and frozen shipment summaries.
- Added a size-optimized browser profile, precompressed assets, authenticated browser regression tests, concurrent local request measurements and a browser compatibility matrix. Updated Rune Builder with browser integration and measurement guidance.

- Added the Dispatch browser example to the UI workspace with a WebGPU build, a WebGL2 fallback build, CPU rendering and optional same-origin shipment snapshots. Added a local server, browser interaction checks and measurements up to one million rows.
- Improved Rune Extras data indexing, incremental search and sorted edits. Added `Data::set_u32_sort_key` for typed integer columns and regression tests for stable ties, filtering, edits and inserts. The components lockfile includes the web target dependencies.

- Added window-local actions and editable keyboard shortcuts across ten Rune Extras components, the showcase and five Workbench apps. Added active command hints, conflict checks, reset and optional per-app JSON profiles. The UI workspace uses `tempfile` for atomic profile updates.
- Added `rf extras shortcuts`, a generated Studio integration check, two verified keyboard scenes, an 18-case keyboard benchmark and a Rune Builder reference on dispatch, recording and focus.

- Added the Rune Extras desktop design system and `rf extras design`. Grid accepts density, TreeGrid exposes selection, Form supports checked host submissions and Workflow supports custom actions with compound undo.
- Added the five Rune Workbench apps, a separate domain crate, offline interactions and a verified scene guide. The component gate includes all five.
- Ran three independent repair-queue trials and recorded the outcomes. Extended Rune Builder with tested guidance for tables, responsive desktop apps, asynchronous work and keyboard focus. Fixed focus after clearing filters in the generated gallery.

- Added Rune Extras 0.1.0 with a dependency-free model crate and a separate UI workspace pinned to the same Rune as Studio. The library includes a typed grid, query builder, property inspector, tree grid, dockable panels, command palette, form builder, spreadsheet, project timeline and node graph editor.
- Added `rf extras [id] [--json]` with embedded source, scope and usage metadata. The installer continues to back up the previous skill when updating.
- Added headless checks for the showcase and a fresh Print Desk consumer, an offline HTML guide and repeatable model timings. Extended Rune Builder with guidance for applying, testing and improving components from reuse evidence.

- Added a typed data table to Field Notes and generated projects. The import history example combines search, status filters, numeric sorting, resizable columns and keyboard multi-selection.

## 0.2.0

- Added revision-aware `rf api` and `rf upstream`, JSON lookup results and the isolated `rf trial` comparison for trusted Rune commits.
- Added `rf samples`, `rf sample` and `rf gallery` with seven Rust sources, ten headless scenes and a self-contained offline guide.
- Added focused `rf verify --scene`, `rf verify --no-render`, per-scene control checks, bounds and overlap rules, and failure diagnostics.
- Expanded Rune Builder and added skill backups for installer updates. Fixed generated crate import ordering for names that sort before or after the other imports.
- Kept the starter at its own app version 0.1.0 and retained its supported Rune pin. See the [Windows checks](docs/verification.md).

## 0.1.0

- Added the Rune Builder skill, a pinned desktop starter with a shared offline core and two Studio examples, and an installer.
- Added `rf new`, `rf check`, `rf verify`, `rf diff` and Windows packaging with extracted-binary checks.
- Added Windows CI for the factory and generated projects, plus optional local GPU snapshot comparison.
