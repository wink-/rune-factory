//! Shortcut rebinding, text-field protection, contrast and narrow layouts across the four pages.

use super::*;

fn rebound(page: usize) -> State {
    let mut s = State {
        page,
        ..State::default()
    };
    s.keys
        .rebind("kanban.move_right", Some("mod+shift+right"))
        .unwrap();
    s.keys.rebind("kanban.undo", None).unwrap();
    s.keys.rebind("wizard.next", None).unwrap();
    s
}

#[test]
fn workflow_shortcuts_follow_rebinding_retirement_and_text_field_protection() {
    // A moved chord: the old one is inert and the new one works.
    let mut u = sized(rebound(12), 1040., 1.);
    tap(&mut u, "board-card-rel-105");
    press(&mut u, "mod+right");
    assert_eq!(lane(&u, "rel-105"), "review");
    press(&mut u, "mod+shift+right");
    assert_eq!(lane(&u, "rel-105"), "ready");
    // A retired command no longer runs from the keyboard.
    press(&mut u, "mod+z");
    assert_eq!(lane(&u, "rel-105"), "ready");
    // Not an in-field command: typing in the search, the same chord leaves the cards alone.
    fill(&mut u, "board-search", "docs");
    press(&mut u, "mod+left");
    assert_eq!(lane(&u, "rel-105"), "ready");
    // The same retirement on the wizard.
    let mut u = sized(rebound(14), 1040., 1.);
    fill(&mut u, "release-version", "v7.7.7");
    press(&mut u, "mod+enter");
    assert_eq!(u.state.wizard.stepper.current(), 0);
}

#[test]
fn workflow_text_on_tinted_surfaces_keeps_contrast_in_both_themes() {
    // Rune stores linear sRGB channels. A translucent surface is blended over each base.
    let over = |tint: rune::Color, bg: rune::Color| rune::Color {
        r: tint.r * tint.a + bg.r * (1. - tint.a),
        g: tint.g * tint.a + bg.g * (1. - tint.a),
        b: tint.b * tint.a + bg.b * (1. - tint.a),
        a: 1.,
    };
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    // (what, text, surface token, how much of it to blend). `None` takes the token as the
    // theme wrote it. The columns mirror what the views paint.
    let pairs = |c: &rune_kit_core::Palette| {
        [
            ("error", c.danger.fg, c.danger.bg, None),
            ("status", c.text_strong, c.bg_accent, Some(0.12)),
            ("selected row", c.text_strong, c.bg_accent, Some(0.14)),
            ("completed pill", c.success.fg, c.success.bg, None),
            ("warning pill", c.warning.fg, c.warning.bg, None),
            ("priority pill", c.text_strong, c.bg_accent, Some(0.14)),
            ("low priority", c.text_base, c.surface_weak, None),
            ("lane count", c.text_weak, c.bg_base, None),
            ("rail badge", c.success.fg, c.success.bg, None),
            ("rail error", c.danger.fg, c.danger.bg, None),
            ("quiet rail badge", c.text_weak, c.bg_base, None),
            ("active step", c.text_strong, c.bg_accent, Some(0.14)),
            ("active step pill", c.text_strong, c.bg_accent, Some(0.12)),
            ("failed step pill", c.text_strong, c.danger.bg, None),
            ("neutral chip", c.text_strong, c.surface_weak, None),
            ("accent chip", c.text_strong, c.bg_accent, Some(0.14)),
            ("success chip", c.text_strong, c.success.bg, None),
            ("warning chip", c.text_strong, c.warning.bg, None),
            ("danger chip", c.text_strong, c.danger.bg, None),
            ("card tag", c.text_weak, c.bg_deep, None),
        ]
    };
    let mut failing = Vec::new();
    for dark in [true, false] {
        let kit = view::theme(dark);
        let c = &kit.c;
        for base in [c.bg_base, c.bg_deep] {
            for (what, ink, surface, amount) in pairs(c) {
                let tint = match amount {
                    Some(part) => surface.alpha(part),
                    None => surface,
                };
                let surface = over(tint, base);
                let (a, b) = (luminance(ink), luminance(surface));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                if ratio < 4.5 {
                    failing.push(format!("{what} dark={dark} {ratio:.2}"));
                }
            }
        }
    }
    assert!(
        failing.is_empty(),
        "below WCAG AA for small text: {failing:#?}"
    );
}

#[test]
fn workflow_pages_bring_every_control_into_view_when_focused_in_narrow_windows() {
    for dark in [true, false] {
        for width in [410., 640.] {
            for (page, prefix) in [
                (12, "board-"),
                (13, "labels-"),
                (14, "release-"),
                (15, "regions-"),
            ] {
                let mut ui = sized(
                    State {
                        page,
                        dark,
                        ..State::default()
                    },
                    width,
                    1.,
                );
                // Start on the page's first control, then follow Tab around the whole window
                // until it comes back. A compact layout scrolls, so a control that has focus
                // has to be shown whole.
                let first = ui
                    .elements()
                    .into_iter()
                    .find(|e| {
                        e.focusable
                            && !e.disabled
                            && e.key.as_deref().is_some_and(|k| k.starts_with(prefix))
                    })
                    .and_then(|e| e.key)
                    .unwrap_or_else(|| panic!("{width}px page {page} has no controls"));
                ui.update(|_, tx| tx.focus(first.clone(), true));
                settle(&mut ui);
                let start = focused(&mut ui);
                let (mut seen, mut path, mut previous) = (0usize, start.clone(), String::new());
                while path != start || seen == 0 {
                    assert_ne!(
                        path, previous,
                        "{width}px page {page}: Tab is stuck on {path}"
                    );
                    assert!(
                        seen < 400,
                        "{width}px page {page}: Tab never returned to {first}"
                    );
                    previous = path.clone();
                    if let Some(key) = path.rsplit('/').find(|seg| seg.starts_with(prefix)) {
                        seen += 1;
                        let [x, y, w, h] = ui
                            .presented(key)
                            .unwrap_or_else(|| panic!("{width}px dark={dark}: {key} not presented"))
                            .0;
                        assert!(
                            x >= -0.5
                                && y >= -0.5
                                && w > 0.
                                && h > 0.
                                && x + w <= width + 0.5
                                && y + h <= 691.,
                            "{width}px dark={dark} page {page}: {key} has focus at {x} {y} {w} {h}"
                        );
                    }
                    key(&mut ui, Key::Tab);
                    path = focused(&mut ui);
                }
            }
        }
    }
}
