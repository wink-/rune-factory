use super::*;
fn example(total: usize) -> Start {
    let mut init:Start=serde_json::from_value(json!({
        "schema":{"id":"items","name":"Items","action":"Receive","caption":"Warehouse","metric":"amount",
          "fields":[{"key":"id","title":"Item","kind":"text","editable":false,"width":130,"options":[]},
           {"key":"amount","title":"Price","kind":"money","editable":true,"width":140,"options":[]}]},
        "page":{"rows":[],"summary":{"count":total,"total":0,"buckets":[]},"offset":0,"revision":1},
        "layout":{"pins":1},"identity":"Warehouse","can_edit":true,"query":{"dataset":"items"}
    })).unwrap();
    init.page.rows = (0..total.min(WINDOW))
        .map(|i| Record {
            id: i.to_string(),
            version: 1,
            values: vec![i.to_string(), (-515i64).to_string()],
        })
        .collect();
    init
}
#[test]
fn native_grid_keeps_a_bounded_window_and_commands() {
    for width in [390., 1440.] {
        let grid = VirtualGrid::new(example(1_000_000)).unwrap();
        let mut rt = Runtime::new(grid, view, (width, 820.), rune::Env::new(false, 1.));
        rt.frame(0.);
        rt.settle_all();
        assert!(rt.elements().len() < 2500);
        for key in [
            "action-find",
            "action-primary",
            "action-sort",
            "action-edit",
            "action-export",
            "action-logout",
        ] {
            let [x, y, w, h] = rt.presented(key).unwrap().0;
            assert!(
                x >= 0. && x + w <= width + 1. && y >= 0. && y + h <= 820.,
                "{key}"
            );
        }
        let state = VirtualGrid::snapshot(&rt);
        assert_eq!(state["count"], 1_000_000);
        assert_eq!(state["loaded"], WINDOW);
        assert_eq!(state["first"], "0");
    }
}
#[test]
fn reject_invalid_state_and_preserve_the_previous_layout() {
    let mut init = example(100);
    init.page.rows[1].id = "0".into();
    assert!(VirtualGrid::new(init).is_err());
    let mut g = VirtualGrid::new(example(1)).unwrap();
    let old = g.layout();
    assert!(
        g.restore(Layout {
            hidden: vec!["id".into(), "amount".into()],
            ..old.clone()
        })
        .is_err()
    );
    assert_eq!(g.layout().pins, 1);
    assert!(g.layout().hidden.is_empty());
    assert_eq!(view::display(&g.schema.fields[1], "-125321"), "−$1,253.21");
    let r = g.row(0).unwrap().clone();
    g.toggle(r.clone());
    assert!(g.selected.contains_key("0"));
    g.toggle(r);
    assert!(g.selected.is_empty());
}

#[test]
fn swapping_windows_keeps_the_visible_row_in_both_directions() {
    for n in [193, 2500, 1_000_000] {
        let mut start = 0;
        for i in (0..n).step_by(21).chain((0..n).step_by(21).rev()) {
            assert!(i >= start && i < start + WINDOW);
            let (top, next) = location(start, i - start, n);
            assert_eq!(top, i);
            assert_eq!(location(next, i - next, n), (top, next));
            start = next;
        }
        assert_eq!(start, 0);
    }
    assert_eq!(location(0, 0, 0), (0, 0));
}

#[cfg(feature = "dashboard")]
#[test]
fn native_dashboard_rebind_and_cancel_brush() {
    use rune::{Key, KeyEvent, Shortcut};
    use rune_dashboard::{
        Action,
        charts::{Datum, Gesture},
    };
    let mut g = VirtualGrid::new(example(1_000_000)).unwrap();
    g.keys.rebind("chart.toggle", Some("mod+j")).unwrap();
    let layout = g.layout();
    let mut g = VirtualGrid::new(example(1_000_000)).unwrap();
    g.restore(layout).unwrap();
    let mut rt = Runtime::new(g, view, (1300., 850.), rune::Env::new(false, 1.));
    rt.frame(0.);
    rt.settle_all();
    for (code, key, shown) in [("mod+shift+d", 'd', false), ("mod+j", 'j', true)] {
        let sc = code.parse::<Shortcut>().unwrap();
        rt.key(KeyEvent {
            key: Key::Command(key),
            mods: sc.modifiers(),
        });
        rt.frame(0.);
        rt.settle_all();
        assert_eq!(rt.state.board.layout.visible, shown);
    }
    let b = &mut rt.state.board;
    b.data.plots[0].points = (0..20)
        .map(|i| Datum::new(i.to_string(), i as f64))
        .collect();
    for gesture in [Gesture::Start(2), Gesture::Sweep(7), Gesture::Cancel] {
        assert!(b.handle(Action::Input(0, gesture)).is_none());
    }
    assert_eq!(b.views[0].range(20), 0..20);
    b.handle(Action::Command(0, "next"));
    assert_eq!(b.handle(Action::Command(0, "select")).unwrap()["start"], 8);
}

#[test]
fn repeated_intents_do_not_need_a_repaint() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEEN: AtomicU32 = AtomicU32::new(0);
    let mut g = VirtualGrid::new(example(1)).unwrap();
    g.on_intent(|value| {
        assert_eq!(value["id"], "refresh");
        assert_eq!(value["serial"], SEEN.fetch_add(1, Ordering::Relaxed) + 1);
    });
    g.issue("refresh", Value::Null, "button");
    g.issue("refresh", Value::Null, "button");
    assert_eq!(SEEN.load(Ordering::Relaxed), 2);
}

#[test]
fn availability_agrees_across_input_paths() {
    use rune::{Key, KeyEvent};

    let settle = |ui: &mut Runtime<VirtualGrid>| {
        ui.frame(0.);
        ui.settle_all();
        ui.frame(1. / 60.);
    };
    let tap = |ui: &mut Runtime<VirtualGrid>, target: &str| {
        let (x, y) = ui
            .find(target)
            .unwrap_or_else(|| panic!("Missing {target}"));
        ui.pointer_down(x, y);
        ui.pointer_up(x, y);
        settle(ui);
    };
    let mut issues = Vec::new();
    for (can_edit, busy) in [(true, false), (true, true), (false, false)] {
        for (command, route) in [
            ("refresh", "toolbar"),
            ("refresh", "palette"),
            ("edit", "toolbar"),
            ("edit", "palette"),
            ("edit", "F2"),
            ("edit", "Enter"),
        ] {
            let mut start = example(200);
            start.can_edit = can_edit;
            let mut grid = VirtualGrid::new(start).unwrap();
            grid.busy = busy;
            grid.observe(true);
            let mut ui = Runtime::new(grid, view, (1440., 820.), rune::Env::new(false, 1.));
            settle(&mut ui);
            if command == "edit" {
                tap(&mut ui, "pick-0");
                assert!(ui.state.selected.contains_key("0"));
            }
            let allowed = !busy && (command != "edit" || can_edit);
            let inspection = ui.state.inspect();
            let item = command_info(&inspection, &format!("grid.{command}"));
            assert_eq!(item["enabled"], allowed);
            assert_eq!(item["disabled_reason"].is_null(), allowed);
            let mut listed = None;
            match route {
                "toolbar" => tap(&mut ui, &format!("action-{command}")),
                "palette" => {
                    let shortcut = "mod+shift+p".parse::<rune::Shortcut>().unwrap();
                    ui.key(KeyEvent {
                        key: Key::Command('p'),
                        mods: shortcut.modifiers(),
                    });
                    settle(&mut ui);
                    assert!(ui.state.keys.commands_open());
                    let title = if command == "edit" {
                        "Edit selected rows"
                    } else {
                        "Refresh records"
                    };
                    ui.key(KeyEvent::from(Key::Text(title.into())));
                    settle(&mut ui);
                    listed = Some(ui.find(&format!("action-menu-grid.{command}")).is_some());
                    ui.key(KeyEvent::from(Key::Enter));
                }
                "F2" => ui.key(KeyEvent::from(Key::Function(2))),
                "Enter" => {
                    tap(&mut ui, "0");
                    ui.key(KeyEvent::from(Key::Enter));
                }
                _ => unreachable!(),
            };
            settle(&mut ui);
            let outcome = (ui.state.serial, ui.state.intent["id"].as_str());
            let inspection = ui.state.inspect();
            let requests: Vec<_> = inspection["history"]["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|event| event["kind"] == "request")
                .collect();
            assert_eq!(requests.len(), usize::from(allowed), "{command}/{route}");
            if let Some(event) = requests.first() {
                assert_eq!(
                    event["source"],
                    match route {
                        "toolbar" => "button",
                        "F2" => "binding",
                        "Enter" => "row",
                        _ => "palette",
                    }
                );
                assert_eq!(event["command"], command);
            }
            let expected = (u32::from(allowed), allowed.then_some(command));
            let result = format!(
                "can_edit={can_edit} busy={busy} {command}/{route} expected={expected:?} observed={outcome:?} listed={listed:?}"
            );
            if outcome != expected || listed.is_some_and(|present| present != allowed) {
                issues.push(result);
            }
        }
    }
    assert!(issues.is_empty(), "{}", issues.join("\n"));
}

fn command_info<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap()
}

#[test]
fn saving_and_exporting_have_independent_lifetimes() {
    let mut grid = VirtualGrid::new(example(3)).unwrap();
    grid.observe(true);
    grid.toggle(grid.row(0).unwrap().clone());
    let mut rt = Runtime::new(grid, view, (1200., 820.), rune::Env::new(false, 1.));
    rt.frame(0.);
    for (writing, exporting) in [(true, false), (true, true), (false, true), (false, false)] {
        rt.update(|s, tx| {
            s.apply(
                Update {
                    writing: Some(writing),
                    exporting: Some(exporting),
                    ..Default::default()
                },
                tx,
            )
            .unwrap()
        });
        let report = rt.state.inspect();
        let state = &report["state"];
        assert_eq!(state["writing"], writing);
        assert_eq!(state["exporting"], exporting);
        assert_eq!(
            report["history"]["events"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["after"],
            *state
        );
        for id in ["edit", "refresh", "find", "sort", "layout", "primary"] {
            assert_eq!(
                command_info(&report, &format!("grid.{id}"))["enabled"],
                !writing
            );
        }
        assert_eq!(command_info(&report, "grid.export")["enabled"], !exporting);
        for id in ["grid.apps", "grid.logout"] {
            assert_eq!(command_info(&report, id)["enabled"], true);
        }
        if writing {
            rt.state.open_row("1");
            assert!(rt.state.selected.contains_key("0"));
        }
        if exporting {
            rt.state.issue("export", Value::Null, "palette");
        }
        assert_eq!(rt.state.serial, 0);
    }
}

#[test]
fn inspection_is_bounded_read_only_and_does_not_expose_records() {
    let mut start = example(3);
    start.identity = "private-user".into();
    start.query.search = "private-query".into();
    start.page.rows[0].id = "private-key".into();
    start.page.rows[0].values[1] = "private-data".into();
    let mut grid = VirtualGrid::new(start).unwrap();
    grid.notice("private-message".into());
    assert!(grid.inspect()["history"].is_null());
    grid.observe(true);
    grid.keys.rebind("grid.edit", Some("mod+j")).unwrap();
    let report = grid.inspect();
    let edit = command_info(&report, "grid.edit");
    assert_eq!(edit["disabled_reason"], "Select a row");
    assert_eq!(edit["shortcut"], grid.keys.label("grid.edit").unwrap());
    assert_eq!(grid.inspect(), report);
    grid.toggle(grid.row(0).unwrap().clone());
    grid.toggle(grid.row(1).unwrap().clone());
    let mut rt = Runtime::new(grid, view, (1200., 820.), rune::Env::new(false, 1.));
    rt.frame(0.);
    rt.update(|s, tx| {
        s.apply(
            Update {
                busy: Some(true),
                ..Default::default()
            },
            tx,
        )
        .unwrap()
    });
    let g = &mut rt.state;
    let busy = g.inspect();
    assert_eq!(busy["history"]["events"][2]["after"]["busy"], true);
    g.on_intent(|_| panic!("blocked command reached the host"));
    g.open_row("2");
    g.issue("refresh", Value::Null, "binding");
    assert_eq!(g.inspect(), busy);
    assert_eq!(g.selected.len(), 2);
    assert!(g.selected.contains_key("private-key"));
    g.on_intent = None;
    assert!(!busy.to_string().contains("private-"));
    for _ in 0..35 {
        g.issue("header", json!({"key":"private-column"}), "header");
    }
    let report = g.inspect();
    assert!(!report.to_string().contains("private-"));
    assert_eq!(report["history"]["events"].as_array().unwrap().len(), 32);
    assert_eq!(report["history"]["events"][0]["sequence"], 7);
    g.observe(false);
    assert!(g.inspect()["history"].is_null());
    g.observe(true);
    assert_eq!(g.inspect()["history"]["sequence"], 0);
    g.keys.show_settings();
    assert!(
        g.inspect()["commands"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["enabled"] == false)
    );
}
