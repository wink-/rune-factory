# Dispatch browser benchmark

**December 12, 2026** · Windows · Ryzen 7 5700X · Radeon RX 6600 XT · Chrome 159.0.8154.59 headless · Rune `a431624` · Rust 1.99.1

The [Dispatch example](../../components/web-grid/README.md) runs the real Rust grid, shortcut registry and Rune renderer in a browser. For an editable internal grid, 100,000 locally generated rows are workable on this desktop. At a million, keep the full dataset on the server and send a bounded result window. A fast scroll alone would have missed the pauses on whole-view changes.

## What changed

The original browser build sent the combined renderer to every device and used the existing data model. The revised build selects a single module, preallocates the row lookup, reuses indexing scratch space and avoids duplicating unfiltered row order. Extending a query filters its previous matches. Edits and inserts update the sorted order by binary search, retaining insertion order for ties. With a host predicate, filtering runs again so captured state is respected. Units and freight use a typed integer key and four stable radix passes. The revised build also accepts owned text in a JSON snapshot.

The original WASM weighed 7,152,887 bytes with gzip. The new WebGPU and CPU-only path transfers 6,320,466 compressed bytes, **11.6% less**. The WebGL2-capable build transfers 7,163,503. These sizes exclude the JavaScript, HTML and fonts. The loader requests one of the two modules.

## Paired Chrome runs

Each figure is the median of three runs per version. Times are milliseconds. See [individual runs](paired.json) for variation. Both builds ran from loopback in the same browser with fresh contexts, in alternating order within each size. Initial draws can be on the CPU. The interaction measurements below used hardware WebGPU at 1280 × 800.

| Operation | 100k before | 100k after | 1M before | 1M after |
| --- | ---: | ---: | ---: | ---: |
| Build records and index | 90.2 | 77.2 | 1,093.4 | 1,053.3 |
| Navigation to first Rune draw | 564.1 | 596.1 | 1,691.2 | 1,757.4 |
| Sort by freight | 69.0 | 69.6 | 860.8 | 667.6 |
| Reverse sort | 45.5 | 39.5 | 632.0 | 393.9 |
| First filter to 10 matches | 31.2 | 25.2 | 155.5 | 152.2 |
| Narrow 10 matches to 1 | 18.4 | 6.7 | 156.8 | 8.7 |
| Save units in that result | 20.9 | 8.9 | 203.3 | 10.9 |
| Wheel draw interval, p95 | 23.7 | 23.0 | 22.2 | 22.5 |

The strongest improvements are repeated searches and edits. First-draw times increased in this sample despite the smaller download. A first sort of 100k rows stayed about the same. These short local runs do not establish a cold internet load time or a speed guarantee.

## Renderer and interaction checks

All three headless browser runs passed. The final capability checks overlapped, so use the paired runs above for comparisons. The touch check uses browser emulation. Physical mobile devices, Firefox, Safari and assistive technology were outside this run.

| Browser and raw results | Automatic renderer | WebGPU hidden | Forced CPU |
| --- | --- | --- | --- |
| [Chrome 159](chrome.json) | WebGPU | WebGL2 | CPU |
| [Edge 159](msedge.json) | WebGPU | WebGL2 | CPU |
| [Chromium shell 149](chromium.json) | CPU | CPU | CPU |

WebGL2 had a long startup on the Radeon host. With WebGPU hidden, Chrome drew the 100k grid on the CPU after 619 ms and the harness observed WebGL2 at 33.7 s. Edge drew on the CPU after 550 ms and switched at 31.2 s. The CPU surface keeps the app usable while the graphics device starts. For a deployment targeting WebGL2-only machines, compare this path against `?renderer=cpu` on the target hardware. The shell had a software adapter and stayed on the CPU.

## What limits scale

- The initial Rune tree held 925 elements and the accessibility mirror exposed 53 row roles including the header and buffered rows. The count stayed constant over the tested sizes. Scrolling a million rows remained smooth on this host. The updated app had about 278 MiB of WASM linear memory allocated at rest at that size. Browser memory and GPU memory are additional.
- A CPU profile of repeated million-row sorts showed substantial work collecting and reconciling virtual row keys. Even after accelerating numeric comparison, changing the row order can pause the main thread. The first full scan of the text index also remains proportional to the number of rows.
- For a Laravel-backed grid, order and filter the full result on the server, use a stable ID as the final sort key and return a limited window. Keep selection and edits keyed by that ID. The sample GET route verifies snapshot delivery. Real query latency, paging, authorization, durable edits and deployment to Laravel Cloud remain separate integration work.

## Reproduce the current build

From the root, run the following with installed Chrome.

```powershell
pwsh -NoProfile -File scripts/check-web.ps1 -Setup -Browser chrome -Runs 3 -Million
```

The [harness](../../scripts/browser/check.mjs) checks loader errors, one WASM download, accessibility roles, keyboard navigation to the last row, Unicode search, real clipboard content, invalid and valid edits, command palette, persisted shortcuts, density, theming, pinning, touch and responsive bounds. The local HTTP fixture exercises a normal launch without probes and a malformed response. The timing checks also assert numeric sorting, correct filtered values, actual wheel movement, a bounded tree and idle draws. No fixed hardware speed is required to pass.

- `firstDrawMs` uses the browser navigation clock at the first Rune frame callback. `modelMs` covers synthetic records and the Rust index. The browser can reuse compiled code. The host compresses assets before starting the test. No database fetch is included in the timing runs.
- The harness observes the CPU surface and the active canvas context. For the fallback test it hides the WebGPU API before startup. It also requests a CPU-only run. `rendererObservedMs` measures when the harness first confirms the renderer or explicit fallback, including polling and test setup.
- The wheel test sends 48 real wheel events and measures the gaps between Rune draw callbacks. These intervals are not a direct display refresh measurement. The idle check observes 400 ms after startup settles.
- Interaction timings run from the DOM event to the next Rune draw. The harness independently checks the resulting state. The first search inserts `sh-00004` as a single edit, appends `2`, then selects the match and saves 123 units. Timings exclude typing time, clipboard permissions, network requests and storage writes.
- `paired.json` preserves the original comparison. The regular command measures only the current checkout. The paired runs recorded the renderer after a fixed startup delay. The current harness also waits for the renderer decision, which matters when WebGL2 is slow to initialize.
