# Keyboard commands in Rune

Start with the host's existing commands and keymap. Decide which operations are meaningful in the current window, pane or selection. Keep text editing and control navigation local. Make application commands discoverable without memorizing a chord.

With current Rune Extras, `Actions::register` accepts a disabled reason and a handler that can distinguish a binding from the palette. Call `Actions::inspect` before wrapping to read registered page commands. Use one availability rule for each command across buttons, bindings, the palette and activation of rows. Recheck it at dispatch. Test that busy and read-only states preserve selection and emit no forbidden requests.

## Choose the integration

- For a single fixed command inspect the pinned Rune `Keymap`, `KeyBinding`, `KeySequence`, `KeyContext` and `El::on_action_id` APIs. Use `mod` for the primary platform modifier. Check whether a Kit control already handles that key.
- For rebindable actions with Rune Extras, run `rf extras shortcuts --json`. The main module is in `code`. The default sets and recorder UI are in `sources`. Match the reported revision to the UI workspace. Inspect the host's existing keymap before calling `Actions::wrap`, which installs one map for the whole window. If the window already owns an independent map, integrate at its owner.
- Store a `Shortcuts` model once per window. Pass coexisting sets to the first parameter of `Shortcuts::new`. Use the second parameter only for mutually exclusive pages. An empty default leaves a command unassigned. Keep IDs stable across display-name changes. For multiple visible grids, route grid commands to one active instance or scope distinct actions explicitly.
- Construct `Actions::new` from a `Bind` to that model each view. Register only enabled handlers. Use `Grid::actions` with the same model binding as `Grid::view`. Apply the same rule to other components. Register an app operation once with `on`. A toolbar or menu can call `tx.dispatch_action(id)` or share the model method. The recorder and app command palette are built in. Add `actions.button(s, kit)` to the header and call `actions.wrap(s, kit, finished_root)` once.
- Derive hints with `label` and `hint`. Use `CommandPalette::labeled` for a separate list. Read the current binding on each render. Keep an accessible button and a command entry available after clearing a shortcut.
- Attach preferences at interactive startup. Use an app-specific path and atomic writes. A malformed file must survive a failed load. Test with temporary files and a memory clipboard. Keep snapshots deterministic by skipping profile I/O in tooling and test initialization. If changing a profile directly at runtime, publish its new map via `tx.set_keymap` after a successful change. The supplied recorder does this itself.

## Protect focus and verify behavior

Tag editable Kit fields with `.key_context("Typing")` and check `tx.text_focused()` at dispatch. Use `Spec::in_field()` only for deliberate commands like running a query or focusing search. Keep primary A, C, V, X, Z and redo with the editor, including after remaps. Avoid taking AltGr text. Kit text fields may all expose a leaf named `input`. Assert `tx.focus_within("sql")` or the actual edit result and use scoped focus restoration when needed.

Exercise these cases with offline `Runtime<S>` events.

1. Start without pointer focus. Invoke an enabled command. Switch page and check an unavailable command disappears. Invoke the same operation through another surface.
2. Focus a text field. Select, copy, paste and undo. Verify the field and the underlying grid or graph independently.
3. Tab to a recorder, press Space and send a physical press and release. A conflict should name the occupied command and preserve the previous chord. Record another key. Inspect the rendered palette hint. Verify the new key works and the old one is inert on the focused widget. Kit tables have their own Select All fallback on this pin.
4. Exercise Escape, Backspace, individual reset, reset all, failed writes and a fresh profile load. Check that a dismissed panel returns to the intended field. Verify keyboard reachability and clipping at minimum width.
5. With a text field focused, press a page chord that is not in-field and one that is. The first must leave the field and the page alone. The second must run.
6. In Rune Factory, `scripts/check-keyboard.ps1` runs the focused regression set. Its case list is closed: add each new `keyboard_` test to the script, or the run fails and names the uncounted case. Elsewhere use the host project's checks. Full verification is the Finish section of the skill. Separate regression counts from claims about builder quality. Report platform shortcuts and global hotkeys only when separately implemented and verified.
