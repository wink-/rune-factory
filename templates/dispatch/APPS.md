# Workbench in the browser

[Run the local fixture](README.md#run-the-local-fixture), then open [Workbench](http://127.0.0.1:8091/apps.html). For the prepared release, use [port 8092](http://127.0.0.1:8092/apps.html) after starting the Release command. Use `pwsh -NoProfile -File scripts/dispatch-local.ps1 Keys` privately in a local terminal. The editor can try every workflow.

![Workbench showing available apps](../../docs/gallery/web-apps.png)

## Try the six grids

| App | Local data | Try this |
| --- | ---: | --- |
| Portfolio | 16 fictional securities | Change share count or cost, then start Live quotes and watch the market value change. |
| Inventory | 2,500 SKUs | Use Scan SKU with `SKU-00000`. Receive units and inspect History. |
| Accounts (CRM) | 120 deals | Select `D-1000`, choose Related contacts, sort by stage then value, and save that view. |
| Ledger | 1,200 entries | Select `JE-10000` and `JE-10001`. Reconcile checks the difference in integer cents before marking a balanced selection cleared. |
| Operations | 32 nodes | Use Live metrics for changes to throughput, latency and error rate. The chart shows recent totals. |
| Dispatch | 1,000,000 shipments | Scroll through overlapping windows. Choose Go to and enter `1000000` to reach the final shipment in ID order. |

![Portfolio with candlesticks, volume, a sector breakdown and per-holding sparklines](../../docs/gallery/charts-portfolio.png)

All sample records are synthetic. The two simulated feeds write to the database every 2.5 seconds while the tab runs them. They update up to the first 16 records in the loaded window. Other sessions see the changes. Pause the feed before editing. Ledger demonstrates a balanced selection in the UI. The generic editor also allows direct changes to amount and state. An accounting system would need server-enforced posting and reconciliation rules.

- Click record IDs to select up to 100 rows across windows. Double-click a row or use Edit. A stale version cancels the whole batch. Refresh or changing the query clears selection.
- Use Filter for search and up to 16 conditions. All conditions must match. One of takes up to 40 comma-separated values. Sort accepts multiple priorities, with ID breaking ties. Group accepts up to 100 buckets. Subtotals opens a bucket and Collapse returns to the parent query.
- Columns controls order, widths, visibility and left pinning. Keys changes shortcuts. Views saves the active query and layout. Preferences follow the account and app. Ctrl/Cmd+F filters, Ctrl/Cmd+G jumps and F2 edits.
- Export queues a CSV of all matching rows and fields in query order. The original [paged Dispatch](README.md#use-the-grid) offers rectangular paste, undo, frozen rows and page-only CSV/XLSX. Both use the same shipments and versions.
- The grid uses Rune and Kit Table. The browser host implements authentication, app selection, dialogs, networking and file downloads. An authorized read-only preview can appear during compilation. It honors column visibility. When WebGPU is absent the Workbench loader defaults to CPU rendering. Append `&renderer=webgl` to an app URL to test the larger WebGL2-capable module.

## Inspect the grid

Open `apps.html?inspect=1` and choose an app, or open a grid directly with `apps.html?app=inventory&inspect=1`. In the page console, `await window.inspectGrid()` returns a fresh read-only report. Select an item and compare the `grid.edit` entry in `commands`. Open Filter and check that the dialog blocks grid commands. The call accepts no command or input. Switching apps keeps inspection on and starts a fresh history.

The [Rust projection](../../components/rune-grid/src/inspection.rs) includes aggregate state and up to 32 recent requests and changes, with no row contents, identity, text input or request payload. Close the tab or reload without the flag to stop recording. The separate development flag `probe=1` exposes actual records and is unnecessary for inspection. Server access checks still apply. The [browser test](../../scripts/browser/inspection.mjs) uses mock responses with the compiled WASM.

## Use the charts

1. In [Portfolio](http://127.0.0.1:8092/apps.html?app=portfolio), select **ARC** in the Ticker column. The left chart switches to the holding's 64 simulated daily observations. The right chart highlights its sector. Select a donut segment or a legend entry to filter the entire grid. Use **Clear** to return to all holdings.
2. Drag across a series to zoom. Pan with the arrows, use **Fit** to reset or **Filter** to apply a supported range to the grid. Price history belongs to a holding, so choosing a candle filters by ticker. Live observations allow zooming within the session.
3. Select **Edit** in a chart header to switch presets, or choose a chart type, grouping field, measure and calculation. Drag the center or lower handle to resize. The app saves both panel definitions and their size per user. On a phone use the switch button to reach the other panel.
4. **Charts** or Ctrl/Cmd+Shift+D hides or restores the dashboard. Alt+Down switches panels, Alt+Left and Alt+Right move between marks, and Alt+Enter filters by the focused mark. **Keys** lets you change these shortcuts and assign zoom, pan, fit, range and configuration commands.

| App | Useful comparison |
| --- | --- |
| Portfolio | Change **Price & volume** to **Daily performance** or **Trading volume**. Compare sector totals with the **Position size** treemap. |
| Inventory | Choose **Quantity distribution** and click an interval to inspect its SKUs. **30-day turnover** averages each SKU's units sold divided by average stock. |
| Accounts | The funnel counts deals at the selected stage or later, excluding lost deals. **Win rate by company** divides wins by all deals in the current scope. |
| Ledger | Inspect **Open balance changes** by date. Brush a date range and filter to those entries. The debit and credit comparison uses integer cents from the same query. |
| Operations | Start **Live metrics** to collect up to 96 observations for the current filter during this session. Compare node latency and error rates on a scatter plot. |
| Dispatch | Click **Delayed** to narrow the one-million-row sample. Status counts cover the full result even when the client holds only 192 records. |

![Portfolio in dark mode](../../docs/gallery/charts-night.png)

[View the phone layout with trading volume](../../docs/gallery/charts-phone.png)

The [chart endpoint](rune-laravel/src/analytics.rs) accepts one or two projections in a read-only snapshot. It uses the same tenant, filters, search and expanded group as the grid. A panel accepts up to 512 categories or up to 16 histogram bins. An oversized category request returns a panel message. A categorical filter accepts up to 40 keys. Numeric bins and long ledger date ranges use inclusive bounds. Rendering uses floating-point values. Continue to use the original minor-unit values for writes and reconciliation.

See the [component guide](../../components/rune-charts/README.md) and [chart measurements](../../benchmarks/charts/README.md). A private deployment must supply its own price history and inventory measures. Migration 2 creates the schema. Only the local sample command creates fictional data.

## Accounts and storage

The local `sample` command installs Alex (editor), Sam (reader) and Morgan (admin) in `main`, plus Jo (editor) in `studio`. Each account uses its own bearer key. The second tenant has independent copies of five datasets. Both shipment interfaces are restricted to `main`. Readers can save preferences and export. Editors can write and read their own last 100 audit events per dataset. Administrators can inspect the latest 100 changes by all editors in their workspace.

For a private instance run `dispatch-server provision` first. It applies the grid migration under a transaction lock and checks the checksum of previously applied SQL. Add a new numbered script in [accounts.rs](rune-laravel/src/accounts.rs) for a grid schema upgrade. The shipment tables use the separate idempotent [schema](sql/schema.sql).

1. Supply `GRID_TENANT`, `GRID_USER`, `GRID_ROLE` (reader, editor or admin) and `GRID_ACCESS_KEY` to the provisioning process through its environment. Use a separate random key per user, for example 32 random bytes encoded as hex.
2. Run `dispatch-server account` to grant access or rotate the key. The database stores its SHA-256 digest. Remove the raw key from the process environment after use. The web client keeps it in session storage until sign-out. Use HTTPS outside loopback.
3. Run `dispatch-server revoke` with the tenant and user to disable the account. Run the local sample generator only on disposable data. It re-enables the demo accounts.

This template uses personal access keys. Integrate your identity provider for managed sessions. Export files are streamed to temporary storage on one process, capped at three active jobs and 24 retained jobs, with a ten-minute lifetime after completion. The browser builds a Blob for the download. Use shared job state and object storage before scaling to multiple replicas. Cloud deployment remains unverified.

## Reuse the grid

| Layer | Where to start |
| --- | --- |
| Shared Rust contract | [rune-grid-protocol](../../crates/rune-grid-protocol/src/lib.rs) defines schema, records, filters, sort order, groups, windows and versioned edits. |
| Rune view | [rune-grid](../../components/rune-grid/src/lib.rs) builds a `VirtualGrid` from a `Start` payload. Use `view`, observe `VirtualGrid::snapshot` after drawing, and deliver `Update` values through the app handle. |
| Charts | [rune-charts](../../components/rune-charts/README.md) draws Rune shapes. [rune-dashboard](../../components/rune-dashboard/src/lib.rs) handles gestures and layout. [analytics.js](web/analytics.js) maps chart keys to grid filters and [chart-options.js](web/chart-options.js) defines the presets and editor. |
| Browser | [grid-apps](../../components/grid-apps/src/lib.rs) bridges Rune to [workbench.js](web/workbench.js). [panels.js](web/panels.js) holds the forms and app-specific commands. |
| Laravel Rust | [rune-laravel](rune-laravel/src/lib.rs) registers trusted projections from the [catalog](src/catalog.rs). [main.rs](src/main.rs) mounts the endpoints under `/api/grid`. |

For another dataset on the same storage model, define its fields, derived SQL expressions, edit ranges and primary action. Add records scoped to tenant and dataset. Adapt the read and write adapters together for a different physical schema. Keep SQL expressions in the server catalog. Update row versions, audit entries and dataset revision in one transaction. The events endpoint polls revision changes every 750 ms per active subscription. External writers must update versions and revisions too.

The scroll area represents up to 192 resident rows. Go to uses a global row number. The server applies filters, sort and offset in a consistent read transaction per request. A later request can see other writers' changes. The unfiltered shipment view caches one aggregate per process and checks tenant, dataset and revision before reuse. It can read from the nearer end of the index by reversing all sort directions. Deep offsets in the middle or within a filter may still cost more than keyset navigation. See [benchmark and verification](../../benchmarks/workbench/README.md) for the local measurements.
