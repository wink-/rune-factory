# Component development and reuse

Start with the interaction the user needs. Use `rf api <Type> --json` against the UI manifest, then inspect the matching checkout and optional features. Prefer native controls when they already cover the interaction. Rune Extras composes those controls with application behavior. Use only the parts the user needs.

## Locate and consume Rune Extras

In a Rune Factory checkout see `components/rune-extras/src` for UI, `components/rune-extras-core/src` for pure models and `components/showcase/src` for adapters. Try `rf extras` and `rf extras <id>` with a recent CLI. Older installed CLIs can have the same Rune revision and different embedded content. Check the local files and use the workspace-built CLI for current samples. A portable installed skill may have no checkout. Never guess the source path or silently change an application's Rune pin.

Add a path dependency on `components/rune-extras` to the consuming Studio manifest, using a relative path from that manifest. Keep the consumer's Rune dependencies and patches aligned with `components/Cargo.toml`. Regenerate and inspect its UI lock, then use locked checks. For logic-only work depend on `components/rune-extras-core`. The UI crate re-exports the core, Rune and Kit. Store models in app state. Bind with `Bind::new(|s: &State| &s.model, |s| &mut s.model)`. Give each instance a unique key. Use a bounded shrinkable parent for virtualized or scrolling views.

| Need | API or source | Behavior beyond the primitive |
| --- | --- | --- |
| Read or edit records | Grid, Data, Column | Typed comparisons, cached search and layout snapshots |
| Conditions | QueryBuilder, Query | Nested All/Any predicates, stable field editors |
| Form or property editor | FormBuilder, Form::inspector | Typed drafts, atomic validation, reset and revert |
| Hierarchical rows | TreeGrid, Branch | Flattening, expansion and stable selection |
| Dock workspace | Panels | Pane chrome, drag/drop, maximize, JSON round-trip |
| Find and run an action | CommandPalette | Fuzzy ranking and keyboard dispatch |
| Rectangular editing | Spreadsheet, Sheet | Range selection, TSV, undo |
| Project timeline | Plan, Task | Integer days and predecessor validation |
| Graph editor | Workflow | Undo/redo of committed graph mutations |
| Workflow board | Kanban, Board | Multi-lane WIP limits, priorities, tag filters and undo/redo |
| Multi-select tags | TagPicker, TokenSet | Removable chips, fuzzy suggestions, custom tags and limits |
| Guided steps | Wizard, Stepper | Progress rail, validation gates, optional skips and jump rules |
| Dual-list assignment | TransferList, Transfer | Dual search, multi-select, locked items, capacity and reorder |

For an application that needs a shared visual language, start with [application patterns](application-patterns.md). The optional `rune_extras::design` module can also supply kit colors and type without owning the entire window.

## Evidence and maturity

Use `rf extras <id> --json` for the native primitive, source, limits, showcase scenes and second consumer. The source is one module within the crate. Verify both the revision and the actual APIs before copying code. In a checkout, compare the generated guide in `build/components.html` with `components/evaluation/press`. Run `scripts/check-components.ps1` to regenerate it against a fresh scaffold. Use `-NoRender` for the runtime checks alone.

For a new component, first write down a user action and a failure case. Check the pinned native API. Build the smallest missing behavior in a reusable module, then supply its data and callbacks from the showcase. Verify a second application with different data, terminology and layout. Record which APIs were missing, which defaults were hard to see and which instructions the new consumer needed. Fix the library or its caller and rerun both examples before promoting the pattern. Keep a short test for each defect. Classify the result using the evidence below.

Before calling a component Reusable, test these combinations in the first consumer and the failure that matters most in the second. The first four workflow components passed all 66 of their single-feature tests and still had a defect in five of the six rows.

- A filter, then selection, reordering, editing and undo.
- A revisit to state that already validated, then the finish.
- Keyboard only: reach each control with Tab, activate with Enter and Space, and keep focus after a control moves or disappears.
- A rebound chord, a retired chord and a page command while a text field has focus.
- Empty, invalid, at the limit, and the way back after each.
- The narrow breakpoint in both themes, with computed contrast for each text and surface pair.

To prove a regression test has teeth, neutralize its fix once and watch that test alone fail.

- **Example** means an integrated demonstration with a runnable interaction and inspected render. Keep demo records out of the component.
- **Reusable** means a second consumer can supply its own data, identity, callbacks and theme without copying implementation. Exercise meaningful failure and recovery paths. Specify who owns change notifications and persistence.
- **Production-ready** needs the target application's requirements and evidence. Check keyboard-only use, accessibility actions, supported sizes and themes, data scale, error handling and state recovery relevant to the deployment. Record limitations. A working sample alone establishes example behavior.

## Integration lessons

For bindable commands, see [keyboard shortcuts](keyboard-shortcuts.md). Check which widget handles the key first, how users discover the action and whether the old key still fires after rebinding.

- Build each library independently with `cargo check --locked -p <library> --lib` as well as testing the entire workspace. Cargo can combine dependency features from the showcase and hide a missing feature in the library. At Rune `a431624` on Windows, the accessibility adapter enables the Windows variant types used by Rune's jump-list code.

- A graph can expose named nodes with a zero-height canvas. Give its parent a bounded height and assert the presented canvas rectangle. Check the connections in both themes. Test moving a node and undoing it once after several pointer moves.
- Timeline labels can disappear on short clips. Identify tasks in the lane headings and explain how ruler frames map to domain units. Test a rejected drag as well as a committed drag and undo.
- Keep a dock's panel models in the host so a layout change preserves edits. For forms, distinguish an invalid draft from the last submitted values. Check the inactive switch track on the actual light background.
- Validate a form's fields first and its domain relationships second with `Form::view_checked`. Returning false preserves the previous revert point. Keep the form binding valid through the callback.
- Use `TreeGrid::selection` for the selected ID. Keep a separate mapping to the domain object. Resolve it again when the user acts.
- Put compound graph edits inside one `Workflow::revise` and use `view_with_action` for a domain-specific insert control. Verify what a single Undo and Redo do to the executable result.
- Keep sheet selection history with each undo transaction. Try editing immediately after undo to verify which cell receives the change.

When extending the Factory, keep the fast core in the root workspace and the GUI in the excluded components workspace. Update the catalog and showcase and exercise controls in offline Runtime tests. `scripts/check-components.ps1` is the focused check for this work; the completion requirement is the Finish section of the skill. For fresh reuse choose a different domain, preserve external holdouts and judge behavior through observable outcomes. Keep repeatable lessons here and implementation in compiled sources. An installation update is a separate action. When requested, use the repository installer with backups and check that installed lookups match the checkout.
