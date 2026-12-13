# Desktop applications

In Rune Factory the five binaries live in `components/apps/src/bin`, their shared helpers in `components/apps/src/lib.rs` and fast models in `crates/workbench-core/src`. See `components/DESIGN.md` and `components/apps/README.md` in a checkout. An installed skill can work without these paths. Confirm dependencies and APIs at the local pin before using them.

## Choose the frame

The Design example below uses Rune Extras and Kit at Factory's `8aff10c78dee` pin. For a plain Rune app check `rf api Cx --methods`. On `dbe04be337a7`, use `cx.system_dark()` and a stable root measurement such as `cx.layout_with("root", |rect| rect[2] < 920.0)`. Handle the first frame before this measurement exists. That revision lacks `Cx::window_size`.

Reuse a host theme first. When Rune Extras is available, keep `Appearance` in state. Derive `Design::new(s.look, Accent::Ocean, cx.window_size())` per view. Use its Kit for controls, `Type` and `Tone` for text, and `frame` with a `Bind` to the appearance. Run `rf extras design --json` on a recent Factory CLI to see the implementation. Use the app's accent for focus and identification. Pair every status color with text. Use `d.density` for table rows. The frame supplies theme and density switches. Avoid adding duplicates.

Give a scrolling region a bounded, shrinkable parent. Keep the main action and a route back at small widths. Collapse secondary panes, stack lanes or allow table scrolling before shrinking action labels. Reserve space for short fixed labels next to expanding fields. Test just below and at each breakpoint, the minimum height at desktop width, and both densities. Inspect real PNGs even when bounds pass. A canvas can fit while half its nodes are outside the viewport.

## Select a data and interaction model

| Case | Implementation pattern | Failure to exercise |
| --- | --- | --- |
| Query explorer | `explorer.rs` uses `rune::Latest` with a waker in setup and `take` from poll. Limit rows, cells and work per request. Distinguish a pending result, an empty one and a failure. | Request A then B. Confirm B wins. Check cancellation, malformed input and recovery. A cancelled result can still be computing. |
| Portfolio | `portfolio.rs` uses integer cents for calculations and sorting, converting to floats only for chart coordinates. Schedule the next frame with `tx.wake_at`. Refresh matching IDs in place. | Step, play, pause and verify no further ticks. Keep a selected record through a refresh and a sort. |
| File browser | `folders.rs` resolves tree IDs to paths. Use typed drag payloads, an explicit keyboard route, and the same copy action for both. Serialize writes. | Copy into an existing destination and verify both original files. Scope key previews to the list so path editing remains usable. Use temporary directories. |
| Task editor | `projects.rs` validates drafts against a trial board. Publish only after dependency and cycle checks. Validate loaded data and save explicitly using a temporary sibling file. | Fail validation, revert and correct. Check the previous model survives a failed load or rejected edit. |
| Workflow | `automate.rs` reads directed edges, validates a complete route and displays the result for a specific input and graph. Camera and selection changes do not affect execution. | Disconnect, run, undo, run again. Check stale output disappears when the input or operations change. |

Use [data tables](data-tables.md) for search, identity and keyboard focus. Use [component development](component-development.md) for binding and integration. In the Factory checkout, `pwsh -File scripts/check-apps.ps1` renders the five binaries to `build/apps.html`. `scripts/check-components.ps1` also runs the core and interaction tests. Use the target project's own verification elsewhere.

## Evaluate a skill change

Compare isolated fresh builders with a fixed brief, pinned environment, identical dependency access and independent acceptance checks. Record first build, elapsed times, correction attempts, visible quality, component reuse and failures separately. Attribute harness failures explicitly. Keep builder tests separate from the evaluation. A single task can expose a defect. Estimating a general improvement requires repeated trials across different tasks.
