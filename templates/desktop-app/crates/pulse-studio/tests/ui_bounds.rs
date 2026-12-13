#![forbid(unsafe_code)]

mod support;

use rune::{Env, Runtime};

use pulse_studio::{State, view};

fn runtime(width: f32, height: f32) -> Runtime<State> {
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = Runtime::new(State::default(), view, (width, height), env);
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

#[test]
fn keyboard_patterns_follow_the_presented_state() {
    for w in [420., 840.] {
        let mut rt = runtime(w, 620.);
        support::check_switch(&mut rt, "theme", "Dark mode", |s| !s.light);
        support::check_switch(&mut rt, "filter", "Issues only", |s| s.issues_only);
        support::activate(&mut rt, "run", "button", "Run checks");
        assert!(rt.state.recovered);
        support::assert_focus(&rt, "run");
        support::activate(&mut rt, "run", "button", "Reset demo");
        assert!(!rt.state.recovered);
    }
}

#[test]
fn filter_recovery_and_reset_follow_the_actual_controls() {
    let mut rt = runtime(840.0, 616.0);
    assert!(rt.find("gateway").is_some());
    tap(&mut rt, "filter");
    assert!(rt.state.issues_only);
    assert!(rt.find("gateway").is_none());
    assert!(rt.find("queue").is_some() && rt.find("search").is_some());
    tap(&mut rt, "run");
    assert!(rt.state.recovered && rt.find("empty").is_some());
    tap(&mut rt, "run");
    assert!(!rt.state.recovered && rt.find("empty").is_none());
    tap(&mut rt, "theme");
    assert!(rt.state.light);
}

#[test]
fn controls_and_version_fit_at_both_widths() {
    for (w, h) in [(420.0, 620.0), (840.0, 616.0)] {
        let rt = runtime(w, h);
        let rect = |key: &str| {
            rt.presented(key)
                .unwrap_or_else(|| panic!("missing {key}"))
                .0
        };
        for key in ["theme", "run", "filter", "services", "version"] {
            let [x, y, width, height] = rect(key);
            assert!(
                width > 0.0
                    && height > 0.0
                    && x >= 0.0
                    && y >= 0.0
                    && x + width <= w
                    && y + height <= h,
                "{key} outside {w}x{h}: {:?}",
                rect(key)
            );
        }
        let [x, _, width, _] = rect("headline");
        assert!(x + width <= rect("run")[0]);
        let [x, y, _, height] = rect("version");
        assert!(x <= 32.0 && h - y - height <= 34.0);
        let [_, top, _, list_height] = rect("services");
        assert!(top + list_height <= rect("footer")[1]);
    }
}
