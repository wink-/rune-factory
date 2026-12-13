# Dispatch with Laravel Rust and PostgreSQL

[Workbench](APPS.md) opens six browser grids, including continuously scrolling Dispatch. The instructions below also cover the original page-based Dispatch app.

Dispatch keeps a million example shipments in PostgreSQL. The browser holds one page of 100 records, renders a virtualized Rune grid and sends edits back to the same origin. The [static example](../../components/web-grid/README.md) is useful for an offline dataset. Use this template when different sessions share the data.

![Selecting a block of quantities and freight charges](../../docs/gallery/dispatch-live.png)

## Run the local fixture

Use Windows x64, PowerShell 7.3+, the repository Rustup toolchain, Node.js 24+ with npm and Python 3.10+. Run these commands from Rune Factory. The first command installs a project-local PostgreSQL 17 distribution, wasm-bindgen and Playwright, builds the assets, creates the schema, fills an empty table with sample records and runs the server in the foreground.

```powershell
pwsh -NoProfile -File scripts/dispatch-local.ps1 Setup
```

In a second terminal run `pwsh -NoProfile -File scripts/dispatch-local.ps1 Keys`. Open [Workbench](http://127.0.0.1:8091/apps.html) or use a main workspace key in [Dispatch](http://127.0.0.1:8091/). The editor can save changes. The reader can search, group and download. Sign out to clear the key from session storage. The page-based app saves views and shortcut preferences in this browser profile. Workbench stores them per account.

On a fresh load the browser can display the first authorized rows in a read-only preview while WebAssembly compiles. Rune takes over on the first draw. The loader chooses the smaller module when the WebGPU API is present. With no WebGPU API it loads the WebGL2-capable module. Use `?renderer=cpu` for CPU-only rendering or `?renderer=webgl` for the combined build. The browser and Rune determine whether GPU acceleration succeeds.

- Use `pwsh -NoProfile -File scripts/dispatch-local.ps1 Start` on subsequent starts. PostgreSQL listens on loopback port 55489. The ignored directory `build/dispatch-state` contains the database and local credentials. Keep that directory private.
- Use `pwsh -NoProfile -File scripts/dispatch-local.ps1 Test` in the second terminal. Run the test on the disposable local fixture with no other writers. It exercises the page-based app and Workbench, writes to the sample datasets and restores the edited values. Versions, audit entries and database revisions advance.
- The live test defaults to installed Chrome. Set `$env:DISPATCH_BROWSER = "chromium"` to use the Playwright shell installed during setup. GPU availability and timings can differ.
- Stop serving with Ctrl+C. Use `pwsh -NoProfile -File scripts/dispatch-local.ps1 Stop` to stop the fixture database once all servers are closed.

## Use the grid

| Action | Behavior |
| --- | --- |
| Search or sort | Search covers the database. By default each highlighted term must match the same row, in any order. Open All terms to choose Phrase or disable highlighting. Try `off port` for Aster Office shipments to Portland. Each page uses a cursor, with shipment ID breaking sort ties. Previous returns to an earlier cursor. A new search or sort starts at page one. |
| Click, Shift-click or Shift + arrow | Extend a rectangular selection within the current page. Copy as tab-separated text. |
| Double-click or Enter | Edit Units or Freight. Enter commits and Escape cancels. Units range from 1 to 9,999. Freight uses integer cents up to $20,000,000. |
| Ctrl/Cmd + V | Paste a rectangular block starting at the selection, or fill it with one value. Every edited cell must be writable. The transaction succeeds or fails as a unit. |
| Undo and redo | The tab remembers up to 50 edits. A conflict reloads the page and clears stale history. Undo also checks row versions. |
| Freeze row and Pin first | Keep up to three shipment summaries above the table across pages. The first visible column stays in place during horizontal scrolling. |
| Group | See counts, units and freight totals by status, service or city across the search results. Choose a bucket to filter the grid. |
| Fields and Columns | Toggle groups of related columns or individual fields. Reorder and resize using the header. |
| Views | Save the search, grouping filter, sort, pin and column layout by name in local storage. Frozen shipment summaries are session-only. |
| Export | Download the current page in its current order, including all seven fields, as CSV or an Excel workbook. |

## Adapt the template

The [Rune view](../../components/web-grid/src/live.rs) builds the controls and applies asynchronous responses through `AppHandle::update`. The reusable [grid window](../../components/rune-extras/src/grid/window.rs) owns the selection, focus and layout. The host [bridge](web/live.js) sends authenticated requests and ignores superseded search responses. [Cell operations](web/cells.js) handle paste validation and versioned undo.

Start with [schema.sql](sql/schema.sql), the [query allowlist](src/manifest.rs) and [writes](src/updates.rs) when replacing shipments with your records. Update the Rust row, its column definitions, the writable fields in both validators and the [export mapping](src/export.rs) together. Each page reads one consistent database snapshot. Navigating across pages is a live query. Rows can move between pages if another editor changes a sort key.

The Laravel Rust service exposes `GET /api/shipments`, `GET /api/groups`, `POST /api/edits`, `GET /api/events` and `POST /api/export`. Send a bearer key in an Authorization header. A single task per server instance checks the shared revision every 750 ms while the watcher is running. A server-sent event invalidates other sessions. If adding outside writers, increment the row versions and shared revision in the same transaction.

## Prepare a standalone application

For an automated run use `pwsh -NoProfile -File scripts/check-dispatch.ps1 -Setup -Fallbacks`. It prepares the application, verifies compressed files, runs Rust and browser tests on a temporary server on port 8093 and stops that server. The local database remains available. Use `-SkipBuild` in place of `-Setup` to check a previously prepared package. The [manual GitHub Actions workflow](../../.github/workflows/dispatch.yml) runs the same check on a new Windows runner. No Cloud target is required.

After setup, build both renderers with size optimization, link-time optimization and Brotli compression. Verify the resulting app locally in two terminals.

```powershell
pwsh -NoProfile -File scripts/prepare-dispatch.ps1 -Delivery
pwsh -NoProfile -File scripts/dispatch-local.ps1 Release -Port 8092
```

```powershell
pwsh -NoProfile -File scripts/dispatch-local.ps1 Test -Port 8092 -Fallbacks
```

The generated `build/dispatch-cloud` folder has its own Cargo workspace, lockfile, SQL and ready-to-serve `public` assets. It excludes sample data files, local credentials and compiler output. The local-only SQL generator is included. With no output argument the script also updates the development server’s assets. Set `-Out <empty-directory>` to create a separate application. Rebuilding into an existing generated directory replaces generated files. Make custom changes in the source template or keep a separate copy. Use `-SkipBuild` only with up-to-date browser artifacts and `-Quick` for fast development compression.

## Before staging on Laravel Cloud

Deployment is pending. Review the [Laravel Rust deployment guide](https://laravel.com/rust/docs/deployment) against the chosen environment. This app uses Laravel Rust 0.3.0 and was built locally with Rust 1.99.1.

1. Use the generated application directory as the application root. Keep `public` beside the running process. Build with `cargo build --release --locked`.
2. Supply a PostgreSQL URL via `DATABASE_URL` or `DB_URL`. Configure certificate and hostname verification for the database. The database needs the `pg_trgm` extension. Install it with a privileged role if the migration role cannot do so.
3. Set `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL` and a persistent Laravel `APP_KEY` through environment secrets. Configure a single instance for the temporary export queue or provide shared job storage.
4. Run `./target/release/dispatch-server provision` with migration permissions. Create [individual accounts](APPS.md#accounts-and-storage) with the `account` command. Populate your own data separately. The sample command requires the local environment.
5. Start `./target/release/dispatch-server serve` from the application root. It binds using Laravel’s server configuration. Check `/up`, authenticated access, database connectivity, compression, HTTPS clipboard access and event streaming through the proxy. Budget up to 12 database connections per process.
6. Repeat a read-only latency test from the target network. Use an isolated sample environment for write tests. See the [local benchmark](../../benchmarks/dispatch/README.md) for measurement boundaries.
