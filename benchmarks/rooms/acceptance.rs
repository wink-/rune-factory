//! Frozen evaluator for Room Book. Only interact through the published interface.
use super::*;
use rune::{Env, Key, KeyEvent, Runtime};

type Ui = Runtime<State>;
fn settle(ui: &mut Ui) {
    ui.frame(0.);
    ui.settle_all();
    ui.frame(1. / 60.);
}
fn open(width: f32) -> Ui {
    let mut ui = Runtime::new(State::default(), view, (width, 600.), Env::new(false, 1.));
    settle(&mut ui);
    ui
}
fn click(ui: &mut Ui, id: &str) {
    let (x, y) = ui.find(id).unwrap_or_else(|| panic!("missing {id}"));
    ui.pointer_down(x, y);
    ui.pointer_up(x, y);
    settle(ui);
}
fn fill(ui: &mut Ui, id: &str, value: &str) {
    click(ui, id);
    let mut all = KeyEvent::from(Key::Command('a'));
    all.mods.cmd = true;
    ui.key(all);
    ui.paste(value);
    settle(ui);
}
fn reserve(ui: &mut Ui, title: &str, from: &str, to: &str) {
    fill(ui, "title", title);
    fill(ui, "start", from);
    fill(ui, "end", to);
    click(ui, "reserve");
}
fn titles(ui: &Ui) -> Vec<String> {
    bookings(&ui.state).into_iter().map(|row| row.0).collect()
}

#[test]
fn initial_rooms() {
    let mut ui = open(960.);
    assert_eq!(
        bookings(&ui.state),
        vec![("Pottery".into(), 10, 12), ("Choir".into(), 14, 15)]
    );
    assert_eq!(free_hours(&ui.state), 5);
    click(&mut ui, "elm");
    assert_eq!(bookings(&ui.state), vec![("Chess".into(), 11, 13)]);
    assert_eq!(free_hours(&ui.state), 6);
}

#[test]
fn touching_sorted() {
    let mut ui = open(960.);
    reserve(&mut ui, "  Weaving  ", "12", "14");
    assert!(!error(&ui.state));
    assert_eq!(titles(&ui), ["Pottery", "Weaving", "Choir"]);
    assert_eq!(free_hours(&ui.state), 3);
}

#[test]
fn overlap_and_draft() {
    let mut ui = open(960.);
    for (a, b) in [("9", "13"), ("11", "12"), ("14", "15"), ("13", "16")] {
        reserve(&mut ui, "Sewing", a, b);
        assert!(error(&ui.state));
        assert_eq!(free_hours(&ui.state), 5);
    }
    fill(&mut ui, "end", "14");
    click(&mut ui, "reserve");
    assert!(!error(&ui.state));
    assert_eq!(bookings(&ui.state)[1], ("Sewing".into(), 13, 14));
}

#[test]
fn invalid_intervals() {
    let mut ui = open(960.);
    click(&mut ui, "elm");
    for (name, a, b) in [
        ("    ", "9", "10"),
        ("Art", "8", "9"),
        ("Art", "16", "18"),
        ("Art", "14", "14"),
        ("Art", "16", "15"),
    ] {
        reserve(&mut ui, name, a, b);
        assert!(error(&ui.state));
        assert_eq!(titles(&ui), ["Chess"]);
    }
}

#[test]
fn cross_room_isolation() {
    let mut ui = open(960.);
    click(&mut ui, "elm");
    reserve(&mut ui, "Reading", "14", "15");
    assert_eq!(titles(&ui), ["Chess", "Reading"]);
    click(&mut ui, "oak");
    assert_eq!(titles(&ui), ["Pottery", "Choir"]);
    click(&mut ui, "elm");
    assert_eq!(free_hours(&ui.state), 5);
}

#[test]
fn cancel_and_undo() {
    let mut ui = open(960.);
    click(&mut ui, "cancel-10");
    assert_eq!(titles(&ui), ["Choir"]);
    assert_eq!(free_hours(&ui.state), 7);
    click(&mut ui, "elm");
    click(&mut ui, "undo");
    assert_eq!(titles(&ui), ["Pottery", "Choir"]);
    assert_eq!(free_hours(&ui.state), 5);
    click(&mut ui, "undo");
    assert_eq!(titles(&ui), ["Pottery", "Choir"]);
}

#[test]
fn rejected_after_add() {
    let mut ui = open(960.);
    reserve(&mut ui, "Painting", "15", "17");
    assert_eq!(free_hours(&ui.state), 3);
    reserve(&mut ui, "French", "16", "17");
    assert!(error(&ui.state));
    click(&mut ui, "undo");
    assert_eq!(titles(&ui), ["Pottery", "Choir"]);
    assert_eq!(free_hours(&ui.state), 5);
}

#[test]
fn narrow_controls() {
    let mut ui = open(480.);
    for id in [
        "oak",
        "elm",
        "title",
        "start",
        "end",
        "reserve",
        "theme",
        "cancel-10",
        "cancel-14",
    ] {
        let [x, y, w, h] = ui.presented(id).unwrap_or_else(|| panic!("missing {id}")).0;
        assert!(
            x >= -0.5 && y >= -0.5 && w > 0. && h > 0. && x + w <= 480.5 && y + h <= 600.5,
            "{id} outside viewport"
        );
    }
    click(&mut ui, "theme");
    reserve(&mut ui, "Morning", "09", "10");
    assert_eq!(titles(&ui), ["Morning", "Pottery", "Choir"]);
    assert_eq!(free_hours(&ui.state), 4);
}
