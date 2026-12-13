use super::*;
use Kind::*;
impl Chart<'_> {
    pub(super) fn cartesian(&self, p: &mut Painting, data: &[Datum], offset: usize) {
        let (w, h) = (p.w, p.h);
        let kind = self.kind;
        let step = w / data.len() as f32;
        let first = if kind == Waterfall {
            self.data[..offset].iter().map(|d| d.value).sum()
        } else {
            0.
        };
        let (mut lo, mut hi) = if matches!(kind, Candle | Scatter | Bubble) {
            (f64::INFINITY, f64::NEG_INFINITY)
        } else {
            (0f64, 0f64)
        };
        let mut cumulative = first;
        for d in data {
            let (a, b) = match kind {
                Candle => (d.low, d.high),
                Grouped => (d.value.min(d.other), d.value.max(d.other)),
                Stacked => (
                    d.value.min(0.) + d.other.min(0.),
                    d.value.max(0.) + d.other.max(0.),
                ),
                Waterfall => {
                    let old = cumulative;
                    cumulative += d.value;
                    (cumulative.min(old), cumulative.max(old))
                }
                _ => (d.value, d.value),
            };
            lo = lo.min(a);
            hi = hi.max(b);
        }
        if lo == hi {
            lo -= 1.;
            hi += 1.
        }
        let plot_h = if kind == Candle { h * 0.76 } else { h };
        p.bounds = Some((lo, hi));
        let mut s = grid_lines(w, plot_h, self.grid);
        let y = |v: f64| 2. + (plot_h - 4.) * (1. - ((v - lo) / (hi - lo)) as f32);
        let x = |i: usize| step * (i as f32 + 0.5);
        if lo < 0. && hi > 0. {
            s = s.line(
                [0., y(0.)],
                [w, y(0.)],
                1.2,
                LineCap::Butt,
                self.accent.alpha(0.45),
            )
        }
        let make_rect = |center: f32, width: f32, a: f64, b: f64| {
            [
                center - width / 2.,
                y(a).min(y(b)),
                width,
                (y(a) - y(b)).abs().max(0.65),
            ]
        };
        let width = (step * if kind == Histogram { 0.95 } else { 0.64 }).clamp(0.6, 72.);
        let min_x = data.iter().map(|d| d.other).fold(f64::INFINITY, f64::min);
        let max_x = data
            .iter()
            .map(|d| d.other)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_n = data.iter().map(|d| d.count).max().unwrap_or(1).max(1);
        cumulative = first;
        for (i, d) in data.iter().enumerate() {
            let idx = i + offset;
            let cx = x(i);
            let selected = self.selected.contains(&idx) || self.viewport.focus == Some(idx);
            let ink = self.ink(idx, self.accent);
            let mut hit = Hit::Rect([step * i as f32, 0., step, h]);
            if let (Some(a), Some(b)) = (self.viewport.brush, self.viewport.focus)
                && (a.min(b)..=a.max(b)).contains(&idx)
            {
                s = s.rect([i as f32 * step, 0., step, h], self.accent.alpha(0.14));
            }
            match kind {
                Grouped => {
                    s = s
                        .rounded_rect(
                            make_rect(cx - width / 4., width * 0.46, 0., d.value),
                            2.,
                            ink,
                        )
                        .rounded_rect(
                            make_rect(cx + width / 4., width * 0.46, 0., d.other),
                            2.,
                            self.ink(idx, color(2, self.dark)),
                        );
                }
                Stacked => {
                    let a = if d.value.signum() == d.other.signum() {
                        d.value
                    } else {
                        0.
                    };
                    s = s.rect(make_rect(cx, width, 0., d.value), ink).rect(
                        make_rect(cx, width, a, a + d.other),
                        self.ink(idx, color(2, self.dark)),
                    );
                }
                Waterfall => {
                    let next = cumulative + d.value;
                    let c = if d.value < 0. {
                        color(4, self.dark)
                    } else {
                        color(1, self.dark)
                    };
                    if i > 0 {
                        s = s.line(
                            [x(i - 1) + width / 2., y(cumulative)],
                            [cx - width / 2., y(cumulative)],
                            1.,
                            LineCap::Butt,
                            self.accent,
                        )
                    }
                    s = s.rect(make_rect(cx, width, cumulative, next), self.ink(idx, c));
                    cumulative = next;
                }
                Scatter | Bubble => {
                    let scale = if max_x > min_x {
                        (d.other - min_x) / (max_x - min_x)
                    } else {
                        0.5
                    };
                    let pos = [
                        12. + (w - 24.) * scale as f32,
                        y(d.value).clamp(8., (h - 8.).max(8.)),
                    ];
                    let size = if kind == Bubble {
                        6. + 18. * (d.count as f32 / max_n as f32).sqrt()
                    } else {
                        9.
                    };
                    s = dot(s, pos, size, if selected { ink } else { ink.alpha(0.72) });
                    hit = Hit::Dot(pos);
                }
                Candle => {
                    let c = self.ink(
                        idx,
                        if d.value >= d.open {
                            color(1, self.dark)
                        } else {
                            color(4, self.dark)
                        },
                    );
                    s = s
                        .line([cx, y(d.low)], [cx, y(d.high)], 1., LineCap::Butt, c)
                        .rect(make_rect(cx, width, d.value, d.open), c);
                    let vol = (d.other / max_x.max(1.)) as f32 * h * 0.18;
                    s = s.rect([cx - width / 2., h - vol, width, vol], c.alpha(0.5));
                }
                _ => {
                    s = s.rounded_rect(
                        make_rect(cx, width, 0., d.value),
                        if kind == Histogram { 0. } else { 3. },
                        ink,
                    )
                }
            }
            p.hits.0.push((idx, hit));
            if selected && !matches!(kind, Scatter | Bubble) {
                s = s.line([cx, 0.], [cx, h], 1., LineCap::Butt, ink.alpha(0.65))
            }
        }
        p.shape = s;
    }
}
