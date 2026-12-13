use super::*;
use rune::{Env, Key, KeyEvent, Runtime};

fn settle(rt: &mut Runtime<State>) {
    rt.frame(0.);
    rt.settle_all();
    rt.frame(1. / 60.);
}

fn open(width: f32) -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (width, 600.), Env::new(true, 1.));
    settle(&mut rt);
    rt
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    assert!((0.0..600.).contains(&y), "{key} off screen at {y}");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn press(rt: &mut Runtime<State>, k: Key) {
    rt.key(KeyEvent::from(k));
    settle(rt);
}

fn type_in(rt: &mut Runtime<State>, key: &str, input: &str) {
    tap(rt, key);
    for c in input.chars() {
        press(rt, Key::Text(c.to_string()));
    }
}

#[test]
fn validation_and_availability() {
    let mut day = Day::default();
    for (start, end) in [
        ("8", "10"),
        ("15", "18"),
        ("13", "13"),
        ("14", "12"),
        ("", "10"),
        ("09", ""),
        ("9.0", "10"),
        ("+9", "10"),
        ("-9", "10"),
        ("9", "10:00"),
        ("4294967297", "17"),
        ("09", "11"),
        ("09", "17"),
        ("10", "11"),
        ("10", "12"),
        ("11", "13"),
    ] {
        assert!(
            day.reserve("Event", start, end).is_err(),
            "{start} to {end}"
        );
    }
    assert!(day.reserve("  ", "09", "10").is_err());
    assert_eq!(day.remaining(), 5);
    assert_eq!(day.undo_room(), None);
    day.reserve("Late", "15", "17").unwrap();
    day.reserve("Early", "9", "10").unwrap();
    day.reserve("Middle", "12", "14").unwrap();
    assert_eq!(day.remaining(), 0);
    assert_eq!(
        day.list().iter().map(|b| b.start).collect::<Vec<_>>(),
        [9, 10, 12, 14, 15]
    );
    day.undo();
    assert_eq!(day.remaining(), 2);
    assert_eq!(day.undo_room(), None);
}

#[test]
fn default_and_dark_controls_fit() {
    for width in [480., 799., 800., 960.] {
        let mut rt = open(width);
        assert_eq!(free_hours(&rt.state), 5);
        assert_eq!(
            bookings(&rt.state),
            [("Pottery".into(), 10, 12), ("Choir".into(), 14, 15)]
        );
        for dark in [false, true] {
            assert_eq!(rt.state.look.dark, dark);
            assert!(rt.find_by_role("switch", "Dark mode").is_ok());
            assert!(rt.find_by_role("button", "Reserve").is_ok());
            // Keep the full closing time and availability visible on narrow screens.
            assert!(rt.presented("opening-hours").unwrap().0[2] >= 109.);
            assert!(rt.presented("free-hours").unwrap().0[2] >= 92.);
            let mut boxes: Vec<(&str, [f32; 4])> = vec![];
            for key in [
                "theme",
                "oak",
                "elm",
                "title",
                "start",
                "end",
                "reserve",
                "undo",
                "cancel-10",
                "cancel-14",
            ] {
                let [x, y, w, h] = rt
                    .presented(key)
                    .unwrap_or_else(|| panic!("absent {key}"))
                    .0;
                assert!(
                    x >= 0.
                        && y >= 0.
                        && w >= 42.
                        && h >= 24.
                        && x + w <= width + 0.1
                        && y + h <= 600.1,
                    "{key} at width {width}: {x},{y} {w}x{h}"
                );
                for (other, [ox, oy, ow, oh]) in &boxes {
                    assert!(
                        x + w <= *ox || y + h <= *oy || ox + ow <= x || oy + oh <= y,
                        "{key} overlaps {other}"
                    );
                }
                boxes.push((key, [x, y, w, h]));
            }
            tap(&mut rt, "theme");
        }
        assert!(!rt.state.look.dark);
    }
}

#[test]
fn correct_a_rejected_draft_then_undo_in_another_room() {
    for width in [480., 960.] {
        let mut rt = open(width);
        let original = bookings(&rt.state);
        type_in(&mut rt, "title", "  Yoga  ");
        type_in(&mut rt, "start", "09");
        type_in(&mut rt, "end", "11");
        tap(&mut rt, "reserve");
        assert!(error(&rt.state) && rt.find("error").is_some());
        assert_eq!(bookings(&rt.state), original);
        assert_eq!(rt.state.title.text, "  Yoga  ");
        assert_eq!(rt.state.start.text, "09");
        assert_eq!(rt.state.end.text, "11");
        tap(&mut rt, "end");
        press(&mut rt, Key::End);
        press(&mut rt, Key::Backspace);
        press(&mut rt, Key::Text("0".into()));
        press(&mut rt, Key::Enter);
        assert!(!error(&rt.state) && rt.find("error").is_none());
        assert!(rt.state.title.text.is_empty());
        assert_eq!(bookings(&rt.state)[0], ("Yoga".into(), 9, 10));
        assert!(rt.find("cancel-9").is_some());
        assert_eq!(free_hours(&rt.state), 4);
        tap(&mut rt, "elm");
        assert_eq!(bookings(&rt.state), [("Chess".into(), 11, 13)]);
        assert_eq!(free_hours(&rt.state), 6);
        assert!(rt.find("cancel-9").is_none());
        tap(&mut rt, "reserve");
        assert!(error(&rt.state));
        tap(&mut rt, "undo");
        assert_eq!(rt.state.day.room, Room::Oak);
        assert_eq!(bookings(&rt.state), original);
        assert_eq!(rt.state.day.undo_room(), None);
        assert!(!error(&rt.state));
    }
}

#[test]
fn simultaneous_bookings_and_cancel_undo() {
    let mut rt = open(480.);
    tap(&mut rt, "elm");
    type_in(&mut rt, "title", "Dance");
    type_in(&mut rt, "start", "14");
    type_in(&mut rt, "end", "15");
    tap(&mut rt, "reserve");
    let both = bookings(&rt.state);
    assert_eq!(both, [("Chess".into(), 11, 13), ("Dance".into(), 14, 15)]);
    tap(&mut rt, "cancel-11");
    assert_eq!(free_hours(&rt.state), 7);
    tap(&mut rt, "oak");
    assert_eq!(bookings(&rt.state)[1].0, "Choir");
    tap(&mut rt, "undo");
    assert_eq!(bookings(&rt.state), both);
    tap(&mut rt, "undo");
    assert_eq!(bookings(&rt.state), both);
    tap(&mut rt, "cancel-11");
    tap(&mut rt, "cancel-14");
    assert!(bookings(&rt.state).is_empty());
    assert_eq!(free_hours(&rt.state), 8);
}

#[test]
fn all_day_can_scroll_to_and_cancel_the_last_event() {
    let mut rt = open(480.);
    rt.update(|s, _| {
        s.day.cancel(10);
        s.day.cancel(14);
        for h in 9..16 {
            s.day
                .reserve(
                    &"Book club ".repeat(30),
                    &h.to_string(),
                    &(h + 1).to_string(),
                )
                .unwrap();
        }
    });
    settle(&mut rt);
    type_in(&mut rt, "title", "Workshop");
    type_in(&mut rt, "start", "16");
    type_in(&mut rt, "end", "17");
    tap(&mut rt, "reserve");
    assert_eq!(free_hours(&rt.state), 0);
    press(&mut rt, Key::Text("R".into()));
    assert_eq!(rt.state.title.text, "R");
    tap(&mut rt, "cancel-16");
    assert_eq!(free_hours(&rt.state), 1);
    assert_eq!(bookings(&rt.state).last().unwrap().1, 15);
}
