# Dispatch in a browser

For persistent edits and server-side search, use [Dispatch with Laravel Rust](../../templates/dispatch/README.md). Both hosts use this WASM crate. The instructions below run the static host with generated rows or a bounded JSON snapshot.

Dispatch runs the [Rune Extras grid](../rune-extras/src/grid.rs), its Rust data model and its shortcut registry in WebAssembly. JavaScript chooses the download, starts Rune and optionally fetches a shipment snapshot. The browser renders the same Rune view that the offline Rust test exercises.

Try `off port` in the [live grid](https://wink-.github.io/rune-factory/dispatch/?renderer=cpu). It finds **Aster Office** shipments to **Portland**. Each word can match part of any column in the same row. Order, case and extra spaces do not matter. Add `air` to narrow the results to air shipments.

![Dispatch with a pinned shipment column in the roomy dark theme](../../docs/gallery/dispatch-web.png)

Open **All terms** at the right of the search field to choose **Phrase** or turn off **Highlight matches**. The defaults are All terms and highlighting on. The demo saves these preferences in this browser and clears the search text on reload. Escape closes either panel.

Drag a header divider to resize columns, drag a header to reorder it, or open **Columns** to hide or show a column. Dispatch remembers these changes automatically in this browser when local storage is available. The sample, API snapshot and live shipment grid each have a separate layout. **Columns → Reset columns** restores the starting widths, order and visibility without clearing the active search or sort. See [column persistence](../README.md#column-persistence) for per-grid defaults.

## Run it locally

Use the repository Rust toolchain, PowerShell 7.3+ and Node.js with npm. From the repository root, run

```powershell
pwsh -NoProfile -File scripts/build-web.ps1 -Setup
node scripts/browser/serve.mjs
```

Open [Dispatch](http://127.0.0.1:8088/) and use Ctrl+F to find `SH-000042`. Click its row, press F2, enter a quantity from 1 to 9,999 and press Enter. Ctrl+C copies selected visible rows as tab-separated text. Use **Keys** to rebind commands or **Commands** to run them without a shortcut. The profile is local to the browser origin when storage is available. Browser and OS shortcuts can take precedence. **Edits are local and reset on reload.**

| Query parameter | Effect |
| --- | --- |
| `rows=1000`, `10000`, `100000`, `1000000` | Generate repeatable data in Rust. Default 100,000. Use a million only to stress test a desktop. |
| [`source=api`](http://127.0.0.1:8088/?source=api) | Load the same-origin snapshot instead of generating rows. The preview server returns two fixtures. |
| `renderer=cpu` | Keep Rune on the CPU canvas. |
| `probe=1` | Enable draw timing and `window.readDispatch()`. Each call drains the pending timestamps. Keep this off for real data. |

## Connect an HTTP host

A Laravel Rust application can serve the contents of `build/web-grid/` as a directory under its public asset path. Keep the relative paths, including both JS/WASM pairs, `snippets/`, the three Inter font files and the font licenses. The build uses the pinned Rune source and a matching local wasm-bindgen CLI. The host does not need Rust, Node or a running Rune process to serve these static files.

Use HTTPS outside localhost. Send `application/wasm` for WASM and a JavaScript MIME type for modules. Enable gzip or Brotli. The filenames are stable, so deploy each release together under a versioned path or revalidate the assets. Allow font loads and module imports from that origin. The loader chooses one WASM download per navigation. The WebGL2-capable bundle is selected if the adapter probe cannot find hardware WebGPU. Rune starts with a CPU canvas while it tries to initialize the device.

With `?source=api`, supply a GET route at `./api/shipments` relative to the page. For example, mounting the page at `/dispatch/` puts the route at `/dispatch/api/shipments`. Return a JSON array like this one.

```json
[
  {
    "id": "WH-012",
    "client": "North Loop",
    "destination": "Montréal",
    "mode": "Air",
    "status": "In transit",
    "units": 12,
    "cents": 14235
  }
]
```

Provide unique nonempty string IDs, text fields, integer units in the editable range and freight in unsigned 32-bit cents. An empty array is valid. Missing fields, duplicate IDs and invalid quantities reject the snapshot. The grid displays a load error on request or validation failure. The host owns authorization. No write endpoint is called.

The grid sorts and searches the supplied snapshot. For a large database, implement server-side ordering, search and cursor pagination before exposing a window of records. Keep stable IDs across windows and distinguish page selection from selection across all matching records. The current example does not implement remote pagination, synchronization or durable writes.

## Verify

```powershell
pwsh -NoProfile -File scripts/check-web.ps1 -Setup
pwsh -NoProfile -File scripts/check-web.ps1 -SkipBuild -Browser chrome -Million
```

Setup adds the WASM target through Rustup and installs the locked wasm-bindgen version and Playwright under `build/web-tools`. The default browser uses Playwright's headless Chromium shell. Use `-Browser chrome` or `-Browser msedge` for an installed browser. Use `-Runs 3` to repeat each measurement. Omit `-SkipBuild` after code changes.

See the [benchmark and limitations](../../benchmarks/browser/README.md). Reports go to `build/web-results-<browser>.json` and screenshots go to `output/playwright/`. The web check stays separate from the fast workspace checks.
