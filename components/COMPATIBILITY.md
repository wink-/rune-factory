# Rune Extras compatibility

The [catalog](catalog.json) and Factory CLI use Rune revision `8aff10c`. All fifteen components have desktop examples and offline checks. The shared crate compiles for `wasm32-unknown-unknown`. Browser interaction evidence covers Dispatch and the [Workbench grids](../templates/dispatch/APPS.md). A successful library build does not exercise a widget's pointer, keyboard or clipboard behavior.

| Component | Desktop | Browser evidence | Next useful browser check |
| --- | --- | --- | --- |
| [DateRangePicker](showcase/src/trade_log.rs) | Offline Runtime and headless captures | Local WASM trade log, with the selected dates exposed as a status | Physical touch and screen readers |
| Grid · `Grid<R>` | Checked | Local and PostgreSQL-backed interactions | Physical touch, IME and a real screen reader |
| [Standalone grid](grid-element/README.md) · `<rune-grid>` | Browser only | [Chromium](../benchmarks/standalone/README.md) search, editing, keyboard, column preferences, mounting two grids and reconnecting | Screen readers, touch and non-Chromium browsers |
| Remote grid · `rune_grid::VirtualGrid` | Offline Runtime | Scroll, jump, filters, sorts, layout, groups, edit, export and live refresh | Touch momentum and high network latency |
| [Rune Charts](rune-charts/README.md) | Geometry and hit tests for 19 kinds | Hover, click, brush, pan, zoom, legend and histogram filters | Physical touch, assistive technology and dense traces on lower-power devices |
| [Rune Dashboard](rune-dashboard/src/lib.rs) | Offline grid runtime and key rebinding | Two panels, phone switching, saved sizing, editing, linked selections and live updates | Keyboard-only resizing and multiple screen readers |
| Query · `QueryBuilder` | Checked | Compiles | Nested field editing and focus restoration |
| Inspector · `Form::inspector` | Checked | Compiles | Narrow groups and error focus |
| Tree · `TreeGrid` | Checked | Compiles | Expand, collapse and arrow navigation |
| Dock · `Panels` | Checked | Compiles | Pointer capture and pane resizing |
| Palette · `CommandPalette` | Checked | Compiles | Browser shortcut conflicts and focus return |
| Form · `FormBuilder` | Checked | Compiles | IME, validation and tab order |
| Sheet · `Spreadsheet` | Checked | Compiles | Clipboard permissions and multi-cell paste |
| Timeline · `Plan` | Checked | Compiles | Horizontal wheel and drag |
| Graph · `Workflow` | Checked | Compiles | Zoom, pan and node drag |
| Kanban · `Kanban` | Checked | Compiles | Pointer moves between lanes and a real screen reader |
| Tags · `TagPicker` | Checked | Compiles | IME composition with highlighted suggestions |
| Wizard · `Wizard` | Checked | Compiles | Screen reader output for the error alert |
| Transfer · `TransferList` | Checked | Compiles | Pointer moves between panes |

The shared design system, keyboard actions and shortcut recording run in the [static grid](web-grid/README.md). The [live grid](../templates/dispatch/README.md) adds server-owned ordering, access control and transactional editing. Its rectangular selection belongs to the grid implementation. The spreadsheet widget has a separate implementation.

Use `scripts/check-components.ps1 -NoRender` for desktop logic and interaction checks, `scripts/check-web.ps1 -Setup` for the static browser, then `scripts/dispatch-local.ps1 Test -Fallbacks` against the local sample service. See the [browser results](../benchmarks/dispatch/README.md) for the tested host and renderer paths. Further browser engines and physical devices remain unverified.
