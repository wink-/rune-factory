use super::*;
use rune::{Env, Key, KeyEvent, Runtime};

type App = Runtime<State>;
fn app(page: usize, width: f32) -> App {
    let mut rt = Runtime::new(
        State {
            page,
            ..Default::default()
        },
        view,
        (width, 696.),
        Env::new(false, 1.),
    );
    settle(&mut rt);
    rt
}
fn settle(rt: &mut App) {
    rt.frame(0.);
    rt.settle_all();
    rt.frame(1. / 60.);
}
fn tap(rt: &mut App, id: &str) {
    let (x, y) = rt.find(id).unwrap_or_else(|| panic!("missing {id}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn key(rt: &mut App, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}
fn type_text(rt: &mut App, txt: &str) {
    for ch in txt.chars() {
        key(rt, Key::Text(ch.to_string()));
    }
}
fn replace(rt: &mut App, id: &str, value: &str) {
    tap(rt, id);
    let mut ev = KeyEvent::from(Key::Command('a'));
    ev.mods.cmd = true;
    rt.key(ev);
    settle(rt);
    type_text(rt, value);
}

#[test]
fn orders_filter_sort_validate_edit_and_recover() {
    let mut rt = app(0, 1120.);
    tap(&mut rt, "header/copies");
    assert_eq!(rt.state.queue.orders.data().id(1), "P-223");
    tap(&mut rt, "P-223");
    let mut ev = KeyEvent::from(Key::Down);
    ev.mods.shift = true;
    rt.key(ev);
    settle(&mut rt);
    assert_eq!(rt.state.queue.orders.selection().count(), 2);
    tap(&mut rt, "orders-search");
    type_text(&mut rt, "BAKERY");
    assert_eq!(rt.state.queue.orders.data().len(), 2);
    assert!(rt.find("P-223").is_none());
    assert_eq!(rt.state.queue.orders.selection().count(), 2);
    type_text(&mut rt, "z");
    assert!(rt.find_by_role("button", "Clear search").is_ok());
    tap(&mut rt, "orders-clear");
    assert_eq!(rt.state.queue.orders.data().len(), 8);
    tap(&mut rt, "orders-edit-P-222-copies");
    replace(&mut rt, "orders-editor", "0");
    tap(&mut rt, "orders-save");
    assert!(rt.find("orders-message").is_some());
    assert_eq!(
        rt.state.queue.orders.data().get("P-222").unwrap().copies,
        250
    );
    replace(&mut rt, "orders-editor", "510");
    key(&mut rt, Key::Enter);
    assert!(rt.find("orders-editor").is_none());
    assert_eq!(
        rt.state.queue.orders.data().get("P-222").unwrap().copies,
        510
    );
    tap(&mut rt, "nav-filters");
    assert!(rt.find("match-P-222").is_some());
}

#[test]
fn nested_queries_change_visible_matches_and_open_the_correct_order() {
    let mut rt = app(1, 1120.);
    assert_eq!(rt.state.queue.matches().count(), 3);
    tap(&mut rt, "rules-2-mode");
    assert_eq!(rt.state.queue.matches().count(), 0);
    assert!(rt.find("match-P-219").is_none());
    tap(&mut rt, "rules-2-mode");
    tap(&mut rt, "rules-3-remove");
    assert_eq!(rt.state.queue.matches().count(), 1);
    replace(&mut rt, "rules-4-value", "Kraft");
    assert!(rt.find("match-P-220").is_some());
    tap(&mut rt, "match-P-220");
    assert_eq!(rt.state.queue.orders.data().len(), 1);
    assert!(rt.find("P-220").is_some());
}

#[test]
fn advanced_filters_intersect_with_search_and_support_empty_recovery() {
    let mut rt = app(1, 1120.);
    tap(&mut rt, "apply-rules");
    assert_eq!(rt.state.queue.orders.data().len(), 3);
    tap(&mut rt, "orders-search");
    type_text(&mut rt, "Bay");
    assert_eq!(rt.state.queue.orders.data().len(), 1);
    assert!(rt.find("P-219").is_some());
    assert!(rt.find("P-222").is_none());
    tap(&mut rt, "nav-filters");
    tap(&mut rt, "rules-2-mode");
    tap(&mut rt, "apply-rules");
    assert!(rt.state.queue.orders.data().is_empty());
    tap(&mut rt, "reveal-all");
    assert_eq!(rt.state.queue.orders.data().len(), 8);
}

#[test]
fn saved_ticket_adds_a_job_only_after_validation() {
    let mut rt = app(2, 1120.);
    tap(&mut rt, "ticket-submit");
    assert!(rt.find("ticket-error-client").is_some());
    assert!(rt.find("enqueue").is_none());
    tap(&mut rt, "ticket-client");
    type_text(&mut rt, "Sprout");
    tap(&mut rt, "ticket-job");
    type_text(&mut rt, "Menus");
    replace(&mut rt, "ticket-copies", "0");
    tap(&mut rt, "ticket-submit");
    assert_eq!(rt.state.queue.new_job.submissions, 0);
    assert!(rt.find("ticket-error-copies").is_some());
    replace(&mut rt, "ticket-copies", "240");
    tap(&mut rt, "ticket-submit");
    tap(&mut rt, "enqueue");
    assert!(rt.find("P-226").is_some());
    let job = rt.state.queue.orders.data().get("P-226").unwrap();
    assert_eq!(
        (&*job.client, &*job.product, job.copies),
        ("Sprout", "Menus", 240)
    );
}

#[test]
fn property_search_apply_and_reset_affect_the_right_press_setting() {
    let mut rt = app(3, 1120.);
    tap(&mut rt, "press-search");
    type_text(&mut rt, "bleed");
    assert!(rt.find("press-dpi").is_none());
    replace(&mut rt, "press-bleed", "6");
    tap(&mut rt, "press-submit");
    assert_eq!(rt.state.press.values()["bleed"], Value::Number(6));
    tap(&mut rt, "press-reset-bleed");
    tap(&mut rt, "press-submit");
    assert_eq!(rt.state.press.values()["bleed"], Value::Number(3));
}

#[test]
fn floor_tree_collapses_and_reveals_grandchildren() {
    let mut rt = app(4, 1120.);
    assert!(rt.find("studio-2").is_some());
    tap(&mut rt, "floor-expand");
    assert_eq!(rt.state.floor.visible_count(), 3);
    assert!(rt.find("studio-2").is_none());
    tap(&mut rt, "floor-expand");
    assert_eq!(rt.state.floor.visible_count(), 11);
    assert!(rt.find("studio-2").is_some());
}

#[test]
fn dock_maximizes_and_restores_without_resetting_stock() {
    let mut rt = app(5, 1120.);
    let before = rt.state.desk.json().unwrap();
    tap(&mut rt, "stock-1-1");
    tap(&mut rt, "dock-maximize-Paper");
    assert!(rt.find("floor-expand").is_none());
    assert_ne!(before, rt.state.desk.json().unwrap());
    let size = rt.presented("dock-pane-Paper").unwrap().0[2];
    tap(&mut rt, "dock-maximize-Paper");
    assert!(rt.presented("dock-pane-Paper").unwrap().0[2] < size);
    assert_eq!(before, rt.state.desk.json().unwrap());
    assert!(rt.find("floor-expand").is_some());
    assert_eq!(rt.state.stock.sheet.active(), [1, 1]);
}

#[test]
fn stock_range_selection_edit_and_undo() {
    let mut rt = app(6, 1120.);
    tap(&mut rt, "stock-1-1");
    let mut ev = KeyEvent::from(Key::Right);
    ev.mods.shift = true;
    rt.key(ev);
    settle(&mut rt);
    assert_eq!(rt.state.stock.sheet.copy(), "3600\t2200");
    replace(&mut rt, "stock-edit", "2100");
    tap(&mut rt, "stock-apply");
    assert_eq!(rt.state.stock.sheet.rows()[1][2], "2100");
    assert!(rt.find_by_role("button", "C2 2100").is_ok());
    tap(&mut rt, "stock-undo");
    assert_eq!(rt.state.stock.sheet.rows()[1][2], "2200");
}

fn move_pack(rt: &mut App, by: f32) {
    let [x, y, _, _] = rt.presented("run:lanes").unwrap().0;
    let step = rt.state.schedule.zoom() as f32;
    let (x, y) = (x + 15.5 * step, y + 4.5 * 60.);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.);
    for n in 1..=5 {
        rt.pointer_move(x + by * step * n as f32 / 5., y);
        rt.frame(0.);
    }
    rt.pointer_up(x + by * step, y);
    settle(rt);
}

#[test]
fn run_schedule_rejects_overlapping_predecessor_accepts_delay_then_undoes() {
    let mut rt = app(7, 1120.);
    let zoom = rt.state.schedule.zoom();
    tap(&mut rt, "run-in");
    assert_eq!(rt.state.schedule.zoom(), zoom * 1.25);
    move_pack(&mut rt, -2.);
    assert!(
        rt.accessibility_json()
            .to_string()
            .contains("Change rejected")
    );
    assert_eq!(rt.state.schedule.tasks()[4].start, 14);
    move_pack(&mut rt, 2.);
    assert_eq!(rt.state.schedule.tasks()[4].start, 16);
    tap(&mut rt, "run-undo");
    assert_eq!(rt.state.schedule.tasks()[4].start, 14);
}

#[test]
fn add_step_undo_and_redo_preserve_the_print_route() {
    let mut rt = app(8, 1120.);
    tap(&mut rt, "steps-add");
    assert_eq!(rt.state.workflow.graph().nodes().len(), 4);
    tap(&mut rt, "steps-undo");
    assert_eq!(rt.state.workflow.graph().nodes().len(), 3);
    tap(&mut rt, "steps-redo");
    assert_eq!(rt.state.workflow.graph().nodes().len(), 4);
    assert_eq!(rt.state.workflow.graph().edges().len(), 2);
}

#[test]
fn command_search_dispatches_and_dismisses_on_a_narrow_window() {
    let mut rt = app(0, 640.);
    tap(&mut rt, "nav-commands");
    type_text(&mut rt, "zzzz");
    assert!(rt.find("actions-empty").is_some());
    key(&mut rt, Key::Escape);
    assert!(rt.find("orders-search").is_some());
    tap(&mut rt, "nav-commands");
    type_text(&mut rt, "prstp");
    assert!(rt.find("actions-steps").is_some());
    key(&mut rt, Key::Enter);
    assert!(rt.find("steps-fit").is_some());
}

#[test]
fn search_and_grid_stay_below_the_heading_on_both_sides_of_breakpoints() {
    for width in [420., 707., 708., 849., 850., 909., 910., 1120.] {
        let rt = app(0, width);
        let [_, y, _, h] = rt.presented("title").unwrap().0;
        let [x, sy, w, sh] = rt.presented("orders-search").unwrap().0;
        let [gx, gy, gw, gh] = rt.presented("orders").unwrap().0;
        assert!(x >= 0. && x + w <= width && y + h <= sy && sy + sh <= gy);
        assert!(gx >= 0. && gx + gw <= width && gy + gh <= 696.1);
    }
}

#[test]
fn accessible_names_reach_every_work_area() {
    for (page, name) in [
        "Search print orders",
        "Copies above",
        "Save ticket",
        "Find property",
        "Production stations",
        "Maximize",
        "B2 3600",
        "Project schedule in days",
        "Workflow editor",
        "Find a command",
    ]
    .iter()
    .enumerate()
    {
        let rt = app(page, 1120.);
        let tree = rt.accessibility_json();
        assert!(
            tree.to_string().contains(&format!("\"name\":\"{name}\"")),
            "Missing {name} on page {page}"
        );
    }
}
