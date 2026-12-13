//! Two series with hover readouts and a comparison switch. Requires the chart feature.
use super::{State, caption, title};
use rune::{Color, El, col, row};
use rune_kit_core::{Kit, LineChart, Switch};

#[derive(Default)]
pub struct Trend {
    pub hide_previous: bool,
    pub hovered: Option<usize>,
}

pub fn view(s: &State, k: &Kit, compact: bool) -> El {
    let current = [16.0, 39.0, 28.0, 51.0, 43.0, 86.0, 67.0];
    let previous = [20.0, 21.0, 18.0, 34.0, 29.0, 48.0, 40.0];
    let mut chart = LineChart::new("files")
        .label("Files imported per day")
        .labels(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])
        .series_colored("This week", current, k.c.bg_accent)
        .height(214.0)
        .line_width(2.5)
        .max_x_labels(if compact { 4 } else { 7 })
        .hovered(s.trend.hovered)
        .on_hover(|s: &mut State, i| s.trend.hovered = i);
    if !s.trend.hide_previous {
        chart = chart.series_colored("Last week", previous, Color::srgb(0xb098ff));
    }
    let total: f32 = current.iter().sum();
    let compare = Switch::new(!s.trend.hide_previous)
        .label("Compare")
        .on_toggle(|s: &mut State| s.trend.hide_previous = !s.trend.hide_previous)
        .build(k)
        .key("compare");
    col()
        .gap(16.0)
        .child(
            row()
                .center_y()
                .justify_between()
                .child(title("Weekly imports", k))
                .child(compare),
        )
        .child(caption(
            format!("{total:.0} files imported this week"),
            k.c.text_weak,
        ))
        .child(
            col()
                .fill(k.c.bg_deep)
                .radius(12.0)
                .padding(18.0)
                .child(chart.build(k)),
        )
}
