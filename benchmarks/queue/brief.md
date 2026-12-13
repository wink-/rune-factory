Build a repair queue for a bicycle workshop as a standalone Rune Studio example. Use only local data. Start with these four jobs in order.

| Job | Bike | Hours | Urgent |
| --- | --- | --- | --- |
| J1 | Atlas | 12 | Yes |
| J2 | Cedar | 2 | No |
| J3 | Atlas cargo | 7 | No |
| J4 | Dune | 9 | Yes |

Show all four fields. Clicking the hours header sorts numerically, ascending first. Select a job by clicking its row. Keep its identity across sorting and filtering. A text search matches bike names without regard to case. Intersect it with an urgent-only toggle and provide an empty-state recovery button that clears both filters. Allow editing the first job's hours and those of every other job. Reject values outside 1–48 with a visible message. Correcting a draft should immediately reorder a sorted result. Add a job with a unique ID and 5 hours on each press of Add. Include a light/dark switch. Make the layout useful at 480 and 960 logical points wide and 600 high. Use tested components where appropriate. Include offline interaction tests. Render and inspect light and dark scenes.

Implement the example in the provided Studio example directory. Use the standard State with Default and view(&State, &mut rune::Cx<State>) -> rune::El in main.rs. Provide two read-only functions in scope for black-box tests, visible(&State) -> Vec<(String,u32)> returning job ID and hours in displayed order, and selected(&State) -> Vec<String> returning selected IDs. Mark these functions cfg(test) if unused otherwise.

Use stable Rune keys for testing. The search is jobs-search, urgent toggle is urgent, Add is add, theme switch is theme, hours header is header/hours, each row is keyed by job ID and its edit action is jobs-edit-J1-hours etc. The active input is jobs-editor and submit is jobs-save. An empty result has a control keyed reset. Use scene IDs light and dark. These identifiers are the interface contract. You may use any implementation.
