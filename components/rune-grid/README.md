# rune-grid

Use `VirtualGrid` for a server-managed result set with continuous scrolling. For a local collection or page controls, see the re-exported [Rune Extras grid](../rune-extras/src/grid.rs). These crates are workspace path dependencies.

## Inspect behavior

Use `grid.inspect()` to read the current panel, aggregate state and registered commands. `grid.observe(true)` starts a session-local history with the last 32 events. A request describes a command, route and serial. A change describes the before and after counts, window, revision, dashboard visibility and request status. A request does not establish that a write succeeded. Changes with identical aggregate state do not produce a new event. `grid.observe(false)` drops the history.

Report loading with `Update.busy`, saving with `Update.writing` and export jobs with `Update.exporting`. Clear each flag when that work ends, including on failure. Loading blocks editing and refreshing. Saving also blocks query and configuration commands. A running export blocks a second export.

This projection excludes row IDs, records, identity, search terms, field contents, error text and command payloads. Keep `VirtualGrid::snapshot` private to the host. It includes selected records. See the [browser example](../../templates/dispatch/APPS.md#inspect-the-grid).

## Start a grid

Use the component workspace's pinned Rune version. An app in another workspace needs the same Rune revision from [Cargo.toml](../Cargo.toml); Rune `d8452f8` needs no `[patch.crates-io]` entries. The [headless example](src/tests.rs) creates a million-record model with only 192 loaded records and tests layout at two widths. The [web entry](../grid-apps/src/lib.rs) shows how to connect the same view to a browser.

1. Build `Start` with a trusted `Schema`, initial `Query`, first `Page` with a `Summary`, `Layout`, display identity and edit capability. The schema needs a stable `id` field and a numeric metric. Row values are strings in schema order. Amounts use integer minor units.
2. Pass `VirtualGrid::new(start)?` and `rune_grid::view` to the host. Save the app handle before starting Rune. Read `VirtualGrid::snapshot(runtime)` in the frame callback.
3. Use `VirtualGrid::on_intent` to enqueue self-contained commands such as chart filters even when there is no visual change. When a command needs the updated selection, read it alongside the intent in the frame snapshot. Handle each new `intent.serial` once. The ID identifies toolbar and keyboard actions. The host owns dialogs, persistence and requests. See [workbench.js](../../templates/dispatch/web/workbench.js) for the handlers. Server permissions must be checked independently of disabled controls.
4. When `want` differs from `offset`, request that window. Discard superseded replies. Deliver the page through `VirtualGrid::apply(update, tx)` on the UI thread. Supply the latest logical `top` as `jump` during a window swap and zero on a query reset. A jump is zero-based in Rust and one-based in the browser dialog.
5. Use `Record.id` and `Record.version` when writing selected rows. Refresh totals after mutations, filter changes or a remote revision change. Clear outdated selections. A rejected write must leave the entire batch untouched.

Enable the optional `dashboard` feature for [Rune Charts](../rune-charts/README.md). Set `Layout.dashboard.visible`, supply the panel specs, and deliver `Update.charts` after the first query. Leave the feature disabled for a grid-only build.

[Protocol](../../crates/rune-grid-protocol/src/lib.rs) · [View](src/view.rs) · [Laravel Rust and PostgreSQL example](../../templates/dispatch/APPS.md) · [Browser measurements](../../benchmarks/workbench/README.md)

Run the native tests from the repository root without starting a desktop app.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --manifest-path components/Cargo.toml --locked -p rune-grid
cargo test --locked -p rune-grid-protocol
```
