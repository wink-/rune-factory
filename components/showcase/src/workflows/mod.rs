//! Shared drivers for the Kanban, TagPicker, Wizard and TransferList pages. Each test
//! meets a component the way a user does: a filter against a selection, a revisit to state
//! that already validated, keyboard-only input, and the limits and the way back from them.
use super::shortcuts::{press, type_text};
use super::*;
use rune_extras::{
    Board, Card, Kanban, Lane, StepSpec, Transfer, TransferItem, TransferList, Wizard,
};

mod cross;
mod kanban;
mod tags;
mod transfer;
mod wizard;

/// Focus a control the way assistive technology does, by role and accessible name.
fn focus_role(ui: &mut Ui, role: &str, name: &str) {
    ui.try_focus_by_role(role, name)
        .unwrap_or_else(|err| panic!("cannot focus {role} {name:?}: {err:?}"));
    settle(ui);
}
fn within(ui: &mut Ui, key: &str) -> bool {
    let mut inside = false;
    ui.update(|_, tx| inside = tx.focus_within(key));
    inside
}
fn focused(ui: &mut Ui) -> String {
    let mut path = String::new();
    ui.update(|_, tx| path = tx.focused_path().unwrap_or_default().to_owned());
    path
}
fn space(ui: &mut Ui) {
    key(ui, Key::Text(" ".into()));
}
/// Empty a text field.
fn blank(ui: &mut Ui, id: &str) {
    tap(ui, id);
    press(ui, "mod+a");
    key(ui, Key::Backspace);
}
fn element(ui: &Ui, key: &str) -> Option<rune::ElementInfo> {
    ui.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
}
fn role(ui: &Ui, key: &str) -> Option<String> {
    element(ui, key).map(|e| e.role.to_owned())
}
fn disabled(ui: &Ui, key: &str) -> bool {
    element(ui, key).is_none_or(|e| e.disabled)
}
/// What a keyed element announces, or shows when it has no name of its own.
fn says(ui: &Ui, key: &str) -> String {
    element(ui, key)
        .and_then(|e| e.accessible_name.or(e.text))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn lane(ui: &Ui, id: &str) -> String {
    ui.state.kanban.board.card(id).unwrap().lane.clone()
}
fn shown_in(ui: &Ui, lane: &str) -> Vec<String> {
    ui.state
        .kanban
        .board
        .visible_in_lane(lane)
        .into_iter()
        .map(|c| c.id.clone())
        .collect()
}
