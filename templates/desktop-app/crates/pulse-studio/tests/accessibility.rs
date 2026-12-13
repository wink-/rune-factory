#![forbid(unsafe_code)]

//! Save as tests/accessibility.rs in a Rune app with accessibility enabled.
use rune::accesskit::{Action, Role, Toggled};
use rune::{Current, Cx, El, Env, Key, KeyEvent, LiveRegion, Mods, Runtime, col, el, text};

fn settings(on: &bool, _: &mut Cx<bool>) -> El {
    col()
        .role("main")
        .w_full()
        .h_full()
        .child(text("Settings").current(Current::Page))
        .child(text("•").a11y_hidden())
        .child(
            el().key("sound")
                .role("switch")
                .label("Sound")
                .checked(*on)
                .focusable(true)
                .press_on_return()
                .size(140.0, 36.0)
                .on_press(|on: &mut bool| *on = !*on)
                .child(text("Sound")),
        )
        .child(
            el().role("status")
                .live_region(LiveRegion::Polite)
                .child(text(if *on { "Sound on" } else { "Sound off" })),
        )
}

#[test]
fn tab_and_enter_toggle_a_named_switch() {
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = Runtime::new(false, settings, (320.0, 180.0), env);
    rt.frame(0.0);
    for key in [Key::Tab, Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.presented_focus_key(), Some("sound"));
    }
    assert!(rt.state);
    rt.settle_all();
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let (_, switch) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Switch)
        .unwrap();
    assert_eq!(switch.label(), Some("Sound"));
    assert_eq!(switch.toggled(), Some(Toggled::True));
    assert!(switch.supports_action(Action::Focus));
    assert!(switch.supports_action(Action::Click));
}
