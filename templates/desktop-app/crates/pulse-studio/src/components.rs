//! Small compositions over Rune primitives. Pass a theme and data, keep state in the caller.
use rune::{Color, El, TextStyle, el, row, text};

use pulse_core::Health;

use crate::Theme;

pub fn label(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight))
        .color(color)
}

pub fn signal(color: Color) -> El {
    [10.0, 20.0, 14.0, 25.0]
        .into_iter()
        .fold(row().center_y().gap(3.0).a11y_hidden(), |mark, h| {
            mark.child(el().size(4.0, h).radius(2.0).fill(color))
        })
}

pub fn status(theme: &Theme, health: Health) -> El {
    let color = match health {
        Health::Healthy => theme.good,
        Health::Slow => theme.warning,
        Health::Offline => theme.danger,
    };
    row()
        .center_y()
        .gap(7.0)
        .px(10.0)
        .h(26.0)
        .radius(13.0)
        .fill(color.alpha(0.10))
        .child(el().size(6.0, 6.0).radius(3.0).fill(color).a11y_hidden())
        .child(label(health.label(), 12.0, 580.0, color))
}

/// Bars show relative latency. A gap in the data gets a short red mark.
pub fn latency_history(theme: &Theme, samples: &[Option<u16>]) -> El {
    let mut chart = row().gap(3.0).h(30.0).center_y().a11y_hidden();
    for sample in samples {
        let (height, color) = match sample {
            None => (4.0, theme.danger),
            Some(ms) if *ms >= 250 => (27.0, theme.warning),
            Some(ms) => (5.0 + (*ms as f32 * 0.21).min(19.0), theme.good),
        };
        chart = chart.child(el().size(4.0, height).radius(2.0).fill(color.alpha(0.82)));
    }
    chart
}
