#![forbid(unsafe_code)]
//! Shared bindings and headless interaction helpers for the five desktop applications.
pub use rune::{AppSpec, Color, Cx, El, Key, TextEdit, Tx, col, el, row, spacer};
pub use rune_extras::{
    Bind, Column, Data, Grid,
    design::*,
    kit::{Button, ButtonVariant, Cell, TextInput},
    shortcuts::{self, Actions, Shortcuts, Spec},
};
#[macro_export]
macro_rules! bind {
    ($field:ident) => {
        rune_extras::Bind::new(|s: &State| &s.$field, |s| &mut s.$field)
    };
}
pub fn action<S: 'static>(
    d: &Design,
    id: &str,
    title: &str,
    primary: bool,
    f: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(title)
        .variant(if primary {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Outline
        })
        .on_press(f)
        .build(&d.kit)
        .key(id)
}
pub fn spec<S: Default + 'static>(
    title: &'static str,
    view: fn(&S, &mut Cx<S>) -> El,
) -> AppSpec<S> {
    AppSpec {
        min_size: Some((480., 600.)),
        ..AppSpec::new(title, (1120., 760.), S::default, view)
    }
}
pub fn field<S: 'static>(
    d: &Design,
    key: &str,
    label: &str,
    edit: &TextEdit,
    lens: fn(&mut S) -> &mut TextEdit,
) -> El {
    TextInput::new(edit)
        .label(label)
        .placeholder(label)
        .large()
        .width(None)
        .on_edit(lens)
        .build(&d.kit)
        .key(key)
        .key_context("Typing")
        .shrink()
        .min_w(0.)
}
pub const WINDOW: &[Spec] = &[
    Spec::new("window.theme", "Switch theme", "mod+shift+l"),
    Spec::new("window.density", "Change density", "mod+shift+d"),
];
pub fn window<S: 'static>(
    s: &S,
    d: &Design,
    look: Bind<S, Appearance>,
    mut commands: Actions<S>,
    title: &str,
    subtitle: &str,
    body: El,
) -> El {
    commands.on("window.theme", move |s, _| (look.edit)(s).toggle_theme());
    commands.on("window.density", move |s, _| {
        (look.edit)(s).toggle_density()
    });
    let button = commands.button(s, &d.kit);
    commands.wrap(
        s,
        &d.kit,
        d.frame_with(look, title, subtitle, body, Some(button)),
    )
}
pub mod check {
    use super::*;
    use rune::{Env, KeyEvent, Runtime};
    pub fn ui<S: 'static>(s: S, view: fn(&S, &mut Cx<S>) -> El, w: f32) -> Runtime<S> {
        let mut u = Runtime::new(
            s,
            view,
            (w, if w <= 800. { 600. } else { 760. }),
            Env::new(false, 1.),
        );
        settle(&mut u);
        u
    }
    pub fn settle<S: 'static>(u: &mut Runtime<S>) {
        u.frame(0.);
        u.settle_all();
        u.frame(1. / 60.);
    }
    pub fn tap<S: 'static>(u: &mut Runtime<S>, key: &str) {
        let (x, y) = u.find(key).unwrap_or_else(|| panic!("missing {key}"));
        u.pointer_down(x, y);
        u.pointer_up(x, y);
        settle(u)
    }
    pub fn key<S: 'static>(u: &mut Runtime<S>, k: Key) {
        let mut e = KeyEvent::from(k);
        if matches!(e.key, Key::Command(_)) {
            e.mods.cmd = true;
        }
        u.key(e);
        settle(u)
    }
    pub fn fill<S: 'static>(u: &mut Runtime<S>, id: &str, text: &str) {
        tap(u, id);
        key(u, Key::Command('a'));
        u.paste(text);
        settle(u)
    }
    pub fn press<S: 'static>(u: &mut Runtime<S>, spec: &str) {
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
    pub fn sizes<S: Default + 'static>(view: fn(&S, &mut Cx<S>) -> El, ids: &[&str]) {
        for w in [480., 799., 800., 1120.] {
            let mut u = ui(S::default(), view, w);
            for mode in ["initial", "theme", "density"] {
                if mode != "initial" {
                    tap(&mut u, mode);
                }
                for id in ["theme", "density", "open-keys", "workspace"]
                    .iter()
                    .chain(ids.iter())
                {
                    let [x, y, width, h] = u
                        .presented(id)
                        .unwrap_or_else(|| panic!("missing {id} at {w}"))
                        .0;
                    assert!(
                        width > 0.
                            && h > 0.
                            && x >= -0.5
                            && x + width <= w + 0.5
                            && y >= -0.5
                            && y + h <= if w <= 800. { 600.5 } else { 760.5 },
                        "{id} at {w} ({mode}) [{x},{y},{width},{h}]"
                    );
                }
            }
        }
    }
}
