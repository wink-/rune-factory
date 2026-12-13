# Dispatch release benchmark

**December 12, 2026** · Loopback on Windows x64 · Ryzen 7 5700X · Radeon RX 6600 XT · Chrome 159.0.8154.59 headless · PostgreSQL 17.12 · Laravel Rust 0.3.0 · Rune `a431624` · Rust 1.99.1

The [standalone application](../../templates/dispatch/README.md) served the test from a local release build. The database contained 1,000,000 rows. The WASM client received up to 100 rows per page. See the [measurements](results.json) and [browser test](../../scripts/browser/live-check.mjs).

## Browser

| Measurement | Observed | Target |
| --- | ---: | ---: |
| WebGPU or CPU module, Brotli | 3,603,676 bytes | < 4,000,000 bytes |
| WebGL2-capable module, Brotli | 4,116,524 bytes | < 4,000,000 bytes |
| Authorized preview, new Chrome process | Unobserved | Report separately |
| Authorized preview, second empty context | Unobserved | Report separately |
| First Rune draw in a newly launched Chrome process | 506.1 ms | < 400 ms |
| First Rune draw in a second empty browser context | 420.2 ms | < 400 ms |
| Authenticated reload, median of three | 167.8 ms | < 400 ms |
| Freight sort, median and p95 | 57.1 and 70.6 ms | Median < 150 ms |
| WASM linear memory, after startup and after interactions | 20.4 and 20.4 MiB | < 75 MiB |
| Wheel draw intervals, median and p95 | 16.4 and 20.4 ms | Median ≤ 16.7 ms |

The authenticated preview uses the first authorized response and displays read-only DOM rows while Rune initializes. Chrome element timing tracks the first shipment. “Unobserved” indicates that Chrome did not report a presentation timestamp for the preview. No user input time is included. Rune's first draw can use the temporary CPU canvas. The active renderer for the interaction measurements was **webgpu**. The separate CPU and no-WebGPU runs observed cpu and webgl2. Renderer readiness is the time at which the harness observed the active canvas. WebGL2 takeover took 25.7 seconds on this host. The CPU canvas can already be serving the grid during takeover.

Chrome reported preview paint at 64 ms in CPU-only mode and 60 ms in the no-WebGPU run. The harness also held back the module to check that invalid credentials yielded no rows, a reader saw the first shipment, and Rune removed the preview. The primary run had no preview timestamp, so only the Rune draw is available for its startup comparison.

The loader fetches one module. Sizes exclude HTML, fonts, JS and CSS. Cold starts include module transfer and compilation. Reloads can benefit from browser caches. Timings start at navigation. Sorting uses ten alternating Freight header clicks, from pointer release until a draw with the correct first result. The scroll test uses 32 wheel inputs and verifies that the top row changed. Draw intervals describe Rune callbacks and do not establish sustained display FPS. Linear memory excludes GPU and JS allocations.

The primary download, memory, median sorting and median wheel intervals met their targets. The cold WebGPU draw and the WebGL2 download missed theirs. A Binaryen optimization trial shrank the raw files but increased the compressed downloads, so the release uses the Rust delivery profile and Brotli without that extra pass.

## Server

Eight concurrent clients completed 64 page requests, including response parsing, in 74 ms. Median latency was **2.8 ms** and p95 was **40.7 ms**. Requests alternated sort fields and directions. This short local burst does not estimate sustained throughput or Cloud latency.

| Query | First request in series | Median of five |
| --- | ---: | ---: |
| Exact shipment ID | 1 ms | 1 ms |
| Destination text | 2.2 ms | 2.2 ms |
| No match | 1.9 ms | 1.5 ms |

The query timings use authenticated HTTP against a running database. They exclude the search field's 120 ms debounce. The fixture had already been queried. Two simultaneous submissions of the same version produced one successful write and one HTTP 409. A stale second row rolled back a multi-row paste. A separate browser context observed the editor’s change over a server-sent event stream.

## How the architecture changes the workload

The [earlier in-memory benchmark](../browser/README.md) used 277.9 MiB of WASM linear memory and measured a median 667.6 ms sort for one million local rows. Here PostgreSQL owns ordering and returns only one page. This changes the amount of work in the browser. The two tests use different data boundaries, build profiles and sampling methods, so the difference cannot be attributed to the renderer alone.

## Reproduce

From the repository root run `pwsh -NoProfile -File scripts/check-dispatch.ps1 -Setup -Fallbacks` on a Windows x64 test machine. Use `-SkipBuild` in place of `-Setup` to verify a prepared local build. The harness writes `build/live-results.json` and screenshots under `output/playwright`. Use `-Strict` to enforce the numeric targets on comparable hardware. The default run checks correctness, compression, memory, a bounded page, actual scrolling, numeric Excel cells and measured timings. It leaves the database running for subsequent tests. Use only the disposable fixture.

Browser versions, CPU load and graphics drivers affect these numbers. Re-run a read-only workload on the eventual staging environment to evaluate real network and database latency.
