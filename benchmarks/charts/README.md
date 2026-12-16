# Rune Charts and Dashboard measurements

December 12, 2026 · Windows x64 · Ryzen 7 5700X · Radeon RX 6600 XT · Headless Chrome 159.0.8154.59 · PostgreSQL on loopback · Rune a431624

The [six Workbench apps](../../templates/dispatch/APPS.md) run with both chart panels and the grid visible. These numbers cover one local delivery build on synthetic data. The [pre-dashboard results](../workbench/README.md) provide context. Download and startup measurements include other shared grid changes in the current workspace.

## Three different workloads

| Renderer | Cursor median | Cursor p95 | Updates / inputs | Updates per second |
| --- | ---: | ---: | ---: | ---: |
| webgpu | 11 ms | 14.3 ms | 180 / 180 | 60 |
| cpu | 10.7 ms | 12.8 ms | 180 / 180 | 59.9 |

[Browser results](results.json) cover Portfolio at 1440 × 900 with 64 candles and a sector donut. For each of 49 browser mouse moves Playwright waits for Rune to report the expected focused mark. Latency starts at the captured pointer event and ends at the changed frame snapshot. This includes drawing work up to the host callback. It excludes physical display latency.

The continuous sweep dispatches a synthetic pointer move per animation callback after 12 warmup moves. It counts distinct Rune snapshots observed across the next 180 intervals. This is a short chart interaction test. It cannot establish a sustained frame rate on other plots, browsers, screens or devices.

- **Series reduction.** The [native release example](../../crates/rune-charts-core/examples/charts_measure.rs) processes 1,000,000 scalar samples into 1,200 pixel buckets. It retained 4,724 original indices in the last run. Across 60 timed runs after warmup the median was 0.794 ms and p95 was 0.806 ms. [Reduction data](reduction.json) excludes input creation, transfer, hit testing and rendering. The dense line and area renderers use the same reduction with structured points.
- **Server aggregation.** The [projection test](../../scripts/browser/chart-api.mjs) requests freight by service and record counts by status over 1,000,000 matching shipments. A local round trip including JSON parsing took 250.5 ms median and 447.8 ms maximum across 5 timed requests after warmup. Both sets of group counts were checked against the full result. The browser still holds only 192 grid rows.

## Delivery and regression checks

The [Workbench run](workbench.json) measured 3,627,198 bytes for the Brotli-compressed primary WASM module, 22,453 bytes above the previous build. The explicit WebGL2-capable module was 4,140,951 bytes. Standalone paged Dispatch uses a separate module. A Cargo dependency check on the grid without default features excludes both chart crates.

| Workbench measurement | Local result | Existing goal |
| --- | ---: | ---: |
| First Rune draw | 459 ms | < 300 ms |
| Authenticated reload, median | 164.9 ms | < 120 ms |
| Freight sort, median | 42.6 ms | < 40 ms |
| WASM linear memory after interactions | 18.8 MiB | < 20 MiB |
| Primary WASM, Brotli | 3,627,198 bytes | < 3,000,000 bytes |
| Explicit WebGL2 takeover | 36806 ms | < 3,000 ms |

The functional gate and the optional strict performance targets are separate. Startup, size, median sort time and explicit WebGL2 takeover still exceed those targets. The loader defaults to CPU when WebGPU is unavailable.

## Reproduce

Use a disposable local fixture. From the repository root in PowerShell, run `./scripts/check-dispatch.ps1 -Setup -Fallbacks` on a new Windows host or omit `-Setup` after installation. The script prepares the delivery build, checks compressed assets, builds the standalone server, provisions the local data, and runs the [grid](../../scripts/browser/suite-check.mjs) and [chart](../../scripts/browser/chart-check.mjs) scenarios. Results go to `build/chart-results.json`, `build/chart-reduction.json`, `build/suite-results.json` and screenshots in `output/playwright`. The tests modify and restore sample records and preferences. Leave personal data and production credentials out of this fixture.
