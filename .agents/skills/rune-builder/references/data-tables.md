# Data tables

Use native Kit Table for a simple virtual grid. The portable `rf sample datatable` and `rf sample activity` show filtered indices and real controls. For an advanced application with Rune Extras available, use `Grid<R>` and `Data<R>` from [component development](component-development.md). Check the examples for the exact pinned APIs.

1. Choose a stable, unique, nonempty string ID. Avoid indices and mutable names. Provide typed column comparisons. Compare numeric quantities and integer currency in base units before display formatting.
2. Build `Data::new(rows, id_fn, columns)` once. `Column::<Row>::new` takes ID, title, display and comparison functions. Use `editable` for validated writes. Bind `Grid::view` through the host state and pass the current kit. Keep the element key on TableState so keyboard reveal resolves the right viewport.
3. In a native table the sort header changes TableState. Reorder the app's data on that event. Rune Extras handles this for you. Virtualized rendering limits mounted rows. Filtering cost is separate. See [performance](performance.md).
4. Define what happens to hidden selections and copied data. Extras keeps IDs across filters and exports selected visible rows in visible column order. Treat TSV as plain text and apply destination-specific escaping for untrusted spreadsheet imports. The grid edits a copy, validates and reindexes before publishing. Application storage remains the caller's responsibility.
5. Prefer Kit's built-in resize, reorder, horizontal scroll and frozen columns. Supply keyboard access to sorting when headers expose click without focus. Persist stable column IDs and validate restored layouts against the current schema.
6. In Factory 0.3.3 or later, use `Grid::with_column_persistence(ColumnPersistence { widths: false, ..Default::default() })` to remember order and visibility while leaving widths flexible between sessions. All three default to true. Restore `ColumnPreferences` with `restore_columns` on startup. Check `columns_changed` after pointer release, then save `column_preferences()` under a key scoped to the grid and user. Remove empty preferences after Reset columns. Use `layout()` and `restore` for explicit full views.

## Choose the search contract first

- Use `Grid::with_density` with a shared `Design` for configurable columns, multi-selection, export and search across all indexed fields. In Factory 0.3.1 and later, each whitespace-separated term must match somewhere in the same row. Terms are case-insensitive and can appear in any order. A hidden column can still contribute a match. Factory 0.3.2 adds inline highlighting and the All terms / Phrase menu. Use `GridSearchOptions` to set the initial preferences, and restore saved layouts to keep user choices. Use `with_text_style` to keep highlighting in styled text columns. Custom elements own their highlighting.
- When search applies to a specific field or a reset must update several controls, combine `Data<R>` with Kit `Table` and a host toolbar. Put all active criteria in one `Data::set_filter` closure. Capture normalized filter inputs by value. Keep the grid's generic search empty. Test a term present only in a different field and the transition from zero matches back to all records.
- Dynamic query columns favor native `Table` with a stable source row ID, a vector of visible indices and typed cell comparisons. Clear stale selection on a new result set. Preserve it for a sort within one result set. See [application patterns](application-patterns.md).

## Composing filters and updates

Use `grid.data().records()` for the full insertion-order set, `row(i)` for a valid visible index, and `get(id)` for a stable lookup. A search can reduce the visible set to zero. Use `records().iter().take(n)` to drive unrelated previews. Capture a cloned applied query in `set_filter(move |r| ...)`. The predicate intersects with search, survives edits and insertions and clears independently via `clear_filter()`. Provide a visible way to reset it. Use `insert` for new records and `refresh` for a snapshot with the same IDs in the same order. Resolve an active draft before refreshing.

At the tested pin, focus the column sort button and send Space. Enter submits a text input. Check a rejected edit with a genuinely invalid value and verify that correcting it updates both sorting and search. For a complete consumer see `components/evaluation/press/orders.rs`.

## Keyboard sorting with Kit Table

At `a431624`, keep the column sortable. Use `header_el` to provide a focusable button when the native header lacks focus. Route both the header click and keyboard activation to the same host method. Here `s.table` is a Kit `TableState` and `State::sort(&mut self, id: &str, dir: SortDir, tx: &mut Tx)` orders the data and scrolls to the first result.

```rust
table
    .column(TableColumn::new("hours", "Hours").sortable())
    .header_el("hours", Button::new("Hours")
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut State, tx: &mut Tx| {
            let dir = s.table.next_sort("hours");
            s.table.set_sort("hours", dir);
            s.sort("hours", dir, tx);
        })
        .build(k)
        .label("Sort by hours")
        .key("sort-hours"))
    .on_sort(State::sort)
```

Verify one click changes the direction exactly once. Then focus the button, send Space and assert the opposite numeric order. Check focus again after headers rebuild.

## Continuous scrolling over remote data

At Rune a431624, Kit Table can index every row key even when it only mounts the visible cells. A million synthetic IDs plus a small network window still produced a million-key scan. Give Table the resident row count and real IDs. Keep the full count and logical position in application state. Translate the top row with `page.offset + floor(scroll_y / row_height)`. When swapping windows, restore the logical anchor relative to the new offset. A query reset should explicitly return to row zero.

The Factory example in `components/rune-grid` uses three 64-row blocks with overlapping windows and different thresholds for forward and reverse scroll. Choose block size for the actual viewport and network. Verify the first visible ID after crossing a boundary in both directions, a jump to the final row, a short final result and a reset. Wait for the final row's accessible control as well as the state update. See [browser checks](browser.md) for the host and service.

## Tests that found real defects

Drive pointer selection, Shift+Down, End, sorting with duplicate and numeric values, narrowing results, empty recovery and invalid edits. Check header and cell alignment after resizing. Verify search remains usable after clearing it with Space. At this pin an inline clear action can lack focus. Use a labeled trailing IconButton. At a431624, after `TextInput::new(...).build(k).key("search")`, call `tx.focus("search", true)` after reset or when opening the editor. Guessing a child path like `search/input` lost typing after clearing filters. Prove the fix by sending text without another click and asserting changed rows. For a selected button Space activates it. Bind Enter explicitly when the interaction requires it. Check both sides of compact breakpoints, light and dark contrast, and long segmented labels with `labels_fit`. Inspect the accessibility tree and the PNG. Neither captures all of the other's failures.
