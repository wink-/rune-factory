use super::*;
pub(super) fn press(u: &mut Ui, spec: &str) {
    use rune::ChordKey;
    let sc = spec.parse::<rune::Shortcut>().unwrap();
    let key = match sc.to_chord().key() {
        ChordKey::Char(c) => Key::Command(c),
        ChordKey::Enter => Key::Enter,
        ChordKey::Up => Key::Up,
        ChordKey::Left => Key::Left,
        ChordKey::Right => Key::Right,
        ChordKey::Function(n) => Key::Function(n),
        k => panic!("unhandled test key {k:?}"),
    };
    u.key(KeyEvent {
        key,
        mods: sc.modifiers(),
    });
    settle(u);
}
fn record(u: &mut Ui, spec: &str) {
    let sc = spec.parse::<rune::Shortcut>().unwrap();
    for pressed in [true, false] {
        u.physical_input(rune::PhysicalInput::Key {
            key: sc.physical_key(),
            mods: sc.modifiers(),
            pressed,
            repeat: false,
            text: None,
            consumed_mods: Default::default(),
        });
        settle(u);
    }
}
pub(super) fn type_text(u: &mut Ui, s: &str) {
    key(u, Key::Text(s.into()));
}
#[test]
fn keyboard_grid_and_field_clipboards_are_independent() {
    let mut u = runtime(0);
    let board = rune::clipboard::memory();
    u.use_clipboard(&board);
    assert!(u.keymap().is_some());
    press(&mut u, "mod+a");
    assert_eq!(u.state.services.selection().count(), 1000);
    press(&mut u, "mod+c");
    assert_eq!(board.text().unwrap().lines().count(), 1001);
    press(&mut u, "mod+f");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("services-search"),
            "{:?} expected services-search",
            tx.focused_path()
        )
    });
    type_text(&mut u, "svc-0001");
    assert_eq!(u.state.services.data().len(), 1);
    press(&mut u, "mod+a");
    press(&mut u, "mod+c");
    assert_eq!(board.text().unwrap().as_str(), "svc-0001");
    board.set_text("svc-0002");
    press(&mut u, "mod+v");
    assert!(u.find("svc-0002").is_some());
    press(&mut u, "mod+z");
    assert!(u.find("svc-0001").is_some());
    press(&mut u, "mod+shift+f");
    assert_eq!(u.state.services.data().len(), 1000);
}
#[test]
fn keyboard_recorder_conflict_then_change_and_palette() {
    let mut u = runtime(0);
    let before = u.state.keys.label("grid.search");
    press(&mut u, "mod+shift+k");
    assert!(u.state.keys.settings_open());
    type_text(&mut u, "find rows");
    key(&mut u, Key::Tab);
    key(&mut u, Key::Tab);
    u.update(|_, tx| {
        assert!(
            tx.focus_within("record-grid.search"),
            "{:?} expected record-grid.search",
            tx.focused_path()
        )
    });
    type_text(&mut u, " ");
    record(&mut u, "mod+c");
    assert_eq!(u.state.keys.label("grid.search"), before);
    assert!(shown(&u, "keys-status").contains("Copy selected rows"));
    record(&mut u, "mod+j");
    assert_ne!(u.state.keys.label("grid.search"), before);
    key(&mut u, Key::Escape);
    assert!(!u.state.keys.settings_open());
    press(&mut u, "mod+f");
    u.update(|_, tx| assert!(!tx.focus_within("services-search")));
    press(&mut u, "mod+j");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("services-search"),
            "{:?} expected services-search",
            tx.focused_path()
        )
    });
    press(&mut u, "mod+shift+p");
    assert!(u.state.keys.commands_open());
    assert!(u.find("action-menu-palette").is_some());
    assert_eq!(
        shown(&u, "action-menu-hint-grid.search"),
        u.state.keys.label("grid.search").unwrap()
    );
    assert!(u.find("action-menu-grid.edit").is_none());
    type_text(&mut u, "show or hide columns");
    key(&mut u, Key::Enter);
    assert!(u.find("services-toggle-region").is_some());
    press(&mut u, "mod+shift+k");
    key(&mut u, Key::Tab);
    type_text(&mut u, " ");
    assert_eq!(u.state.keys.label("grid.search"), before);
}
#[test]
fn keyboard_edit_selected_visible_row() {
    let mut u = runtime(2);
    press(&mut u, "mod+a");
    key(&mut u, Key::Home);
    press(&mut u, "f2");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("stock-editor"),
            "{:?} expected stock-editor",
            tx.focused_path()
        )
    });
    key(&mut u, Key::Escape);
    assert!(u.find("stock-editor").is_none());
}
#[test]
fn keyboard_component_contexts() {
    let mut u = runtime(3);
    press(&mut u, "mod+g");
    assert!(u.find("filter-5-mode").is_some());
    u.update(|_, tx| assert!(tx.focus_within("filter-6-value")));
    press(&mut u, "mod+5");
    press(&mut u, "mod+f");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("props-search"),
            "{:?} expected props-search",
            tx.focused_path()
        )
    });
    press(&mut u, "mod+enter");
    assert_eq!(u.state.props.submissions, 1);
    press(&mut u, "mod+6");
    press(&mut u, "mod+left");
    assert_eq!(u.state.team.visible_count(), 3);
    press(&mut u, "mod+right");
    assert!(u.state.team.visible_count() > 3);
    press(&mut u, "mod+k");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("commands-search"),
            "{:?} expected commands-search",
            tx.focused_path()
        )
    });
    type_text(&mut u, "Request form");
    key(&mut u, Key::Enter);
    press(&mut u, "mod+enter");
    assert!(u.find("request-error-title").is_some());
    type_text(&mut u, "New tags");
    press(&mut u, "mod+enter");
    assert_eq!(u.state.order.submissions, 1);
}
#[test]
fn keyboard_sheet_and_timeline() {
    let mut u = runtime(9);
    let board = rune::clipboard::memory();
    u.use_clipboard(&board);
    let original = u.state.sheet.sheet.copy();
    board.set_text("123");
    press(&mut u, "mod+v");
    assert_eq!(u.state.sheet.sheet.copy(), "123");
    press(&mut u, "mod+z");
    assert_eq!(u.state.sheet.sheet.copy(), original);
    press(&mut u, "f2");
    u.update(|_, tx| {
        assert!(
            tx.focus_within("budget-edit"),
            "{:?} expected budget-edit",
            tx.focused_path()
        )
    });
    let mut u = runtime(10);
    let zoom = u.state.plan.zoom();
    press(&mut u, "mod+equal");
    assert!(u.state.plan.zoom() > zoom);
}
#[test]
fn keyboard_dock_and_graph() {
    let mut s = State {
        page: 6,
        ..State::default()
    };
    let initial = s.panels.json().unwrap();
    s.panels.layout.toggle_maximize("Preview".into());
    let mut u = sized(s, 1040., 1.);
    assert_ne!(u.state.panels.json().unwrap(), initial);
    press(&mut u, "mod+shift+r");
    assert_eq!(u.state.panels.json().unwrap(), initial);
    let mut s = State {
        page: 11,
        ..State::default()
    };
    s.graph.revise(|g| {
        g.node_mut(&"src".into()).unwrap().position[0] += 10.;
    });
    let mut u = sized(s, 1040., 1.);
    let here = u.state.graph.graph().nodes()[0].position;
    press(&mut u, "mod+z");
    assert_ne!(u.state.graph.graph().nodes()[0].position, here);
    press(&mut u, "mod+shift+z");
    assert_eq!(u.state.graph.graph().nodes()[0].position, here);
}
#[test]
fn keyboard_replaced_native_grid_chord() {
    let mut s = State::default();
    s.keys.rebind("grid.select_all", Some("mod+j")).unwrap();
    let mut u = sized(s, 1040., 1.);
    press(&mut u, "mod+j");
    assert_eq!(u.state.services.selection().count(), 1000);
    key(&mut u, Key::Home);
    assert_eq!(u.state.services.selection().count(), 1);
    press(&mut u, "mod+a");
    assert_eq!(u.state.services.selection().count(), 1);
}
pub(super) fn shown(u: &Ui, key: &str) -> String {
    u.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_else(|| panic!("missing text in {key}"))
}

#[test]
fn keyboard_clear_cancel_reset_and_return_to_field() {
    let mut u = runtime(4);
    press(&mut u, "mod+f");
    press(&mut u, "mod+shift+k");
    type_text(&mut u, "Find property");
    for _ in 0..2 {
        key(&mut u, Key::Tab);
    }
    type_text(&mut u, " ");
    record(&mut u, "escape");
    assert!(u.state.keys.settings_open());
    let original = u.state.keys.label("inspector.search");
    type_text(&mut u, " ");
    record(&mut u, "backspace");
    assert_eq!(u.state.keys.label("inspector.search"), None);
    key(&mut u, Key::Tab);
    u.update(|_, tx| {
        assert!(
            tx.focus_within("reset-inspector.search"),
            "{:?}",
            tx.focused_path()
        )
    });
    type_text(&mut u, " ");
    assert_eq!(u.state.keys.label("inspector.search"), original);
    key(&mut u, Key::Escape);
    u.update(|_, tx| assert!(tx.focus_within("props-search"), "{:?}", tx.focused_path()));
    press(&mut u, "mod+shift+p");
    key(&mut u, Key::Escape);
    type_text(&mut u, "Refresh seconds");
    assert!(u.find("props-name").is_none());
}
#[test]
fn keyboard_navigation_labels_and_text_aliases() {
    let mut s = State::default();
    s.keys.rebind("grid.copy", None).unwrap();
    s.keys.rebind("sheet.copy", None).unwrap();
    s.keys.rebind("palette", Some("mod+c")).unwrap();
    let mut u = sized(s, 1040., 1.);
    let board = rune::clipboard::memory();
    u.use_clipboard(&board);
    press(&mut u, "mod+f");
    type_text(&mut u, "Asia");
    press(&mut u, "mod+a");
    press(&mut u, "mod+c");
    assert_eq!(u.state.page, 0);
    assert_eq!(board.text().unwrap().as_str(), "Asia");
    press(&mut u, "mod+6");
    press(&mut u, "mod+k");
    assert_eq!(u.state.page, 5);
    press(&mut u, "mod+c");
    assert_eq!(u.state.page, 7);
    assert_eq!(
        shown(&u, "commands-hint-services"),
        u.state.keys.label("services").unwrap()
    );
    key(&mut u, Key::Escape);
    assert_eq!(u.state.page, 5);
}
#[test]
fn keyboard_palette_selects_rows_after_the_grid_remounts() {
    let mut u = runtime(0);
    press(&mut u, "mod+shift+p");
    type_text(&mut u, "Select all visible rows");
    key(&mut u, Key::Enter);
    assert_eq!(u.state.services.selection().count(), 1000);
}
