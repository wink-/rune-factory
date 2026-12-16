# Components and design

For advanced grids, nested predicates, property editing, trees, docking, command search, forms, spreadsheets, Gantt schedules and graph history, check [Rune Extras](component-development.md) before designing a wrapper. The portable Field Notes examples below remain independent of the Extras checkout.

## Choose a starting point

Try `rf samples empty TextInput`, `rf samples on_sort` or `rf samples dialog`. Search matches word prefixes across titles, tags, scenes and Rust source. `rf sample <id> --json` returns the bundled code, source path and revision. `rf gallery` builds a searchable offline guide from the **current project's** sources and scenes at `build/gallery.html`. Use the app's copy if it has diverged. Compare its pin with the bundled SHA before borrowing a signature.

| Sample ID | Pattern to adapt |
| --- | --- |
| `minimal` | Complete small app, keyboard test and two scenes |
| `navigation` | Shared state, Kit, responsive segmented tabs, root and overlays |
| `library` | Editable TextInput, saved rows keyed by ID, empty filter and recovery |
| `datatable` | Reusable Rune grid for typed records, stable IDs, filtering and column comparisons |
| `activity` | Mount `datatable` with search, status filters, numeric sorting, resizing and multi-selection. Uses trail names from `library` |
| `trends` | LineChart with comparison switch and hover. Enable Rune Kit Core's `chart` feature where used |
| `preferences` | Searchable Combobox, Switch and Dialog with cancel and reset |
| `tests` | Runtime taps, keyboard input, narrow and wide navigation, modal dismissal |

Only `minimal` stands alone. For the others read `navigation` and the relevant modules in `examples/gallery/`. A dev dependency feature only applies to examples and tests. If bringing charts into a production view, enable the feature on its regular dependency too.

Look up the matching source at the app's pinned revision. The [upstream gallery](https://github.com/anomalyco/rune/tree/dev/examples/kit-gallery) covers controls and variants. Use `rune-kit-core` when only the basic controls or selected features are needed. The `rune-kit` facade enables the larger studio bundle. Check the project's actual import name.

| Need | Working sample |
| --- | --- |
| Smallest keyed view and interaction test | Upstream `examples/hello/src/main.rs` |
| Switch, keyboard activation and two named scenes | Factory Studio `examples/minimal.rs` |
| Settings, appearance and system font choices | Upstream `examples/settings` |
| Text editing, focus and modal dismissal | Upstream `examples/react-port` and its tests |
| Status indicator, decorative mark and latency history | Factory Studio `src/components.rs` |
| Semantic light and dark colors | Factory Studio `src/theme.rs` |
| Switch, action button, scrolling rows and empty state | Factory Studio `src/views.rs` |
| Bounds and user-driven state transitions | Factory Studio `tests/ui_bounds.rs` |

In a Factory checkout, Studio lives in `templates/desktop-app/crates/pulse-studio`. In a generated app, use `crates/<name>-studio`. If only the installed skill and CLI are present, `rf new` can materialize the samples in a fresh scratch directory when needed.

## Compose the view

- Establish a clear reading order and primary action. Choose a compact type scale and spacing rhythm. Use semantic color roles across themes. Give status a readable label as well as color.
- Start with `Kit::neutral(dark)` or the app's existing kit. Prefer controls with built-in roles, focus and keyboard handling. For custom interactive elements supply a role, label, focus behavior and appropriate checked or selected state. Hide purely decorative marks from accessibility.
- Decide which information can disappear first as space narrows. A row can give the name `.grow(1.0).shrink()`, truncate long text, keep its action reachable and drop optional history at a breakpoint. A flexible scrolling body needs a shrinkable container and a bounded height. Check both sides of the breakpoint.
- Keep motion attached to meaningful changes. Give moving elements stable keys and check the final bounds after settling. Preserve reduced-motion behavior.
- Rune follows AppKit: Space presses the focused control and Return goes to the window's default button. A custom `role("button")` row with `on_press` needs `.press_on_return()` too, or Enter does nothing. Test Enter and Space on each custom control.
- `El::flex_wrap` wraps a container's children. `El::wrap` wraps text only and does nothing on a `row` or `col`. Check the narrow width in a Runtime test, because the wrong setter here fails silently.
- Rune scrolls a focused control into view vertically only. Keep focusable controls out of a horizontal scroller. Stack or wrap them at the narrow breakpoint, Tab through the page at that width and assert each stop is fully on screen.
- Give a status line `role("alert")` for an error or `role("status")` for other feedback, and a label. Draw it on Kit's paired surfaces: `k.c.danger.bg` under `k.c.danger.fg`, likewise `success` and `warning`. The same ink over a low-alpha tint of itself fell to 3.6:1 in the dark theme. Compute the contrast of each text and surface pair for both themes.

## Add a reusable example

Put the smallest useful composition in a focused module. Accept a theme, input data and callbacks where practical. Mount it in a real view or a dedicated example. Include a deterministic scene for each materially different state, an interaction or bounds test, and a source location in this index. In Rune Factory update `gallery.json`, the template allowlist and component catalog. Prefer a compiled example over a second copy of its code in Markdown.
