# Keyboard shortcuts

Open **Keys** in the showcase or any [Workbench app](apps/README.md). **Ctrl+Shift+K** opens keyboard settings and **Ctrl+Shift+P** opens the current command list. Use the platform primary modifier on macOS. The showcase also uses **Ctrl+K** for its page picker.

| Change a shortcut | Run a command |
| --- | --- |
| ![Portfolio keyboard settings](../docs/gallery/workbench-shortcuts.png) | ![Available portfolio commands](../docs/gallery/workbench-commands.png) |

Search by command, ID or current shortcut. Select a recorder with a click or Tab and Space, then press a function key or a modified key. A conflict names both commands and keeps the old assignment. Press another combination or cancel with Escape. Backspace while recording clears one binding. Use **Reset** to restore a default or **Reset all** to restore the profile. If another command occupies a default, reassign it first.

The palette lists currently available commands, including unassigned actions. Type part of a title, use Up and Down, then Enter. Escape returns to the app. Standard text editing stays with focused fields. Arrows, Enter, Escape and other local widget interactions retain their usual meanings.

## Inspect commands

Call `actions.inspect(s)` before `actions.wrap(...)` for the current page's registered commands. Each entry includes its stable ID, public title, current shortcut, typing policy, availability and optional disabled reason. The palette search and the two built-in panel toggles are outside this list. Opening shortcut settings disables page commands.

Use `actions.on` for an available command or `actions.register` to supply a reason and distinguish a binding from the palette. A disabled registration appears only in inspection. For example, a host can call `actions.register("report.run", blocked, |s, tx, source| s.run_report(tx, source))` with `blocked` set to `Some("Request in progress")` or `None`. Use the same rule for button state and recheck it when dispatching. A binding can also be triggered programmatically. Keep IDs, titles and reasons free of record or user data.

## Default grid commands

| Command ID | Shortcut | Result |
| --- | --- | --- |
| `grid.search` | Ctrl+F | Focus search |
| `grid.edit` | F2 | Edit the first editable column shown for the selected current row |
| `grid.copy` | Ctrl+C | Copy selected visible rows as TSV |
| `grid.select_all` | Ctrl+A | Select all visible rows, including virtual rows |
| `grid.toggle_columns` | Ctrl+Shift+C | Show or hide column options |
| `grid.clear_filters` | Ctrl+Shift+F | Clear the search and predicate and return focus to search |

The [catalog](rune-extras/src/shortcuts/catalog.rs) also defines commands for queries, inspectors, trees, panels, palettes, forms, spreadsheets, timelines, graphs, kanban boards, tag pickers, step wizards and transfer lists. Each app adds its own operations. Run `rf extras shortcuts --json` to inspect the pinned source. The main module is in `code` and the two submodules are in `sources`.

## Wire a grid into a window

Create the model once. Rebuild the active actions from that model in the view. This example uses a session-only profile. Use the [same pinned dependencies](README.md) as the rest of Rune Extras.

```rust
use rune::{Cx, El, col};
use rune_extras::{Bind, Column, Data, Grid, kit::{self, Kit}, shortcuts::{Actions, GRID, Shortcuts}};

#[derive(Clone)]
struct Item(String);
struct State {
    items: Grid<Item>,
    keys: Shortcuts,
}
fn init() -> Result<State, String> {
    let name = Column::<Item>::new("name", "Name", |r| r.0.clone(), |a, b| a.0.cmp(&b.0));
    let data = Data::new(vec![Item("Cable".into()), Item("Hub".into())], |r| &r.0, vec![name])?;
    Ok(State { items: Grid::new("items", data), keys: Shortcuts::new(&[GRID], &[])? })
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::neutral(true);
    let items = Bind::new(|s: &State| &s.items, |s| &mut s.items);
    let mut actions = Actions::new(Bind::new(|s: &State| &s.keys, |s| &mut s.keys));
    Grid::actions(s, &mut actions, items);
    let body = col().padding(16.).gap(12.)
        .child(actions.button(s, &k))
        .child(Grid::view(s, &k, items, "Items", cx.window_size().0 < 600.));
    actions.wrap(s, &k, kit::root(body, vec![]))
}
```

## Ownership and scope

- **Rune** handles the window keymap, action dispatch, focus and physical recording. This integration supports one chord per action within the active window. It does not register system-wide hotkeys. System-reserved combinations can be intercepted by the OS.
- **Rune Extras** supplies [action specifications and profile validation](rune-extras/src/shortcuts.rs) plus [the two panels](rune-extras/src/shortcuts/panel.rs). Pass simultaneously active sets first and mutually exclusive page sets second. Register handlers for only one exclusive page at a time. The [showcase](showcase/src/view.rs) switches the same grid actions between three grids. Use distinct IDs for coexisting operations.
- **The app** owns the window. Wrap its finished root once. This installs the active keymap. Merge existing application bindings at the same owner. Add a command with `Spec::new("report.run", "Run report", "mod+enter")` and `actions.on("report.run", |s, _| s.run())`. Call `tx.dispatch_action("report.run")` from a button or context menu, or share the model method. Derive help text with `s.keys.hint("report.run", "Run report")`. Give editable fields `.key_context("Typing")`. Opt in with `.in_field()` only for commands intentionally available during typing.
- **Storage** is optional. Call `attach(path)` at startup to load and persist overrides. An omitted ID inherits its default and JSON `null` explicitly clears one. Failed changes leave the live bindings intact. To manage storage yourself, use `export` and `import`. After a successful programmatic change in a running window call `tx.set_keymap(s.keys.keymap())`. The recorder publishes its own updates.

Interactive examples use a separate JSON file for each binary under `%LOCALAPPDATA%\rune-workbench\keys` on Windows, or `$XDG_CONFIG_HOME/rune-workbench/keys` with a home configuration fallback. A bad profile leaves the defaults available for that session and preserves the file. Headless scenes skip user preferences.

Run `pwsh -File scripts/check-keyboard.ps1` for the [keyboard benchmark](../benchmarks/keyboard/README.md). Its case list is closed: add every new `keyboard_` test to the script, or the run fails with the uncounted case. The [installed check](../scripts/check-installed.ps1) compiles the example above inside a generated Studio.
