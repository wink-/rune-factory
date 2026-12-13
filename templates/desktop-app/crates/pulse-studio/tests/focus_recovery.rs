#![forbid(unsafe_code)]

//! Standalone keyboard test for Rune 8aff10c. Older pins may call the two-argument
//! handler builder on_press_tx. Check the locked El methods before adapting it.
use rune::{
    Cx, El, Env, Key, KeyEvent, Mods, Runtime, ScrollSpec, TextEdit, TextStyle, Tx, col, el, text,
    text_input,
};

struct Draft {
    name: TextEdit,
    rejected: bool,
    saved: Option<String>,
}

fn reveal_field(tx: &mut Tx) {
    tx.focus("name", true);
    tx.scroll_center_in_instant("form", "name");
}

fn form(s: &Draft, _: &mut Cx<Draft>) -> El {
    col()
        .key("form")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            el().key("edit")
                .role("button")
                .label("Edit name")
                .focusable(true)
                .press_on_return()
                .size(140., 32.)
                .on_press(|_: &mut Draft, tx: &mut Tx| reveal_field(tx))
                .child(text("Edit name")),
        )
        .child(el().h(210.))
        .child(
            text_input(&s.name, TextStyle::new(14., 400.))
                .key("name")
                .label("Name")
                .invalid(s.rejected)
                .single_line()
                .size(140., 32.)
                .on_edit(|s: &mut Draft| &mut s.name),
        )
        .child(
            el().key("save")
                .role("button")
                .label("Save")
                .focusable(true)
                .press_on_return()
                .size(140., 32.)
                .on_press(|s: &mut Draft, tx: &mut Tx| {
                    s.rejected = s.name.text.trim().is_empty();
                    if s.rejected {
                        reveal_field(tx);
                    } else {
                        s.saved = Some(s.name.text.clone());
                    }
                })
                .child(text("Save")),
        )
}

// Both edges must fit, even if the control is only partially clipped.
fn contains(viewport: [f32; 4], rect: [f32; 4]) -> bool {
    (0..2).all(|axis| {
        rect[axis + 2] > 0.
            && rect[axis] >= viewport[axis] - 0.5
            && rect[axis] + rect[axis + 2] <= viewport[axis] + viewport[axis + 2] + 0.5
    })
}

#[test]
fn tab_back_reject_and_type_immediately() {
    // A partially clipped bottom row still has its top edge inside the viewport.
    assert!(!contains(
        [220., 69.5, 600., 562.5],
        [252., 625.4219, 129.5, 27.]
    ));
    let mut rt = Runtime::new(
        Draft {
            name: TextEdit::new(""),
            rejected: false,
            saved: None,
        },
        form,
        (260., 144.),
        Env {
            scale: 1.,
            system_dark: false,
        },
    );
    rt.frame(0.);
    let press = |rt: &mut Runtime<Draft>, key, shift, expected: &str| {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.presented_focus_key(), Some(expected));
        let field = rt.presented(expected).unwrap().0;
        let view = rt.presented("form").unwrap().0;
        assert!(
            contains(view, field),
            "{expected} {field:?} outside {view:?}"
        );
    };
    press(&mut rt, Key::Tab, false, "edit");
    assert!(!contains(
        rt.presented("form").unwrap().0,
        rt.presented("name").unwrap().0
    ));
    press(&mut rt, Key::Enter, false, "name");
    press(&mut rt, Key::Tab, false, "save");
    press(&mut rt, Key::Tab, true, "name");
    press(&mut rt, Key::Tab, false, "save");
    press(&mut rt, Key::Enter, false, "name");
    assert!(rt.state.rejected && rt.state.saved.is_none());
    press(&mut rt, Key::Text("Ada".into()), false, "name");
    assert_eq!(rt.state.name.text, "Ada");
    press(&mut rt, Key::Tab, false, "save");
    press(&mut rt, Key::Enter, false, "save");
    assert_eq!(rt.state.saved.as_deref(), Some("Ada"));
    assert!(!rt.state.rejected);
}
