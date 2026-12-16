//! Transfer list: filters against selection, reordering, capacity, keyboard-only input.

use super::*;

#[test]
fn transfer_list_searches_enforces_locks_capacity_reorders_and_undoes() {
    let mut ui = runtime(15);
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 2);
    // Locked primary region cannot be removed.
    tap(&mut ui, "regions-assigned-us-east");
    tap(&mut ui, "regions-remove");
    assert!(ui.find("regions-message").is_some());
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 2);
    // Filter available list and assign a match.
    fill(&mut ui, "regions-avail-search", "Oregon");
    assert_eq!(ui.state.transfer.transfer.available().len(), 1);
    tap(&mut ui, "regions-avail-us-west");
    tap(&mut ui, "regions-assign");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 3);
    // Reorder assigned item up, then undo and redo.
    tap(&mut ui, "regions-up-us-west");
    assert_eq!(
        ui.state.transfer.transfer.assigned_ids(),
        ["us-east", "us-west", "eu-west"]
    );
    tap(&mut ui, "regions-undo");
    assert_eq!(
        ui.state.transfer.transfer.assigned_ids(),
        ["us-east", "eu-west", "us-west"]
    );
    tap(&mut ui, "regions-redo");
    assert_eq!(
        ui.state.transfer.transfer.assigned_ids(),
        ["us-east", "us-west", "eu-west"]
    );
    // Clear removes all unlocked items and preserves the locked primary.
    tap(&mut ui, "regions-remove-all");
    assert_eq!(ui.state.transfer.transfer.assigned_ids(), ["us-east"]);
}

fn assigned(ui: &Ui) -> Vec<String> {
    ui.state
        .transfer
        .transfer
        .assigned()
        .into_iter()
        .map(|i| i.id.clone())
        .collect()
}

#[test]
fn transfer_reorder_under_a_filter_moves_past_visible_neighbors_only() {
    let items = vec![
        TransferItem::new("a", "Alpha perf"),
        TransferItem::new("h", "Hidden ui"),
        TransferItem::new("b", "Beta perf"),
    ];
    let transfer = TransferList::new(
        "regions",
        Transfer::new(items, vec!["a".into(), "h".into(), "b".into()], None).unwrap(),
    );
    let mut ui = sized(
        State {
            page: 15,
            transfer,
            ..State::default()
        },
        1040.,
        1.,
    );
    fill(&mut ui, "regions-assigned-search", "perf");
    assert!(ui.find("regions-up-h").is_none());
    assert_eq!(assigned(&ui), ["a", "b"]);
    // The first visible item has nowhere up to go. Nothing moves and nothing is recorded.
    tap(&mut ui, "regions-up-a");
    assert_eq!(assigned(&ui), ["a", "b"]);
    assert!(!ui.state.transfer.transfer.can_undo());
    tap(&mut ui, "regions-up-b");
    assert_eq!(assigned(&ui), ["b", "a"]);
    // b lands above a. The two records that did not move keep their order.
    assert_eq!(ui.state.transfer.transfer.assigned_ids(), ["b", "a", "h"]);
    tap(&mut ui, "regions-undo");
    assert_eq!(ui.state.transfer.transfer.assigned_ids(), ["a", "h", "b"]);
    tap(&mut ui, "regions-redo");
    assert_eq!(ui.state.transfer.transfer.assigned_ids(), ["b", "a", "h"]);
}

#[test]
fn transfer_waits_for_a_selection_the_filter_hides_and_counts_only_what_is_shown() {
    let mut ui = runtime(15);
    tap(&mut ui, "regions-avail-us-west");
    tap(&mut ui, "regions-avail-eu-central");
    fill(&mut ui, "regions-avail-search", "Oregon");
    // Add reports and moves the one selected item on screen.
    assert_eq!(ui.state.transfer.transfer.selected_available_count(), 1);
    tap(&mut ui, "regions-assign");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 3);
    assert!(says(&ui, "regions-message").contains("Assigned 1 item"));
    // The other selected item waited, still selected.
    blank(&mut ui, "regions-avail-search");
    assert!(
        ui.state
            .transfer
            .transfer
            .is_available_selected("eu-central")
    );
    // The same holds on the assigned side: a hidden selection makes Remove unavailable.
    tap(&mut ui, "regions-assigned-eu-west");
    fill(&mut ui, "regions-assigned-search", "Primary");
    assert!(disabled(&ui, "regions-remove"));
    tap(&mut ui, "regions-remove");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 3);
    // Clear only reaches shown items, so the locked primary stays.
    tap(&mut ui, "regions-remove-all");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 3);
    assert!(ui.find("regions-message").is_some());
    blank(&mut ui, "regions-assigned-search");
    assert!(ui.state.transfer.transfer.is_assigned_selected("eu-west"));
    assert!(!disabled(&ui, "regions-remove"));
    tap(&mut ui, "regions-remove");
    assert_eq!(
        ui.state.transfer.transfer.assigned_ids(),
        ["us-east", "us-west"]
    );
}

#[test]
fn transfer_refuses_a_bulk_add_past_the_limit_and_recovers() {
    let mut ui = runtime(15);
    for id in ["us-west", "eu-central", "ap-south", "ap-northeast"] {
        tap(&mut ui, &format!("regions-avail-{id}"));
    }
    // Two assigned of five: four more do not fit, and none of them move.
    tap(&mut ui, "regions-assign");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 2);
    assert!(says(&ui, "regions-message").contains("Limit is 5"));
    assert!(
        !ui.state.transfer.transfer.can_undo(),
        "a refused move is not history"
    );
    // Three fit exactly.
    tap(&mut ui, "regions-avail-ap-northeast");
    tap(&mut ui, "regions-assign");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 5);
    // Full: adding everything is refused as a whole, not cut short.
    tap(&mut ui, "regions-assign-all");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 5);
    assert!(says(&ui, "regions-message").contains("0 slots left"));
    assert_eq!(ui.state.transfer.transfer.all_available_count(), 2);
    // Removing one frees a slot for the next item.
    tap(&mut ui, "regions-assigned-ap-south");
    tap(&mut ui, "regions-remove");
    tap(&mut ui, "regions-avail-ap-northeast");
    tap(&mut ui, "regions-assign");
    assert_eq!(ui.state.transfer.transfer.all_assigned_count(), 5);
    assert_eq!(role(&ui, "regions-message").as_deref(), Some("status"));
}

#[test]
fn keyboard_transfer_list_assigns_and_reorders_without_losing_focus() {
    let mut ui = runtime(15);
    press(&mut ui, "mod+f");
    assert!(within(&mut ui, "regions-avail-search"));
    focus_role(&mut ui, "button", "Select US West");
    // Enter toggles the row, as Space does.
    key(&mut ui, Key::Enter);
    assert!(ui.state.transfer.transfer.is_available_selected("us-west"));
    // The row leaves the Available pane, so focus follows the item to where it landed.
    press(&mut ui, "mod+right");
    assert_eq!(
        ui.state.transfer.transfer.assigned_ids(),
        ["us-east", "eu-west", "us-west"]
    );
    assert!(
        within(&mut ui, "regions-assigned-us-west"),
        "focus on {}",
        focused(&mut ui)
    );
    key(&mut ui, Key::Tab);
    assert!(
        within(&mut ui, "regions-up-us-west"),
        "focus on {}",
        focused(&mut ui)
    );
    space(&mut ui);
    assert_eq!(assigned(&ui), ["us-east", "us-west", "eu-west"]);
    assert!(
        within(&mut ui, "regions-up-us-west"),
        "focus on {}",
        focused(&mut ui)
    );
    // Reaching the top disables the Up button. Focus returns to the item's row.
    space(&mut ui);
    assert_eq!(assigned(&ui), ["us-west", "us-east", "eu-west"]);
    assert!(
        within(&mut ui, "regions-assigned-us-west"),
        "focus on {}",
        focused(&mut ui)
    );
    press(&mut ui, "mod+z");
    assert_eq!(assigned(&ui), ["us-east", "us-west", "eu-west"]);
}
