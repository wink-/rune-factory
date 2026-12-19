# Rune Extras

For web apps, start with the [component compatibility matrix](COMPATIBILITY.md). The [Laravel Rust template](../templates/dispatch/README.md) shows how to connect the grid to a shared PostgreSQL database. The separate [rune-grid crate](rune-grid) drives [six browser apps](../templates/dispatch/APPS.md) using a bounded scroll window and a shared query protocol.

Rune Extras supplies reusable models and views for desktop applications built with Rune. Start with [the fifteen components](catalog.json), [the showcase](showcase/src/view.rs) or [a second application](evaluation/README.md). The advanced data grid appears in three showcase views and an independent print queue. [Dispatch](web-grid/README.md) runs it as WebAssembly with browser keyboard, clipboard, touch and snapshot tests.

| Inventory with editable bins and quantities | Query builder with nested conditions |
| --- | --- |
| ![Inventory and stock status](../docs/gallery/extras-inventory.png) | ![Service filters and live local matches](../docs/gallery/extras-query-light.png) |
| **Project timeline** | **Workflow graph** |
| ![Days and tasks in five lanes](../docs/gallery/extras-timeline.png) | ![Import, validation and publishing connected across a canvas](../docs/gallery/extras-graph-light.png) |

Use **Keys** or Ctrl+Shift+K to change [keyboard shortcuts](SHORTCUTS.md). Ctrl+Shift+P searches commands for the active component. Ctrl+K opens the showcase page picker. Component actions let the host own keyboard policy and persistence.

The [desktop design system](DESIGN.md) adds a shared Kit palette, typography, density and frame. See [Rune Workbench](apps/README.md) for five complete consumers, including local SQLite, a streaming portfolio simulation and an executable graph. Use `rf extras design --json` to inspect the source and pin.

## Date range picker

Open **Trade log** in the showcase to filter six fictional fills. Run the showcase from the Factory root.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo run --manifest-path components/Cargo.toml --locked -p rune-showcase
```

Open **All dates**. Type dates as `YYYY-MM-DD` or use the calendar's arrow keys and Enter to choose both endpoints. **Last 7 days** includes the supplied today, and **This month** includes the entire calendar month. **Apply** commits both endpoints inclusively. **Clear** empties the draft and **Apply** removes the filter. **Cancel**, Escape, and outside dismissal keep the current filter. The example supplies `2024-02-29` as today. Try `2023-12-29` through `2024-02-29` to show five trades.

Store a `DateRangePicker` on the host state, supply a unique key, a label, today's `CivilDate`, and an optional initial `DateRange`. Pass the host's overlay layer and a `Bind` to `DateRangePicker::view`. Read `committed()` to filter data, or use `view_with_apply` to update host state after Apply. Supply and persist civil dates according to the host's timezone and storage policy. The type accepts Gregorian years 0001–9999. See the [trade-log adapter](showcase/src/trade_log.rs) and use `rf extras date-range --json` for the pinned component source.

### Browser demo

Install the `wasm32-unknown-unknown` Rust target and the `wasm-bindgen` CLI version in the [components lockfile](Cargo.lock). Build and serve on loopback.

```powershell
./scripts/build-trade-log.ps1
python -m http.server 8087 --bind 127.0.0.1 --directory build/trade-log
```

Open [the local demo](http://127.0.0.1:8087/) or [the light variant](http://127.0.0.1:8087/?theme=light). The build script accepts `-Bindgen` if the CLI lives outside PATH. The Chromium test starts its own loopback server. Run `node scripts/browser/trade-log.mjs` with Factory's local Playwright installation, or set `RF_PLAYWRIGHT` to its `index.mjs`.

### Verification

Use the checkout-built `rf` for this showcase so its embedded component sources and catalog match the checkout.

```powershell
cargo build --locked -p factory-cli
./target/debug/rf discover --manifest-path components/showcase/Cargo.toml
./target/debug/rf api DatePicker --manifest-path components/showcase/Cargo.toml
./target/debug/rf extras date-range --json
./target/debug/rf verify --manifest-path components/showcase/Cargo.toml
cargo build --manifest-path components/Cargo.toml --locked -p rune-showcase
New-Item -ItemType Directory -Force build/date-range | Out-Null
./components/target/debug/rune-showcase --snap build/date-range/light-narrow.png --tree build/date-range/light-narrow.json --scene trade-log-light --size 360x690 --settle
./target/debug/rf inspect --tree build/date-range/light-narrow.json --key trade-dates-start
./target/debug/rf verify --tree build/date-range
```

Repeat with the `trade-log` scene for dark mode and `1040x690` for the wide view. Give each capture a distinct filename. Factory's existing-app verify runs locked tests. Use the showcase's headless flags to generate captures. The audit can then verify the saved trees.

This composition uses Rune's keyed text field to reject impossible typed dates, which the pinned segmented date field can clamp. Rune's native range calendar exposes individual selected cells in the desktop runtime. The browser mirror exposes the endpoints through the picker's selection status. The WASM demo exercises the CPU renderer in Chromium, including emulated touch. Physical touch and screen-reader sessions remain unverified.

## Grid search

The search field defaults to **All terms** and **Highlight matches**. Use its menu to switch to **Phrase**, which looks for the text together in order. Each grid can start with different settings. For example, to start with phrase matching and keep highlighting enabled, use `Grid::new("orders", data).with_search_options(GridSearchOptions { multi_term: false, ..Default::default() })`. Use `set_search_options` to change an existing grid. Layouts store these options separately from the query. Old layouts load both defaults.

For styled text cells use `with_text_style` and `GridText::new(color)`. Custom `with_renderer` elements own their content. Use `highlight_matches` with a `SearchQuery` to mark text inside a custom element. Windowed hosts must apply the selected mode on the server.

## Column persistence

By default, `Grid` includes user-adjusted widths, order and hidden column IDs in `column_preferences()`. Flexible columns keep adapting to the available space until someone resizes them. The **Columns** menu follows the header order. **Reset columns** restores the declared widths, order and visibility.

Choose what to remember when building each grid. For example, `Grid::new("orders", data).with_column_persistence(ColumnPersistence { widths: false, ..Default::default() })` remembers order and visibility while letting widths start fresh each session. The three flags are `widths`, `order` and `hidden`. Use `ColumnPersistence::NONE` for a temporary grid. These settings leave resizing, reordering, hiding and explicit saved views available.

The host owns storage. [Dispatch](web-grid/src/browser.rs) uses browser local storage. For another host, scope each key to the user and grid, and follow these steps.

1. Load a `ColumnPreferences` value and call `grid.restore_columns(&saved)` before the first frame. Invalid layouts leave the grid untouched.
2. Keep a copy of `grid.column_preferences()`. After pointer release, check `grid.columns_changed(&saved)` before taking a fresh snapshot. Skip storage entirely for `ColumnPersistence::NONE`.
3. Remove the saved value when the new snapshot is empty. Otherwise serialize it with Serde. Only column IDs and explicit widths belong in these preferences. Use `grid.layout()` and `grid.restore(&layout)` for full saved views that also include sorting, pinning and search options.

## Choose a dependency

- [Rune Charts and Dashboard](rune-charts/README.md) provide single plots, sparklines, linked selections and two resizable panels. Enable the optional `dashboard` feature of `rune-grid` to use them with the remote grid.

- [`rune-extras-core`](rune-extras-core/src/lib.rs) has no dependencies. It owns typed columns, indexed data, predicates, fuzzy ranking, field validation, selection ranges and undoable TSV edits. The root Factory workspace runs its tests without compiling the graphics stack.
- [`rune-extras`](rune-extras/src/lib.rs) provides the interactive views, re-exports the models, Rune and Kit, and uses Kit's `timeline`, `node-graph` and `serde` features. The [UI workspace](Cargo.toml) has its own lockfile. The library enables Rune accessibility. The binary chooses its rendering backends and tooling.
- [`rune-showcase`](showcase/src/main.rs) supplies sample data, a host theme, navigation and preference storage. The library has no dependency on the showcase or Print Desk.

For a portable example that travels with a generated project, see `rf sample datatable`. For a shared component, add the following dependency to your Studio manifest, adjusting the path **from that manifest**. Use `[dev-dependencies]` for example-only use.

```toml
[dependencies]
rune-extras = { path = "../../../rune-factory/components/rune-extras" }
```

Match the Rune SHA from [Cargo.toml](Cargo.toml) in the consuming workspace. Rune `d8452f8` needs no `[patch.crates-io]` entries; an older pin does, and Cargo takes patches from the workspace root. Check the consumer's UI lockfile after resolving the path dependency. Keep it in version control. A model-only consumer can take a path dependency on `rune-extras-core` instead. Both are local crates. Installing `rf` embeds a source index and the UI modules for reference.

### Connect a grid

This example shows the model and view boundary inside a Studio app. The application initializes the model once and gives the view a bounded parent. Each grid instance needs a distinct key.

```rust
use rune_extras::{Bind, Column, Data, Grid, kit::Kit, rune::El};

#[derive(Clone)]
struct Part {
    sku: String,
    count: u32,
}
struct State {
    stock: Grid<Part>,
}
fn stock(rows: Vec<Part>) -> Result<Grid<Part>, String> {
    let columns = vec![
        Column::<Part>::new("sku", "Part", |r| r.sku.clone(), |a, b| a.sku.cmp(&b.sku)),
        Column::<Part>::new("count", "On hand", |r| r.count.to_string(),
                            |a, b| a.count.cmp(&b.count))
            .numeric()
            .editable(|r, v| {
                r.count = v.trim().parse().map_err(|_| "Use a nonnegative integer")?;
                Ok(())
            }),
    ];
    Ok(Grid::new("stock", Data::new(rows, |r| &r.sku, columns)?))
}
fn inventory(s: &State, k: &Kit, compact: bool) -> El {
    let model = Bind::new(|s: &State| &s.stock, |s| &mut s.stock);
    Grid::view(s, k, model, "Inventory", compact)
}
```

See [the complete grid definitions](showcase/src/records.rs) and [Print Desk orders](evaluation/press/orders.rs) for custom health and currency cells, typed numeric comparators and validated quantity writes.

- Keep nonempty, unique IDs stable. `records()` gives insertion order, `row(i)` uses a valid visible index and `get(id)` looks across all records. Search uses cached lowercased display values, including hidden columns. Keep sensitive fields out of the column schema.
- Call `set_filter` with a captured predicate to intersect business rules with text search. Provide a way to call `clear_filter`. Insertions and accepted edits rerun both filters. A full `refresh` accepts the same IDs in insertion order and rejects an active draft.
- Click a header to sort, drag its edge to resize or drag the header to reorder. Use Columns to hide fields or activate sorting with Space. Pin freezes the first visible column. Shift extends selection. Search retains selected IDs. Copy rows exports a header and selected visible rows in displayed column order. TSV is plain text. Apply destination-specific escaping before sending untrusted content to formula-aware software.
- Click an editable value or press Enter on a row. An invalid write retains the draft. Save or Enter commits, Escape cancels. A custom renderer returning a cell overrides the default editor button for that column.
- `layout()` captures sort, hidden columns, order, widths and first-column pinning. `restore()` validates the snapshot before applying it. The [showcase](showcase/src/prefs.rs) saves JSON on explicit request under `rune-extras-showcase` in the user's local state directory. Navigation and scenes do no file I/O. Filters, record edits, command results and form submissions live in memory. Interactive shortcut changes use a separate profile.

## Pinned Rune audit

The table below was checked against local sources at [`8aff10c`](https://github.com/anomalyco/rune/tree/8aff10c78deeaf4ed558d179a70cfb9a8c8eb007/crates/rune-kit-core/src), when this table was last reviewed. Rune `d8452f8`, the current pin, moves Kit's widgets behind the Cargo features `table`, `shell-layout`, `extra-widgets` and `menu`, which this library enables where it uses them; the table's rows have not been rewritten against that revision. Inspect `rf api Table --json`, `rf api Dock --json`, `rf api Timeline --json` and `rf api NodeGraph --json` before adapting the code to another pin. Look under `crates/rune-kit-core/src` and `crates/rune-headless/src` in its checkout.

| Component | Built into Rune at this pin | Behavior added here |
| --- | --- | --- |
| [Data grid](rune-extras/src/grid.rs) | `containers/table` provides virtual rows and columns, frozen columns, reordering, resizing, header sort events and multi-selection | Typed data ordering and edits, search, predicates, rendering hooks, copy and layout snapshots |
| [Query builder](rune-extras/src/query.rs) | Text inputs and buttons | Recursive All/Any groups, comparisons, draft rules and stable editor keys after removal |
| [Property inspector](rune-extras/src/form.rs) | Labeled inputs and switches | Search across field labels, per-field reset to defaults, revert to saved values and atomic apply |
| [Tree grid](rune-extras/src/tree.rs) | Native Tree, table nesting, disclosure and keyboard actions in `table/treegrid.rs` | Checked multi-column branches, visible row indexing and expand/collapse all |
| [Dockable panels](rune-extras/src/dock.rs) | `shell/dock.rs`, split geometry, drop targets and serializable layout | Panel chrome, payloads, maximize controls and validated geometry restore |
| [Command palette](rune-extras/src/palette.rs) | Text input, buttons, focus and scroll actions | Fuzzy ranking, wrapping keyboard navigation, dispatch and dismissal callbacks |
| [Form builder](rune-extras/src/form.rs) | Text inputs, switches and buttons | Text, bounded integers and flags, field errors and atomic submitted values |
| [Spreadsheet](rune-extras/src/sheet.rs) | Two-axis scrolling, keyboard, focus and clipboard transactions | Cell addressing, range selection, a value editor, rectangular paste and undo |
| [Timeline and Gantt](rune-extras/src/plan.rs) | `timeline/view.rs` supplies tracks, clips, zoom, drag/trim previews and transactions | One frame per day, task labels, predecessor and lane validation, history |
| [Node graph](rune-extras/src/workflow.rs) | `node_graph/view.rs` supplies nodes, ports, wiring, pan/zoom, cycle rules and graph events | Add and fit actions, history of committed mutations, undo/redo preserving the viewport |
| [Kanban board](rune-extras/src/kanban.rs) | Text inputs, buttons and scrolling | Multi-lane board, WIP limit enforcement, priority cycling, search, tag filters, quick-add and undo/redo. Reordering moves a card past the cards the filter shows, and a selection the filter hides waits until it is visible again |
| [Tag picker](rune-extras/src/tags.rs) | Text inputs and buttons | Removable tone-coded token chips, fuzzy-ranked suggestions, custom tag creation, limits, Backspace pop and undo. Arrow keys highlight a suggestion; Enter adds the highlighted one or the typed tag |
| [Step wizard](rune-extras/src/wizard.rs) | Buttons, switches and inputs | Guided multi-step progress rail, per-step validation gates, optional skips, completed-step jumping and reset. Forward jumps need every earlier step passed, and finishing re-checks each completed step |
| [Transfer list](rune-extras/src/transfer.rs) | Text inputs and buttons | Dual-pane shuttle picker with independent search, multi-select, locked items, capacity caps, reordering and undo/redo. Add, Remove and the reorder buttons act on the items the pane filter shows |

## Verify the library

From the Factory root, with the [repository prerequisites](../README.md#install) available, run the following commands.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --locked -p rune-extras-core
pwsh -NoProfile -File scripts/check-components.ps1
rf extras
rf extras grid --json
```

Open `build/apps.html` for the five Workbench apps. Open `build/components.html` for the showcase, Print Desk, accessible controls and measured timings. Its linked files are in `build/runs`. The machine-readable report is `build/components.json`. The guide uses relative links, so keep it inside this checkout. The PowerShell script builds the local CLI even when the installed version lacks `extras`. Run `scripts/check.ps1` for the complete repository gate. Both accept `-NoRender` for the offline tests without image capture.

Evidence comes from [core tests](rune-extras-core/tests/models.rs), [showcase interactions](showcase/src/tests.rs), headless scenes in both themes and [the independent application](evaluation/README.md). These components meet the skill's **Reusable** criterion. Production readiness depends on the target app's data scale, security, keyboard and accessibility requirements, persistence, supported layouts and platforms. See [the learning workflow](../.agents/skills/rune-builder/references/component-development.md) for what to check when extending the catalog.
