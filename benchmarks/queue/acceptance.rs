//! Evaluator-owned. Exercise the public UI and its read-only model probes.
use super::*;
use rune::{Env, Key, KeyEvent, Runtime};
type Ui = Runtime<State>;
fn settle(u: &mut Ui) {
    u.frame(0.);
    u.settle_all();
    u.frame(1. / 60.);
}
fn new_ui(w: f32) -> Ui {
    let mut u = Runtime::new(State::default(), view, (w, 600.), Env::new(false, 1.));
    settle(&mut u);
    u
}
fn click(u: &mut Ui, id: &str) {
    let (x, y) = u.find(id).unwrap_or_else(|| panic!("missing {id}"));
    u.pointer_down(x, y);
    u.pointer_up(x, y);
    settle(u)
}
fn fill(u: &mut Ui, id: &str, v: &str) {
    click(u, id);
    let mut ev = KeyEvent::from(Key::Command('a'));
    ev.mods.cmd = true;
    u.key(ev);
    u.paste(v);
    settle(u)
}
fn jobs(u: &Ui) -> Vec<String> {
    visible(&u.state).into_iter().map(|r| r.0).collect()
}
#[test]
fn initial() {
    let u = new_ui(960.);
    assert_eq!(jobs(&u), ["J1", "J2", "J3", "J4"]);
    for id in jobs(&u) {
        assert!(u.find(&id).is_some());
    }
}
#[test]
fn numeric() {
    let mut u = new_ui(960.);
    click(&mut u, "header/hours");
    assert_eq!(jobs(&u), ["J2", "J3", "J4", "J1"]);
}
#[test]
fn filters() {
    let mut u = new_ui(960.);
    fill(&mut u, "jobs-search", "AtLaS");
    assert_eq!(jobs(&u), ["J1", "J3"]);
    click(&mut u, "urgent");
    assert_eq!(jobs(&u), ["J1"]);
    assert!(u.find("J3").is_none());
}
#[test]
fn recovery() {
    let mut u = new_ui(960.);
    click(&mut u, "urgent");
    fill(&mut u, "jobs-search", "Cedar");
    assert!(jobs(&u).is_empty());
    click(&mut u, "reset");
    assert_eq!(jobs(&u), ["J1", "J2", "J3", "J4"]);
}
#[test]
fn identity() {
    let mut u = new_ui(960.);
    click(&mut u, "J3");
    click(&mut u, "header/hours");
    click(&mut u, "urgent");
    assert_eq!(selected(&u.state), ["J3"]);
    click(&mut u, "urgent");
    assert_eq!(selected(&u.state), ["J3"]);
}
#[test]
fn reject_then_correct() {
    let mut u = new_ui(960.);
    click(&mut u, "header/hours");
    click(&mut u, "jobs-edit-J1-hours");
    for v in ["0", "49"] {
        fill(&mut u, "jobs-editor", v);
        click(&mut u, "jobs-save");
        assert_eq!(visible(&u.state).last().unwrap().1, 12);
        assert!(u.find("jobs-editor").is_some());
    }
    fill(&mut u, "jobs-editor", "1");
    click(&mut u, "jobs-save");
    assert_eq!(visible(&u.state)[0], ("J1".into(), 1));
    assert!(u.find("jobs-editor").is_none());
}
#[test]
fn insertion() {
    let mut u = new_ui(960.);
    click(&mut u, "header/hours");
    click(&mut u, "add");
    click(&mut u, "add");
    let rows = visible(&u.state);
    assert_eq!(
        rows.iter().map(|r| r.1).collect::<Vec<_>>(),
        [2, 5, 5, 7, 9, 12]
    );
    assert_eq!(
        jobs(&u)
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        6
    );
}
#[test]
fn compact_controls() {
    for w in [480., 960.] {
        let mut u = new_ui(w);
        click(&mut u, "theme");
        for id in ["jobs-search", "theme", "urgent", "add"] {
            let [x, y, width, h] = u.presented(id).unwrap().0;
            assert!(
                x >= -0.5
                    && y >= -0.5
                    && width > 0.
                    && h > 0.
                    && x + width <= w + 0.5
                    && y + h <= 600.5,
                "{w} {id}"
            );
        }
        assert_eq!(jobs(&u).len(), 4);
    }
}
