# Rune charts and linked grids

Start with the question the chart answers and the action a reader can take. Use bars for category comparisons, a line for ordered samples, a histogram for numeric ranges and a part-to-whole chart for nonnegative shares with a meaningful total. Give the focused mark a textual value, label and unit. Keep equivalent actions available from the grid or keyboard.

## Choose a layer

In a Rune Factory checkout these are path dependencies outside the fourteen Rune Extras catalog entries. Match the application's Rune pin and feature set first.

- `crates/rune-charts-core` contains plain `Datum`, `Kind`, `Viewport` and `envelope`. Keep aggregation and tests independent of the graphics stack.
- `components/rune-charts` provides `Chart::paint`, `Painting::interactive`, `Painting::hit_test` and a cell `sparkline`. Use the parent design tokens and stable plot keys. The drawing and hit geometry share a view box. Convert pointer coordinates from the actual layout bounds into that space even after resizing.
- `components/rune-dashboard` pairs plots, legends, controls, resize handles and rebindable commands. For a remote grid enable the optional `rune-grid/dashboard` feature. Initialize the panel layout, supply `Data` via `Update.charts` and register `VirtualGrid::on_intent`. See `components/grid-apps` and `templates/dispatch/web/analytics.js` for a working adapter.

Use the action callback to enqueue work after the current Rune event returns. Use the frame snapshot for visible state and viewport changes. An already highlighted mark can be clicked without changing pixels. A host that waits only for `on_frame_drawn` can miss that click. Deduplicate by serial if observing both paths. Test a click after waiting for hover to settle, an immediate click, a cancelled drag and a keyboard command with the pointer stationary.

## Keep the chart and table consistent

- Aggregate the entire matching query before paging. In `templates/dispatch/rune-laravel/src/analytics.rs` the server derives the tenant, validates schema fields, shares predicates with the grid and reads both panels with one revision. Bound the result and give an explicit error for excess groups. Keep query identifiers and values out of executable SQL except through the server allowlist and bound parameters.
- Separate stable dimension keys from formatted labels. Apply scaling once for money, ratios and rates. Use integer minor units for accounting and editing. Sort numeric bins by numeric lower edge, include empty intervals and test inclusive boundaries against actual rows.
- Match each reply to its query, panel configuration, selected series and revision. Cancel stale requests and check a generation before applying results. Drop stale brushes when the key sequence changes. Keep hover local. Commit a filter only on a distinct action and clear it through the normal grid query.
- Scope saved panels, sizing and key bindings by account and app. On narrow layouts make both panels reachable. Test the retired binding as well as its replacement. See [keyboard shortcuts](keyboard-shortcuts.md).

## Verify independently

Use a headless Rune runtime for empty, single, signed, constant and zoomed samples. Check the edges and hole of a donut, the zero line of stacked bars and the prominence of one spike in a dense trace. Preserve original indices during reduction so a click still resolves to its source. Keep gaps visible. Avoid generating a widget per point.

In Factory, `scripts/check-dispatch.ps1 -Fallbacks` exercises the prepared app with local synthetic data. The chart tests live in `scripts/browser/chart-check.mjs` and `chart-api.mjs`. Inspect screenshots at desktop and phone widths in both themes. Report reduction time, query time, browser input-to-draw latency and delivered bytes separately. A million input values reduced in a few milliseconds establishes only that computation's cost. For sustained frame-rate claims, record presentation intervals and dropped frames on the target hardware. See [performance](performance.md) and [browser verification](browser.md).
