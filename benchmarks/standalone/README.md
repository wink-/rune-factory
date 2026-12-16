# Standalone grid vs AG Grid Community

**AG Grid is the better default for an existing web app on these measurements.** Its compressed runtime was 19× smaller. It reached the expected initial state 4.5× faster and added another grid 6.1× faster. Rune had lower first-search and reverse-sort latency once loaded. The first numeric sort was close enough that the ranges overlap. The main reasons to choose Rune today are shared Rust behavior with the desktop grid and the built-in search and column controls.

This comparison uses the [standalone element](../../components/grid-element/README.md) and AG Grid Community 37.0.0 in a plain HTML page on the same machine. [Raw trials and medians](results.json) include the inputs, endpoint IDs and environment. The demo also provides an [interactive comparison](http://127.0.0.1:18759/report.html) while the local server is running.

## Results

Medians in milliseconds from five independent runs per grid on December 13, 2026. Lower is better. All operations used the 100,000-row client-side dataset. The browser checked the filtered or sorted row count and first and last IDs.

| Work | Rune state | AG state | Rune accessible cell | AG accessible cell |
| --- | ---: | ---: | ---: | ---: |
| Cold load | 612.6 | 137.6 | 730.8 | 137.7 |
| Cached reload | 381.5 | 89.9 | 434.8 | 89.9 |
| First `off port` | 54.2 | 107.2 | 305.2 | 107.2 |
| Repeat `off port` | 49.0 | 32.1 | 299.1 | 32.1 |
| Clear search | 66.0 | 32.0 | 265.8 | 32.0 |
| First numeric sort | 115.6 | 131.7 | 382.5 | 131.7 |
| Reverse sort direction | 65.6 | 120.9 | 332.5 | 120.9 |
| Add a second grid | 358.6 | 58.9 | 433.4 | 58.9 |

**State** measures the first animation frame after observing the correct public result. Rune publishes from its frame-drawn callback. AG Grid exposes its displayed row model. **Accessible cell** also waits for the first gridcell in the semantic DOM to hold the expected ID and allows one more frame. These are browser timing proxies. Neither measures physical display time or a screen reader's speech. Rune's canvas and accessible DOM update separately. The roughly 250 ms lag on searches is a material concern for keyboard and assistive technology users.

Both matched **1,212** shipments with `off port`, from `SH-000010` to `SH-099920`. Rune builds a lowercase row index during startup. The AG Grid Quick Filter cache fills on first use. Even including the first query, the cold start plus first search strongly favors AG. The test measures a complete query, excluding typing and debounce. Clearing precedes each repeat. Numeric sorting uses a permutation of distinct values from 1 to 100,000. Rune can reverse its existing order while preserving ties. Other distributions and changing the sort column can give different results.

**Scrolling** was effectively tied. Median p95 page animation-frame intervals were 16.7 ms for Rune and 16.8 ms for AG. Each run sent 60 wheel inputs of 204 pixels, then clicked the first visible row and verified the expected selection 360 rows down. No sampled interval exceeded 25 ms. These intervals measure page scheduling and can miss skipped grid paints or transient blank rows.

| Resource | Rune | AG Grid |
| --- | ---: | ---: |
| Runtime response bodies | 15,217,535 B | 965,761 B |
| Brotli transfer | 4,633,074 B | 242,781 B |
| Runtime transfer on reload | 0 B | 0 B |
| Fresh grid, JS heap | 10.2 MiB | 31.4 MiB |
| Fresh grid, WASM linear memory | 60.1 MiB | 0 MiB |
| After interactions, JS heap / WASM | 10.7 / 70.1 MiB | 40.7 / 0 MiB |
| Two grids, JS heap / WASM | 12.9 / 131.4 MiB | 61.9 / 0 MiB |

The heap figure is V8 used space after explicit garbage collection, including the page and its input data. Linear memory is the byte length of each WebAssembly memory buffer, including unused capacity. Neither captures total process memory, native DOM, code or GPU allocations. Each Rune instance has its own frame and linear memory even though it shares a compiled module. The second grid uses the original JS array after the first grid has completed all interactions.

## Reproduce

Use PowerShell 7.3+, Rustup and Node 24 or later from the repository root. The first command builds the optimized element, installs locked test dependencies, packs it locally, checks an installed TypeScript consumer and runs browser smoke tests. Omit `-Setup` on later runs.

```powershell
pwsh -NoProfile -File scripts/check-grid-element.ps1 -Setup
node benchmarks/standalone/run.mjs 5 build/grid-results.json
node benchmarks/standalone/serve.mjs 18759
```

Open [Rune Grid](http://127.0.0.1:18759/) or [AG Grid](http://127.0.0.1:18759/?impl=ag). The report uses the checked-in results. Pass `benchmarks/standalone/results.json` as the output path to deliberately replace them. CI runs the package and interaction checks with the faster `-Quick` profile. Use the delivery build for performance runs.

## Test design and limits

- AMD Ryzen 7 5700X, Windows build 26300, headless Chromium 149.0.7827.55, 1280 × 860 viewport, 1200 × 560 grid area, 34 px rows. Same seven [columns and records](data.js), including editable numeric units. Tests run sequentially with alternating library order. Fresh browser and cache per cold run, followed by a reload in the same page. Filter, sort and scroll run on that reloaded instance. Each trial uses the median of five repeats or six clears before the median across trials.
- Timings start just before importing the grid library, after identical in-memory data generation. They include JS-to-WASM serialization and indexing. The loopback server precompresses response bodies with Brotli quality 9. Byte counts cover requested library files, including Rune frames, fonts and scripts. They exclude HTTP headers, the shared test host, sample records and development dependencies. A real network can amplify the size difference.
- Rune uses the delivery profile with the CPU canvas forced for reproducibility, persistence off and match highlighting disabled for the timed run. The ordinary demo uses defaults. AG uses a [minified selection of Community modules](ag-entry.js), [Quick Filter caching](https://www.ag-grid.com/javascript-data-grid/filter-quick/) and row animation disabled. Implementations differ in their controls, overscan and rendering model. See [AG Grid modules](https://www.ag-grid.com/javascript-data-grid/modules/) and [column state](https://www.ag-grid.com/javascript-data-grid/column-state/).
- [Smoke tests](check.mjs) check grid, header and cell roles, arrow navigation and search for both products. Rune also exercises keyboard search, editing, saved widths, order and hidden fields, independent instances, removal, remounting, schema replacement and invalid data recovery. Real screen readers, mobile, other browsers, GPU timing, server-driven grids and AG Enterprise features are outside this run.

The next useful Rune experiments are to reduce the runtime payload, avoid copying the full JS snapshot on every replacement, and shorten the gap between canvas changes and semantic updates. Rerun the same harness before making a broader deployment decision.
