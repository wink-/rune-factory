# Rune Grid

Experimental standalone Web Component for client-side tables. Serve the package files together from the same origin as the host page over HTTP or HTTPS, with the `.wasm` file served as `application/wasm`.

```html
<rune-grid id="orders" height="480" storage-key="orders-v1" label="Orders"></rune-grid>
<script type="module">
  import "/grid/grid.js";
  const grid = document.querySelector("#orders");
  grid.columns = [
    { field: "name", title: "Customer" },
    { field: "count", title: "Items", type: "number", editable: true }
  ];
  grid.rows = [{ id: "a", name: "Aster Office", count: 14 }];
  grid.options = { multiTerm: true, highlightMatches: true, remember: true };
  grid.addEventListener("cell-change", event => console.log(event.detail));
  await grid.ready;
</script>
```

## Install and serve

For a local npm tarball, run `npm install ./rune-factory-grid-0.1.0-experimental.1.tgz` and copy the contents of `node_modules/@rune-factory/grid/` to the application's public `grid/` directory. You can also use the build directory directly. The browser needs the entire asset tree including `snippets/`, the frame, three fonts, and the WASM module. Keep the notices alongside them. Enable compression, deploy these files together under a versioned path and update the import when changing versions.

Import the module once on the client. It registers the element and loads the runtime on the first connected grid with columns. Bundlers that only copy the entry JavaScript will miss the sibling assets. A host with a restrictive content policy must allow same-origin frames, scripts, fetches, styles, fonts and WebAssembly compilation. The child page must allow its parent to embed it. Use HTTPS outside local development.

## Data and events

- Give each row a unique, stable nonempty string or safe integer `id`, or set `id-field="sku"`. Event and selection IDs are strings. The ID column is read-only. Each declared field becomes a text cell by default. Use `type: "number"` with finite numbers for numeric comparison and editing. Null and missing values display as empty cells. Widths are in pixels. Omit width for flexible sizing.
- Assign arrays to `columns` and `rows` and a plain object to `options`. Changes in one turn are batched. Replacing these properties or changing the label, theme, ID field or storage key rebuilds a snapshot with the current query and saved preferences. It resets transient sorting, selection and drafts. Mutating objects in place does not refresh the grid.
- Await `grid.ready` once per connection to use the first drawn frame. Call `grid.search("off port")`, `await grid.sort("count", true)` for descending order or `await grid.resetColumns()`. These methods submit changes; search and property replacement return the viewport to the top, while sorting and resetting columns preserve the current scroll position. Subscribe to `state-change` to observe the resulting draw. `grid.state` includes the filtered count, first and last row IDs, selected IDs, sort, query and column preferences. See `grid.d.ts` for exact types.
- A committed edit updates the element's row snapshot and emits `cell-change` with `{id, field, oldValue, value}`. The host owns saving data. The original array stays unchanged. Listen for `grid-error` for invalid input or startup errors and `storage-error` for unavailable storage. On startup failure the pending ready promise rejects; `sort()` and `resetColumns()` reject with the same error until corrected input retries. Correct the input and supply it again to retry.
- Set `label` to a meaningful accessible name. Use `height="480"`, CSS sizing or the 440px default. Add `dark` for dark mode. Set `renderer="cpu"` before connecting to force the CPU canvas.

## Search and layout

All search terms can match anywhere across a row, case-insensitively. Matching text is highlighted. Set `multiTerm: false` for a phrase or `highlightMatches: false` to disable highlighting. The search menu lets the user change both settings.

Column adjustments are temporary until the host supplies a `storage-key`. Scope the key per account, table and schema version. With a key, adjusted widths, order and hidden fields are remembered in local storage. Set `remember: false` to disable all three or `remember: {hidden: false}` to skip one. Use independent keys for independent layouts. Only column preferences are saved.

## Limits

This is a client-side snapshot grid. Each element contains a same-origin iframe in its shadow root. The page shares one compiled module, but each instance owns its own memory, copied records, search index and canvas. Frame isolation also means page CSS and keyboard shortcuts do not automatically reach inside. The frame is unsandboxed same-origin content and can access the host page, storage and cookies; do not host untrusted content on the same origin. The component uses Rune's semantic DOM for assistive technology, which can update later than the canvas. Test with your target browser and screen reader before shipping. Server paging, arbitrary HTML cells and incremental data updates are outside this prototype.

## Build from the Rune Factory checkout

Run in PowerShell 7.3+ with Rustup, the repository's Rust toolchain and npm. Use `-Setup` on the first build to install the target and matching local wasm-bindgen CLI.

```powershell
pwsh -NoProfile -File scripts/build-grid-element.ps1 -Setup
npm pack ./build/grid-element --pack-destination build
```

The output in `build/grid-element/` uses the optimized delivery profile. `-Quick` selects a faster development build. The repository's `benchmarks/standalone/` directory contains a plain HTML host, interaction checks and a repeatable AG Grid comparison. None of the benchmark dependencies ship in the component.
