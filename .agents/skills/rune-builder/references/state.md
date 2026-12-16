# State and events

Rune rebuilds a description of the UI in `fn view(s: &State, cx: &mut Cx<State>) -> El`. Read state there. Register handlers for changes. For example, a switch built with Rune Kit can be keyed after construction.

```rust
Switch::new(s.issues_only)
    .label("Issues only")
    .on_toggle(|s: &mut State| s.issues_only = !s.issues_only)
    .build(&theme.kit)
    .key("filter")
```

- Keep a single source of truth. Derive counts and visible rows from the same domain data. Give each list row its durable item ID. Capture that ID in a move closure and look the item up again on activation. Filtered indices change.
- Use plain handlers for state mutations and the transaction form with `&mut Tx` when focus, announcements or other effects are needed. Split features into focused state and view modules as they grow. See [verification](verification.md) for `tx.instant()`, `rt.settle_all()` and `--settle` when testing animated color changes.
- Keep IO outside `view`. Send worker results through a channel, wake the UI with Rune's waker, and apply messages during polling on the UI thread. For rapidly changing meters or scroll values consult upstream `examples/live-values`. Preserve cancellation and ignore late results for an obsolete selection.
- Supply a deterministic offline model before any hardware setup or single-instance acquisition. Register named scene initializers in `AppSpec::scenes` for states such as an empty filter result or a disconnected source. Avoid wall clock, randomness and real user data in snapshots.
- Test the normal interaction sequence as well as each initialized scene. An initialized success state alone cannot prove the action that reaches it. Headless runtime setup can skip `on_ready`. Seed the offline model directly and test the worker boundary separately.
- Validate where the flow finishes, not only where the user stands. A completed step can be revisited and edited, so gate every forward jump on the steps before it and re-check each completed step on the way out, through each exit such as Skip as well as Next. Test revisit, break, jump ahead, finish.
- A record a filter hides keeps its selection but takes no action, and a positional move passes the nearest visible neighbor. Decide the rule once, keep it in the model, then test filter, select, reorder, undo and clear.
- When an action removes or disables the control that had focus, focus a stable neighbor with `tx.focus(key, true)` and assert `tx.focus_within`. Include the case where the button just pressed is the one that disappears.
- In a free-text combobox, Enter commits the typed value unless an arrow key highlighted a suggestion. Set `active_descendant` on the field. Substituting a fuzzy match for what the user typed added the wrong record.
