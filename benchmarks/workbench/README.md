# Workbench browser benchmark

This run predates the chart panels. See the [dashboard measurements](../charts/README.md) for the updated delivery build.

December 12, 2026 · Windows x64 · Ryzen 7 5700X · Radeon RX 6600 XT · Headless Chrome 159.0.8154.59 · PostgreSQL 17.12 on loopback · Laravel Rust 0.3.0 · Rune a431624

The [six apps](../../templates/dispatch/APPS.md) share one client. Dispatch uses a million synthetic shipments and a 192-row window. These [measurements](results.json) cover a local delivery build. [Paged Dispatch](paged.json) was also tested in this run.

## How the scrolling grid changed

The first prototype passed a million virtual keys to Kit Table. It loaded just 192 records but consumed **128.8 MiB** of WASM linear memory and took **540.2 ms** for median Freight sorting. The revised Table only sees real IDs in the loaded window. Rune restores the logical row as windows overlap. This reduced the observed memory to **22.3 MiB** and median sort time to **28.6 ms**. The prototype and final runs also differ in timing instrumentation. Each WebGL comparison includes time for the temporary CPU canvas before GPU takeover. These are engineering observations from individual runs.

| Measurement | Observed | Workbench goal |
| --- | ---: | ---: |
| Primary WASM, Brotli | 3,604,745 bytes | < 3,000,000 bytes |
| WebGL2-capable WASM, Brotli | 4,117,105 bytes | Report separately |
| First authorized preview in a new browser | 224 ms | Report separately |
| First Rune draw in a new browser | 472 ms | < 300 ms |
| Authenticated reload, median of three | 184.4 ms | < 120 ms |
| Freight sort, median and p95 | 28.6 and 66.3 ms | Median < 40 ms |
| Jump to the last record | 388 ms | Correct control for SH-999999 |
| WASM linear memory after interactions | 22.3 MiB | < 20 MiB |
| WebGPU observed | 1243 ms | Report separately |
| No WebGPU, CPU first draw | 380 ms | Report separately |
| Explicit WebGL2 first draw and takeover | 393 and 24935 ms | Takeover < 3,000 ms |

A fresh browser started with an authenticated reader and a warm database. First draw may be on a temporary CPU canvas. Reloads can reuse the browser cache. The launcher-to-grid navigation in a separate context took 368 ms. The test delayed WASM independently to verify the read-only preview and handoff. Workbench starts on CPU when WebGPU is missing. WebGL2 remains opt-in because the measured takeover is slow.

Sorting uses eight alternating header clicks and nearest-rank percentiles. Timing starts at pointer release and ends at a Rune frame with the requested direction and matching first record. The jump runs until the last record's selection control is available. Linear memory excludes JavaScript, browser, database and GPU memory. Module sizes exclude JavaScript, styles, fonts and HTML.

## Database and export checks

The [forward-only query](before-tail.json) took 840 ms to reach the last row. When the exact count is available, the revised query can read the nearest end of the index, invert each key's direction and return the window in the original order. It took 388 ms in the final run. Middle offsets and filtered queries can still require a large scan. The tests compare duplicate-key rows in both directions and check the last three records and an empty window.

An unfiltered shipment summary is cached by dataset, tenant and revision. The repeat page request with totals took 2.1 ms. The test changed one cent and verified both the refreshed aggregate and the filtered total, then reverted the edit. The [previous run](before-cache.json) measured a 207.1 ms reload before adding this cache and the preview. The runs include browser variability.

The filtered inventory CSV had 1,316 records and the complete shipment CSV had 1,000,000 records (58,263,712 bytes). Local job submission, polling, download and line counting took 269 ms and 1631 ms respectively. The browser separately downloaded and checked a 20-record CRM export.

## Reproduce

Use a disposable local database. After [setup](../../templates/dispatch/README.md#run-the-local-fixture), run the following from the repository root.

```powershell
pwsh -NoProfile -File scripts/prepare-dispatch.ps1 -Delivery
pwsh -NoProfile -File scripts/check-dispatch.ps1 -SkipBuild -Fallbacks
```

The [browser harness](../../scripts/browser/suite-check.mjs) exercises the five workflows, scroll reversal, last row, saved views, sign-out with failed preference storage, cross-session changes, narrow layouts and rendering paths. The [API checks](../../scripts/browser/suite-api.mjs) cover permissions, isolation, rollback, totals and exports. The release gate also provisions and revokes a local reader during an active stream. It leaves audit events and higher versions. The default checks enforce behavior and broad memory bounds. Add `-Strict` to enforce the timing and size goals as well. Passing the default checks does not imply the stricter budgets passed.
