#![forbid(unsafe_code)]

//! A single switch, two scenes and a keyboard test. No service model needed.
use rune::{AppSpec, Cx, El, col, text};
use rune_kit_core::{Kit, Switch};

#[derive(Default)]
struct State {
    muted: bool,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let kit = Kit::neutral(true);
    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(kit.c.bg_base)
        .child(text(if s.muted { "Muted" } else { "Sound on" }).color(kit.c.text_base))
        .child(
            Switch::new(s.muted)
                .label("Mute")
                .on_toggle(|s: &mut State| s.muted = !s.muted)
                .build(&kit)
                .key("mute"),
        )
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("sound", |_| {}), ("muted", |s| s.muted = true)],
        ..AppSpec::new("Sound", (320.0, 180.0), State::default, view)
    });
}

#[test]
fn space_toggles_the_focused_switch() {
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = Runtime::new(State::default(), view, (320.0, 180.0), env);
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus("mute", true));
    rt.frame(0.0);
    rt.key(KeyEvent {
        key: Key::Text(" ".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.muted);
}
