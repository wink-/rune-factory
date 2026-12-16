# Keyboard benchmark v1

Run `pwsh -File scripts/check-keyboard.ps1` from the Factory root with the pinned dependencies cached. The [script](../../scripts/check-keyboard.ps1) writes local results to `build/keyboard.json` and a test log to `build/keyboard.log`. It fails on a nonzero Cargo exit, a missing case, a duplicate case or any failure. The case list is closed: a `keyboard_` test that runs but is not listed fails the run, so a new case cannot pass uncounted. The unified gate runs this check too, so an unlisted keyboard test fails it.

The [reference run](results.json) on Windows passed **18 of 18** checks on Rune `a431624`. Profiles and settings each passed 3 of 3. The grid passed 4 of 4, other components 3 of 3 and applications 5 of 5. That run is frozen as the baseline. The list has since grown to 22 cases with the workflow area, which the baseline does not cover.

Each case earns one point only if all its assertions pass. Report the six subtotals alongside the total.

| Area | Cases | Required evidence |
| --- | ---: | --- |
| [Profiles](../../components/rune-extras/src/shortcuts/tests.rs) | 3 | Allow reuse across exclusive pages. Reject conflicts and partial updates. Round-trip overrides and explicit clears. Preserve the previous binding on write failure. |
| [Settings and labels](../../components/showcase/src/shortcut_tests.rs) | 3 | Reach the recorder by keyboard, reject a conflict, capture another chord, retire the old one, show the actual new label, clear, cancel, reset and return to a field. |
| [Grid](../../components/showcase/src/shortcut_tests.rs) | 4 | Check both clipboards with an in-memory board, start editing, replace native Select All and select rows from the palette. |
| [Other components](../../components/showcase/src/shortcut_tests.rs) | 3 | Exercise page-specific actions in query, inspector, tree, views palette, form, spreadsheet, timeline, panels and graph. |
| [Workflow components](../../components/showcase/src/workflows) | 4 | Drive the Kanban board, tag picker, wizard and transfer list with keys only: reach controls by Tab, activate with Enter and Space, and keep focus after a move or a removal. |
| [Applications](../../components/apps/src/bin) | 5 | Run SQL, advance a simulation, copy in a sample folder, submit a validated task and replay a workflow. |

These are repeatable implementation checks. Runtime tests send logical keys and physical recording events. Some scenarios seed focus or model state. Native OS delivery, assistive technology, keyboard layouts and system-reserved combinations need separate platform checks.

For the next independent builder comparison, freeze the same shortcut brief, host revision, target, time limit and judge for both attempts before starting. Give both builders the user flows above without the assertions. Judge bindings, focus, feedback and recovery separately from elapsed time. Keep the [original queue trial](../queue/results.md) and its eight criteria frozen. The regression score alone cannot establish a change in builder performance.
