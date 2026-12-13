#![forbid(unsafe_code)]

//! A standalone collection. All examples use only Rune and Rune Kit Core.
mod activity;
mod datatable;
mod library;
mod preferences;
#[cfg(test)]
mod tests;
mod trend;

use rune::{AppSpec, Color, Cx, El, TextStyle, col, row, text};
use rune_kit_core::{Kit, SegmentedControl, root};

const PAGES: [&str; 4] = ["Library", "Activity", "Trends", "Settings"];

#[derive(Default)]
struct State {
    page: usize,
    library: library::Library,
    activity: activity::Activity,
    prefs: preferences::Preferences,
    trend: trend::Trend,
}

fn caption(value: impl Into<String>, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(13.0, 500.0))
        .color(color)
}

fn title(value: impl Into<String>, k: &Kit) -> El {
    text(value.into())
        .font(TextStyle::new(24.0, 640.0))
        .color(k.c.text_strong)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut k = Kit::neutral(true);
    k.segments_fit_labels = true;
    k.c.bg_accent = Color::srgb(0x42bca5);
    k.c.text_faint = Color::srgb(0xb5bdc8);
    let compact = cx.window_width() < 620.0;
    let nav = SegmentedControl::new(&PAGES, Some(s.page))
        .width(Some((cx.window_width() - 32.0).clamp(220.0, 384.0)))
        .label("Sections")
        .on_pick(|s: &mut State, index, _| s.page = index)
        .build(&k)
        .key("sections");
    let header = if compact {
        row().center().child(nav)
    } else {
        row()
            .center_y()
            .justify_between()
            .child(caption("FIELD NOTES", k.c.bg_accent))
            .child(nav)
    };
    let mut layers = Vec::new();
    let body = match s.page {
        0 => library::view(s, &k, compact),
        1 => activity::view(s, &k, compact),
        2 => trend::view(s, &k, compact),
        _ => preferences::view(s, &k, &mut layers, compact),
    };
    root(
        col()
            .padding(if compact { 16.0 } else { 28.0 })
            .gap(24.0)
            .fill(k.c.bg_base)
            .child(header.w_full())
            .child(body.key("page").grow(1.0).min_h(0.0)),
        layers,
    )
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("library", |_| {}),
            ("filtered", |s| {
                s.library.search = rune::TextEdit::new("alpine")
            }),
            ("empty", |s| {
                s.library.search = rune::TextEdit::new("glacier")
            }),
            ("activity", |s| s.page = 1),
            ("activity-review", |s| {
                s.page = 1;
                s.activity.preview("camera");
            }),
            ("activity-empty", |s| {
                s.page = 1;
                s.activity.preview("glacier");
            }),
            ("trends", |s| s.page = 2),
            ("settings", |s| s.page = 3),
            ("picker", |s| {
                s.page = 3;
                s.prefs.open_picker();
            }),
            ("confirm", |s| {
                s.page = 3;
                s.prefs.confirm = true;
            }),
        ],
        ..AppSpec::new("Field Notes", (800.0, 554.0), State::default, view)
    });
}
