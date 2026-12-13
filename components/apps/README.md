# Rune Workbench

Five separate Rust desktop applications use one [design system](../DESIGN.md) and the same pinned Rune as the starter. The [domain crate](../../crates/workbench-core/src/lib.rs) belongs to the fast root workspace. The five binaries live in the excluded [components workspace](../Cargo.toml). All start with deterministic local examples.

| App | Try this | What it demonstrates |
| --- | --- | --- |
| [SQLite explorer](src/bin/explorer.rs) | Choose By city, sort by orders, then try an invalid field and recover. Enter a local SQLite file path and choose Open to list its schema. | Background reads, cancellation, bounded previews, dynamic columns and typed sorting |
| [Paper portfolio](src/bin/portfolio.rs) | Select a ticker, sort by price, press Play, then Pause. Switch periods and hover over the chart. | Refresh by stable identity, signed USD amounts, compact rows and a bounded time series |
| [Files](src/bin/folders.rs) | Drag a file name onto a folder, or select a file, open a folder and press Paste copy. Repeat to exercise collision handling. | Tree selection, typed drag payloads, keyboard navigation and a serialized disk worker |
| [Project board](src/bin/projects.rs) | Start task 5 before completing 3. Finish 3 and retry. Edit a dependency, save, change a task and reload. | Relationship validation, recoverable drafts, guarded replacement and local persistence |
| [Text workflow](src/bin/automate.rs) | Cycle the operation button, insert a step, run it, undo and rerun. Unlink the result and reconnect its ports. | Executable graph validation, grouped history, camera fit and stale-result handling |

## Keyboard access

Choose **Keys** or press Ctrl+Shift+K in any app to [change a shortcut](../SHORTCUTS.md). Ctrl+Shift+P opens currently available commands. Use Ctrl+Shift+L to switch theme and Ctrl+Shift+D to change density outside text fields.

| App | Default commands |
| --- | --- |
| SQLite explorer | Ctrl+Enter runs SQL. Ctrl+O opens the database. Ctrl+Shift+X cancels a pending query. |
| Paper portfolio | F5 toggles the stream. F6 advances one tick. Ctrl+F searches rows. |
| Files | Ctrl+O opens a path. Alt+Up goes to the parent. Ctrl+V pastes the selected file outside text fields. |
| Project board | Ctrl+N starts a task. Ctrl+Enter submits it. Ctrl+S saves and Ctrl+O loads from the board. |
| Text workflow | Ctrl+I inserts a step. Ctrl+Enter runs it. Ctrl+Z and Ctrl+Shift+Z move through graph history. |

## Preview and verify

From the Factory root use PowerShell 7.3+ with the [repository prerequisites](../../README.md#install). These commands have no interactive window.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --locked -p workbench-core
cargo test --locked --manifest-path components/Cargo.toml -p rune-workbench
pwsh -NoProfile -File scripts/check-apps.ps1
```

Open `build/apps.html` for 18 named scenes and five narrow views. Select any image for the full PNG. The [script](../../scripts/check-apps.ps1) shares the starter target directory to reuse heavy dependencies. It writes `build/apps.json` with controls, original image paths and SHA-256 hashes. Run `scripts/check.ps1` for the full gate including the generator, gallery, showcase and a fresh Print Desk. The Windows binaries built by the rendering script are in `templates/desktop-app/crates/pulse-studio/target/debug`, named `explorer.exe`, `portfolio.exe`, `folders.exe`, `projects.exe` and `automate.exe`.

## Scope and data

- **Explorer** opens SQLite files read-only. It accepts one query and limits previews to 10,000 rows, 120,000 cells and 256 bytes per text value. Blobs show a size. Sorting operates on the displayed preview. The blank path uses a 12,500-order in-memory store. Only the latest requested result is applied. Cancellation discards a result and long-running SQL has a progress timeout.
- **Portfolio** starts paused with eight fictitious holdings and an initial price history. Play schedules a simulated tick per second. The chart tracks change from the first visible tick. Day change always uses the opening prices. Money stays in integer cents in the model. No market service, account or trade execution is involved.
- **Files** starts in memory. Open uses the path entered by the user. Each tree shows the current ancestors and immediate child folders. Up and Down move focus among item names, Enter opens a folder or selects a file to copy, and Backspace goes up. Paste copy or its shortcut outside text fields creates a new file. The copy buffer belongs to this app. Regular files only, no overwriting, moving or deleting. Lists page at 60 items. The app enumerates the current directory in memory.
- **Projects** supports one predecessor per task. Enter 0 to clear it. Load and Save are explicit. On Windows the local file is `%LOCALAPPDATA%\rune-workbench\project.json`. Replacing a saved project and loading over unsaved changes require a second activation. The app validates a complete board and writes a temporary file alongside the destination before replacing it. There is no synchronization between concurrent editors.
- **Workflow** runs a single connected chain from Source to Result. It supports Trim, Uppercase, Lowercase and Slug. Slug joins alphanumeric groups with dashes and preserves case. Graph changes use the last 100 committed revisions. Steps and results live in memory. No shell, script or network actions run.

## Reviewed scenes

| Explorer | Portfolio |
| --- | --- |
| ![SQLite preview of sample orders](../../docs/gallery/workbench-explorer.png) | ![Simulated portfolio and holdings](../../docs/gallery/workbench-portfolio.png) |
| **Files** | **Projects** |
| ![File and folder navigation](../../docs/gallery/workbench-folders.png) | ![Task lanes and dependencies](../../docs/gallery/workbench-projects.png) |

![Text transformation workflow](../../docs/gallery/workbench-automate.png)

See the [benchmark](../../benchmarks/queue/results.md) for builder results and [Rune Builder patterns](../../.agents/skills/rune-builder/references/application-patterns.md) for the guidance learned here.
