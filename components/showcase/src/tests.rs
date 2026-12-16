use super::{State, records, view};
use rune::{Env, Key, KeyEvent, Runtime};
use rune_extras::{Plan, Value};

#[path = "trade_tests.rs"]
mod trade_tests;

type Ui = Runtime<State>;
fn runtime(page: usize) -> Ui {
    sized(
        State {
            page,
            ..State::default()
        },
        1040.,
        1.,
    )
}
fn sized(state: State, width: f32, scale: f32) -> Ui {
    let mut ui = Runtime::new(state, view::view, (width, 690.), Env::new(true, scale));
    settle(&mut ui);
    ui
}
fn settle(ui: &mut Ui) {
    ui.frame(0.);
    ui.settle_all();
    ui.frame(1. / 60.);
}
fn tap(ui: &mut Ui, id: &str) {
    let (x, y) = ui.find(id).unwrap_or_else(|| panic!("Missing {id}"));
    ui.pointer_down(x, y);
    ui.pointer_up(x, y);
    settle(ui);
}
fn key(ui: &mut Ui, k: Key) {
    let mut event = KeyEvent::from(k);
    if matches!(event.key, Key::Command(_)) {
        event.mods.cmd = true;
    }
    ui.key(event);
    settle(ui);
}
fn extend(ui: &mut Ui, k: Key) {
    let mut event = KeyEvent::from(k);
    event.mods.shift = true;
    ui.key(event);
    settle(ui);
}
fn fill(ui: &mut Ui, id: &str, text: &str) {
    tap(ui, id);
    key(ui, Key::Command('a'));
    ui.paste(text);
    settle(ui);
}
fn drag(ui: &mut Ui, x: f32, y: f32, dx: f32, dy: f32) {
    ui.pointer_down(x, y);
    ui.frame(0.);
    for step in 1..=8 {
        ui.pointer_move(x + dx * step as f32 / 8., y + dy * step as f32 / 8.);
        ui.frame(0.);
    }
    ui.pointer_up(x + dx, y + dy);
    settle(ui);
}
#[test]
fn hundred_thousand_rows_stay_virtual_and_end_reaches_last() {
    let mut ui = sized(
        State {
            services: records::services(100_000),
            ..Default::default()
        },
        1040.,
        1.,
    );
    let count = ui.elements().len();
    assert!(count < 1000, "{count} mounted elements");
    assert!(ui.find("svc-99999").is_none());
    tap(&mut ui, "svc-0000");
    key(&mut ui, Key::End);
    assert!(ui.find("svc-99999").is_some());
    assert!(ui.state.services.selection().any(|id| id == "svc-99999"));
    fill(&mut ui, "services-search", "svc-0001");
    assert_eq!(ui.state.services.data().len(), 1);
    assert!(ui.find("svc-0001").is_some());
    eprintln!("100k rows, {count} mounted elements before End");
}
#[test]
fn filtering_selection_copy_empty_and_recovery_are_independent() {
    let mut ui = runtime(0);
    tap(&mut ui, "svc-0001");
    extend(&mut ui, Key::Down);
    tap(&mut ui, "header/ms");
    assert_eq!(ui.state.services.selected_tsv().lines().count(), 3);
    fill(&mut ui, "services-search", "svc-0002");
    let copied = ui.state.services.selected_tsv();
    assert!(copied.contains("svc-0002") && !copied.contains("svc-0001"));
    fill(&mut ui, "services-search", "no such service");
    assert!(ui.state.services.data().is_empty());
    tap(&mut ui, "nav-dock");
    assert!(ui.find("dock-pane-Preview").is_some());
    tap(&mut ui, "nav-services");
    tap(&mut ui, "services-clear");
    assert_eq!(ui.state.services.selection().count(), 2);
    tap(&mut ui, "services-deselect");
    assert_eq!(ui.state.services.selection().count(), 0);
}
#[test]
fn column_resize_drag_reorder_pin_and_layout_round_trip() {
    let mut ui = runtime(0);
    let (x, y) = ui.find("header/id/resize").unwrap();
    drag(&mut ui, x, y, 35., 0.);
    assert!(
        ui.state
            .services
            .layout()
            .widths
            .iter()
            .any(|(id, w)| id == "id" && *w > 118.)
    );
    let (x, y) = ui.find("header/name").unwrap();
    let target = ui.find("header/status").unwrap().0;
    drag(&mut ui, x, y, target - x, 0.);
    assert!(!ui.state.services.layout().order.is_empty());
    tap(&mut ui, "services-pin");
    tap(&mut ui, "services-columns");
    tap(&mut ui, "services-toggle-region");
    let layout = ui.state.services.layout();
    assert!(layout.pin_first && layout.hidden == ["region"]);
    let mut other = State::default();
    other.decode(&ui.state.encode().unwrap()).unwrap();
    assert_eq!(other.services.layout(), layout);
    let mut stale = layout.clone();
    stale.hidden.push("unknown".into());
    assert!(other.services.restore(&stale).is_err());
    assert_eq!(other.services.layout(), layout);
}
#[test]
fn ledger_sorts_signed_amounts_from_keyboard() {
    let mut ui = runtime(1);
    tap(&mut ui, "ledger-columns");
    ui.update(|_, tx| tx.focus("ledger-sort-amount", true));
    settle(&mut ui);
    for desc in [false, true] {
        key(&mut ui, Key::Text(" ".into()));
        let d = ui.state.ledger.data();
        assert_eq!(ui.state.ledger.layout().sort, Some(("amount".into(), desc)));
        let cmp = &d.column("amount").unwrap().compare;
        assert!((1..d.len()).all(|i| !if desc {
            cmp(d.row(i - 1), d.row(i)).is_lt()
        } else {
            cmp(d.row(i - 1), d.row(i)).is_gt()
        }));
    }
}
#[test]
fn stock_invalid_draft_then_commit_and_escape() {
    let mut ui = runtime(2);
    tap(&mut ui, "stock-edit-ST-001-qty");
    fill(&mut ui, "stock-editor", "-4");
    key(&mut ui, Key::Enter);
    assert!(!ui.state.stock.message.is_empty());
    assert_eq!(ui.state.stock.data().row(0).quantity, 3);
    fill(&mut ui, "stock-editor", "49");
    tap(&mut ui, "stock-save");
    assert_eq!(ui.state.stock.data().row(0).quantity, 49);
    tap(&mut ui, "stock-edit-ST-001-bin");
    key(&mut ui, Key::Escape);
    assert!(ui.find("stock-editor").is_none());
}
#[test]
fn query_keyboard_focus_tracks_insert_and_removal() {
    for width in [480., 1040.] {
        let mut ui = sized(
            State {
                page: 3,
                ..State::default()
            },
            width,
            1.,
        );
        let press = |ui: &mut Ui, scope, name| {
            ui.focus_by_role_in(scope, "button", name);
            settle(ui);
            key(ui, Key::Text(" ".into()));
        };
        press(&mut ui, "clause-2", "+ Rule");
        key(&mut ui, Key::Text("Offline".into()));
        let group = |ui: &Ui| {
            let rune_extras::Query::Group { mut children, .. } = ui.state.filter.query().clone()
            else {
                panic!()
            };
            let rune_extras::Query::Group { children, .. } = children.remove(1) else {
                panic!()
            };
            children
        };
        assert!(
            matches!(&group(&ui)[2], rune_extras::Query::Rule { value, .. } if value == "Offline")
        );
        press(&mut ui, "clause-5", "Remove");
        ui.update(|_, tx| assert!(tx.focus_within("filter-4-value")));
        press(&mut ui, "clause-3", "Remove");
        key(&mut ui, Key::Command('a'));
        key(&mut ui, Key::Text("London".into()));
        assert!(
            matches!(&group(&ui)[0], rune_extras::Query::Rule { value, .. } if value == "London")
        );
        press(&mut ui, "clause-4", "Remove");
        ui.update(|_, tx| assert!(tx.focus_within("filter-2-add")));
        key(&mut ui, Key::Text(" ".into()));
        ui.update(|_, tx| assert!(tx.focus_within("filter-6-value")));
    }
}
#[test]
fn nested_rule_survives_sibling_removal() {
    let mut ui = runtime(3);
    let matches = |ui: &Ui| {
        ui.state
            .services
            .data()
            .records()
            .iter()
            .filter(|r| ui.state.matches(r))
            .count()
    };
    let first = matches(&ui);
    tap(&mut ui, "filter-2-mode");
    assert_eq!(matches(&ui), 0);
    tap(&mut ui, "filter-3-remove");
    assert!((1..first).contains(&matches(&ui)));
    fill(&mut ui, "filter-4-value", "London");
    assert!(matches(&ui) > 0);
    tap(&mut ui, "filter-0-group");
    assert!(ui.find("filter-5-mode").is_some());
}
#[test]
fn property_find_reset_and_apply() {
    let mut ui = runtime(4);
    fill(&mut ui, "props-search", "Refresh seconds");
    assert!(ui.find("props-name").is_none());
    fill(&mut ui, "props-period", "4");
    tap(&mut ui, "props-submit");
    assert_eq!(ui.state.props.submissions, 0);
    tap(&mut ui, "props-reset-period");
    tap(&mut ui, "props-active");
    tap(&mut ui, "props-submit");
    assert_eq!(ui.state.props.values()["period"], Value::Number(30));
    assert_eq!(ui.state.props.values()["active"], Value::Flag(false));
}
#[test]
fn form_commits_only_valid_drafts_and_can_revert() {
    let mut ui = runtime(8);
    tap(&mut ui, "request-submit");
    assert!(ui.find("request-error-title").is_some());
    fill(&mut ui, "request-title", "Foil tests");
    tap(&mut ui, "request-submit");
    assert_eq!(
        ui.state.order.values()["title"],
        Value::Text("Foil tests".into())
    );
    fill(&mut ui, "request-units", "600");
    tap(&mut ui, "request-revert");
    tap(&mut ui, "request-submit");
    assert_eq!(ui.state.order.submissions, 2);
    assert_eq!(ui.state.order.values()["units"], Value::Number(5));
}
#[test]
fn tree_collapse_and_keyboard_expand() {
    let mut ui = runtime(5);
    tap(&mut ui, "people-expand");
    assert_eq!(ui.state.team.visible_count(), 3);
    tap(&mut ui, "design");
    key(&mut ui, Key::Right);
    assert_eq!(ui.state.team.visible_count(), 5);
    key(&mut ui, Key::Left);
    assert_eq!(ui.state.team.visible_count(), 3);
}
#[test]
fn dock_divider_and_dragged_panel_change_geometry() {
    let mut ui = runtime(6);
    let original = ui.state.encode().unwrap();
    let (x, y) = ui.find("dock-split-root-handle").unwrap();
    drag(&mut ui, x, y, 42., 0.);
    let resized = ui.state.encode().unwrap();
    assert_ne!(original, resized);
    let (x, y) = ui.find("dock-drag-Notes").unwrap();
    let [left, top, width, _] = ui.presented("dock-pane-Outline").unwrap().0;
    drag(&mut ui, x, y, left + width / 2. - x, top + 26. - y);
    assert_ne!(ui.state.encode().unwrap(), resized);
    assert_eq!(ui.state.panels.layout.pane_count(), 3);
}
#[test]
fn dock_maximize_restore_and_reject_foreign_layout() {
    let mut ui = runtime(6);
    let original = ui.state.encode().unwrap();
    tap(&mut ui, "dock-maximize-Notes");
    assert!(ui.find("dock-pane-Outline").is_none());
    assert!(
        ui.state
            .decode(&original.replace("Outline", "Foreign"))
            .is_err()
    );
    ui.update(|s, _| s.decode(&original).unwrap());
    settle(&mut ui);
    assert!(ui.find("dock-pane-Outline").is_some());
}
#[test]
fn palette_shortcut_keys_fuzzy_dispatch_and_escape() {
    let mut ui = runtime(0);
    tap(&mut ui, "services-search");
    key(&mut ui, Key::Command('k'));
    assert_eq!(ui.state.page, 7);
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Enter);
    assert_eq!(ui.state.page, 1);
    tap(&mut ui, "nav-palette");
    key(&mut ui, Key::Escape);
    assert_eq!(ui.state.page, 1);
    tap(&mut ui, "nav-palette");
    ui.paste("invtry");
    settle(&mut ui);
    key(&mut ui, Key::Enter);
    assert_eq!(ui.state.page, 2);
}
#[test]
fn sheet_select_paste_undo_and_edit() {
    let mut ui = runtime(9);
    tap(&mut ui, "budget-1-1");
    extend(&mut ui, Key::Right);
    assert_eq!(ui.state.sheet.sheet.copy(), "237\t374");
    tap(&mut ui, "budget-1-1");
    tap(&mut ui, "budget-edit");
    ui.paste("9\t8\n7\t6");
    settle(&mut ui);
    assert_eq!(ui.state.sheet.sheet.rows()[2][2], "6");
    tap(&mut ui, "budget-undo");
    assert_eq!(ui.state.sheet.sheet.active(), [1, 1]);
    assert_eq!(ui.state.sheet.sheet.rows()[1][1], "237");
    fill(&mut ui, "budget-edit", "112");
    tap(&mut ui, "budget-apply");
    assert_eq!(ui.state.sheet.sheet.rows()[1][1], "112");
}
#[test]
fn timeline_enforces_predecessors_drag_and_undo() {
    let mut ui = runtime(10);
    let mut tasks = ui.state.plan.tasks().to_vec();
    tasks[1].start = 3;
    assert!(Plan::new("bad", tasks).is_err());
    let [x, y, _, _] = ui.presented("schedule:lanes").unwrap().0;
    let scale = ui.state.plan.zoom() as f32;
    drag(&mut ui, x + 7. * scale, y + 90., -scale, 0.);
    assert_eq!(ui.state.plan.tasks()[1].start, 4);
    drag(&mut ui, x + 7. * scale, y + 90., scale, 0.);
    assert_eq!(ui.state.plan.tasks()[1].start, 5);
    tap(&mut ui, "schedule-undo");
    assert_eq!(ui.state.plan.tasks()[1].start, 4);
    tap(&mut ui, "schedule-in");
    assert!(ui.state.plan.zoom() > f64::from(scale));
}
#[test]
fn moved_node_undo_and_redo_keep_links() {
    let mut ui = runtime(11);
    let pos = |ui: &Ui| ui.state.graph.graph().nodes()[0].position;
    let before = pos(&ui);
    let (x, y) = ui.find("workflow:node:src").unwrap();
    drag(&mut ui, x, y, 14., 70.);
    let after = pos(&ui);
    assert_ne!(before, after);
    tap(&mut ui, "workflow-undo");
    assert_eq!(pos(&ui), before);
    tap(&mut ui, "workflow-redo");
    assert_eq!(pos(&ui), after);
    assert_eq!(ui.state.graph.graph().edges().len(), 2);
}
#[test]
fn graph_has_a_canvas_and_committed_edits_support_history() {
    let mut ui = runtime(11);
    let bounds = ui.presented("workflow").unwrap().0;
    assert!(bounds[2] > 600. && bounds[3] > 350.);
    tap(&mut ui, "workflow-add");
    assert_eq!(ui.state.graph.graph().nodes().len(), 4);
    tap(&mut ui, "workflow-undo");
    assert_eq!(ui.state.graph.graph().nodes().len(), 3);
    tap(&mut ui, "workflow-redo");
    assert_eq!(ui.state.graph.graph().edges().len(), 2);
    assert_eq!(ui.state.graph.graph().nodes().len(), 4);
}
#[test]
fn refresh_keeps_identity_order_and_filters() {
    let mut ui = runtime(0);
    tap(&mut ui, "svc-0000");
    tap(&mut ui, "header/ms");
    fill(&mut ui, "services-search", "svc-0000");
    let layout = ui.state.services.layout();
    let first = ui.state.services.data().row(0).latency;
    tap(&mut ui, "refresh");
    let g = &mut ui.state.services;
    assert_eq!(g.data().len(), 1);
    assert_ne!(g.data().row(0).latency, first);
    assert!(g.selection().any(|id| id == "svc-0000"));
    assert_eq!(g.layout(), layout);
    assert!(g.refresh(vec![]).is_err());
    assert_eq!(g.data().total(), 1000);
}

#[test]
fn status_text_has_contrast_on_both_base_surfaces() {
    // Rune stores linear sRGB channels. These host tokens are opaque.
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    for dark in [true, false] {
        let kit = view::theme(dark);
        for bg in [kit.c.bg_base, kit.c.bg_deep] {
            for fg in [
                kit.c.success.fg,
                kit.c.warning.fg,
                kit.c.danger.fg,
                kit.c.text_weak,
            ] {
                let (a, b) = (luminance(fg), luminance(bg));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{fg:?} against {bg:?} gives {ratio}");
            }
        }
    }
}

#[test]
fn compact_and_scaled_grid_controls_fit() {
    for (width, scale) in [(410., 1.), (620., 1.5), (839., 2.), (840., 1.), (1040., 2.)] {
        let ui = sized(State::default(), width, scale);
        for id in [
            "theme",
            "refresh",
            "services-search",
            "services-columns",
            "services-copy",
            "services",
        ] {
            let [x, y, w, h] = ui.presented(id).unwrap().0;
            assert!(
                x >= -0.5 && y >= 0. && w > 0. && h > 0. && x + w <= width + 0.5 && y + h <= 691.,
                "{width} {id} {x} {y} {w} {h}"
            );
        }
    }
}

#[path = "shortcut_tests.rs"]
mod shortcuts;
#[path = "workflows/mod.rs"]
mod workflows;
