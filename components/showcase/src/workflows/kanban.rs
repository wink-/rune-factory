//! Kanban board: filters against selection, reordering, keyboard-only input, focus continuity.

use super::*;

#[test]
fn kanban_wip_rejection_add_move_filter_and_undo_redo() {
    let mut ui = runtime(12);
    // In Progress starts at WIP 2/2, so moving rel-101 right is rejected.
    tap(&mut ui, "board-right-rel-101");
    assert!(ui.find("board-message").is_some());
    assert_eq!(lane(&ui, "rel-101"), "backlog");
    // Free a slot in In Progress, then move rel-101 in.
    tap(&mut ui, "board-right-rel-103");
    assert_eq!(lane(&ui, "rel-103"), "review");
    tap(&mut ui, "board-right-rel-101");
    assert_eq!(lane(&ui, "rel-101"), "progress");
    // Quick-add a new card into Backlog.
    fill(&mut ui, "board-draft", "Ship docs");
    tap(&mut ui, "board-add");
    assert_eq!(ui.state.kanban.board.total_cards(), 7);
    // Filter by tag and clear.
    tap(&mut ui, "board-tag-a11y");
    assert_eq!(ui.state.kanban.board.visible_cards(), 2);
    tap(&mut ui, "board-clear");
    assert_eq!(ui.state.kanban.board.visible_cards(), 7);
    // Undo and redo restore card count cleanly.
    tap(&mut ui, "board-undo");
    assert_eq!(ui.state.kanban.board.total_cards(), 6);
    tap(&mut ui, "board-redo");
    assert_eq!(ui.state.kanban.board.total_cards(), 7);
}

#[test]
fn kanban_reorder_under_a_filter_moves_past_visible_neighbors_only() {
    // A hidden card sits between two visible ones in the same lane.
    let board = Board::new(
        vec![Lane::new("todo", "Backlog")],
        vec![
            Card::new("a", "Alpha perf", "todo"),
            Card::new("h", "Hidden ui", "todo"),
            Card::new("b", "Beta perf", "todo"),
        ],
    )
    .unwrap();
    let mut ui = sized(
        State {
            page: 12,
            kanban: Kanban::new("board", board),
            ..State::default()
        },
        1040.,
        1.,
    );
    fill(&mut ui, "board-search", "perf");
    assert!(ui.find("board-card-h").is_none());
    assert_eq!(shown_in(&ui, "todo"), ["a", "b"]);
    let order = |ui: &Ui| {
        ui.state
            .kanban
            .board
            .cards()
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    // The first visible card has nowhere up to go. Nothing moves and nothing is recorded.
    tap(&mut ui, "board-up-a");
    assert_eq!(shown_in(&ui, "todo"), ["a", "b"]);
    assert!(!ui.state.kanban.board.can_undo());
    // Down passes the next visible card. The hidden one between them stays put.
    tap(&mut ui, "board-down-a");
    assert_eq!(shown_in(&ui, "todo"), ["b", "a"]);
    assert_eq!(order(&ui), ["h", "b", "a"]);
    tap(&mut ui, "board-undo");
    assert_eq!(order(&ui), ["a", "h", "b"]);
    tap(&mut ui, "board-redo");
    assert_eq!(order(&ui), ["h", "b", "a"]);
}

#[test]
fn kanban_keeps_a_selection_the_filter_hides_but_will_not_act_on_it() {
    let mut ui = runtime(12);
    tap(&mut ui, "board-card-rel-103");
    assert_eq!(ui.state.kanban.board.selected(), Some("rel-103"));
    fill(&mut ui, "board-search", "docs");
    assert_eq!(ui.state.kanban.board.visible_cards(), 1);
    // The selection is kept while its card is out of sight.
    assert_eq!(ui.state.kanban.board.selected(), Some("rel-103"));
    // Page shortcuts wait while a text field has focus, so leave the search field first.
    tap(&mut ui, "board-tag-docs");
    for chord in ["mod+right", "mod+left"] {
        press(&mut ui, chord);
        assert_eq!(
            lane(&ui, "rel-103"),
            "progress",
            "{chord} moved a hidden card"
        );
    }
    assert!(says(&ui, "board-message").contains("hidden by the filter"));
    assert_eq!(role(&ui, "board-message").as_deref(), Some("alert"));
    // Shown again, the same keystroke moves it.
    tap(&mut ui, "board-clear");
    tap(&mut ui, "board-card-rel-103");
    press(&mut ui, "mod+right");
    assert_eq!(lane(&ui, "rel-103"), "review");
    assert!(ui.find("board-message").is_none());

    // A quick-added card the filter hides is reported, or the add looks like a no-op.
    fill(&mut ui, "board-search", "perf");
    fill(&mut ui, "board-draft", "Ship docs");
    tap(&mut ui, "board-add");
    assert_eq!(ui.state.kanban.board.total_cards(), 7);
    assert_eq!(ui.state.kanban.board.visible_cards(), 2);
    assert!(says(&ui, "board-message").contains("filter hides it"));
    assert_eq!(role(&ui, "board-message").as_deref(), Some("status"));
    tap(&mut ui, "board-clear");
    assert_eq!(ui.state.kanban.board.visible_cards(), 7);
}

#[test]
fn keyboard_kanban_moves_reorders_and_removes_without_a_pointer() {
    let mut ui = runtime(12);
    // Every control is reachable with Tab alone, starting from the search shortcut.
    press(&mut ui, "mod+f");
    assert!(within(&mut ui, "board-search"));
    let mut stops = 0;
    while !within(&mut ui, "board-right-rel-105") {
        key(&mut ui, Key::Tab);
        stops += 1;
        assert!(stops < 80, "Tab never reached the last lane's card");
    }
    // Enter activates a custom button row, as Space does.
    key(&mut ui, Key::Enter);
    assert_eq!(lane(&ui, "rel-105"), "ready");
    // The card reached the last lane, so its right button is gone. Focus stays on the card.
    assert!(
        within(&mut ui, "board-card-rel-105"),
        "focus on {}",
        focused(&mut ui)
    );
    space(&mut ui);
    assert_eq!(ui.state.kanban.board.selected(), Some("rel-105"));
    press(&mut ui, "mod+left");
    assert_eq!(lane(&ui, "rel-105"), "review");

    focus_role(&mut ui, "button", "Move Contrast audit down");
    space(&mut ui);
    assert_eq!(shown_in(&ui, "backlog"), ["rel-102", "rel-101"]);
    // The card is now last in its lane, so its down button is gone. Focus stays on the card.
    assert!(
        within(&mut ui, "board-card-rel-101"),
        "focus on {}",
        focused(&mut ui)
    );
    press(&mut ui, "mod+z");
    assert_eq!(shown_in(&ui, "backlog"), ["rel-101", "rel-102"]);
    assert_eq!(
        lane(&ui, "rel-105"),
        "review",
        "undo touched only the reorder"
    );

    focus_role(&mut ui, "button", "Remove Contrast audit");
    space(&mut ui);
    assert_eq!(ui.state.kanban.board.total_cards(), 5);
    assert!(ui.find("board-card-rel-101").is_none());
    // Focus and selection pass to the card that took its place.
    assert!(
        within(&mut ui, "board-card-rel-102"),
        "focus on {}",
        focused(&mut ui)
    );
    assert_eq!(ui.state.kanban.board.selected(), Some("rel-102"));
    // Removing the only card a filter shows hands focus back to the search.
    fill(&mut ui, "board-search", "docs");
    focus_role(&mut ui, "button", "Remove Component guide copy");
    space(&mut ui);
    assert!(
        within(&mut ui, "board-search"),
        "focus on {}",
        focused(&mut ui)
    );
}
