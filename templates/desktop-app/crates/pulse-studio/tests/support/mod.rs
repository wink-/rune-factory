//! Keyboard and accessibility checks for offline Runtime fixtures.
use rune::rune_json::Value;
use rune::{Key, KeyEvent, Runtime};

fn settle<S: 'static>(ui: &mut Runtime<S>) {
    ui.frame(0.);
    ui.settle_all();
    ui.frame(1. / 60.);
}

pub fn assert_focus<S: 'static>(ui: &Runtime<S>, key: &str) {
    let focused = ui
        .elements()
        .into_iter()
        .find(|e| e.focused)
        .expect("lost keyboard focus");
    assert_eq!(
        focused.key.as_deref(),
        Some(key),
        "focus at {}",
        focused.path
    );
    assert!(!focused.disabled && !focused.inert, "{key} unavailable");
}

fn node<S: 'static>(ui: &Runtime<S>, key: &str) -> Value {
    let tree = ui.accessibility_json();
    let mut stack = vec![&tree];
    let mut found = None;
    while let Some(item) = stack.pop() {
        if item["key"] == key {
            assert!(found.replace(item).is_none(), "duplicate control {key}");
        }
        if let Some(children) = item["children"].as_array() {
            stack.extend(children);
        }
    }
    found
        .unwrap_or_else(|| panic!("missing accessible control {key}"))
        .clone()
}

/// Focus by accessible role and name, verify identity and activate with Space.
pub fn activate<S: 'static>(ui: &mut Runtime<S>, key: &str, role: &str, name: &str) {
    let control = node(ui, key);
    assert_eq!(control["role"], role, "{key} role");
    assert_eq!(control["name"], name, "{key} name");
    for required in ["focus", "click"] {
        assert!(
            control["actions"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == required)),
            "{key} lacks {required}"
        );
    }
    ui.focus_by_role(role, name);
    settle(ui);
    assert_focus(ui, key);
    ui.key(KeyEvent::from(Key::Text(" ".into())));
    settle(ui);
}

/// Require both state transitions, including the accessible state after each press.
pub fn check_switch<S: 'static>(ui: &mut Runtime<S>, key: &str, name: &str, read: fn(&S) -> bool) {
    let mut expected = read(&ui.state);
    for step in 0..=2 {
        if step > 0 {
            activate(ui, key, "switch", name);
            assert_focus(ui, key);
            expected = !expected;
        }
        assert_eq!(read(&ui.state), expected, "{key} after {step} presses");
        let control = node(ui, key);
        let states = control["states"].as_array().expect("missing switch state");
        for (state, present) in [("checked", expected), ("unchecked", !expected)] {
            assert_eq!(
                states.iter().any(|s| s == state),
                present,
                "{key} {state} after {step} presses"
            );
        }
    }
}
