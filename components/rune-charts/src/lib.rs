#![forbid(unsafe_code)]
use rune::{Color, El, LineCap, Phase, Shape, canvas};
pub use rune_charts_core::*;
pub use rune_extras::{Bind, design, kit, rune, shortcuts};
use std::f32::consts::TAU;
use std::rc::Rc;
mod cartesian;
mod series;
mod special;
use series::grid_lines;

#[derive(Clone, Copy, Debug)]
pub enum Gesture {
    Hover(Option<usize>),
    Start(usize),
    Sweep(usize),
    Finish(usize),
    Cancel,
}
#[derive(Clone, Copy)]
enum Hit {
    Rect([f32; 4]),
    Samples {
        width: f32,
        height: f32,
        len: usize,
    },
    Dot([f32; 2]),
    Arc {
        origin: [f32; 2],
        from: f32,
        to: f32,
        inner: f32,
        outer: f32,
    },
}
#[derive(Default)]
struct Hits(Vec<(usize, Hit)>);
impl Hits {
    fn at(&self, x: f32, y: f32) -> Option<usize> {
        let mut nearest = None;
        let mut distance = 16.;
        for &(i, h) in &self.0 {
            let inside = match h {
                Hit::Samples { width, height, len } => {
                    if (0.0..=width).contains(&x) && (0.0..=height).contains(&y) {
                        return Some(i + ((x / width * len as f32) as usize).min(len - 1));
                    }
                    false
                }
                Hit::Rect([u, v, w, t]) => (u..=u + w).contains(&x) && (v..=v + t).contains(&y),
                Hit::Arc {
                    origin: [u, v],
                    from,
                    to,
                    inner,
                    outer,
                } => {
                    let r = (x - u).hypot(y - v);
                    let a = (x - u).atan2(v - y).rem_euclid(TAU);
                    (inner..=outer).contains(&r) && (from..=to).contains(&a)
                }
                Hit::Dot([u, v]) => {
                    let d = (x - u).hypot(y - v);
                    if d < distance {
                        nearest = Some(i);
                        distance = d
                    }
                    false
                }
            };
            if inside {
                return Some(i);
            }
        }
        nearest
    }
}
pub fn color(i: usize, dark: bool) -> Color {
    let light = [
        0x2168c7, 0x0f9883, 0xd48b21, 0x7754be, 0xce5273, 0x37a5cd, 0x596c91, 0x8a9f21,
    ];
    let night = [
        0x71b3ff, 0x53d5c0, 0xffc96c, 0xb398ff, 0xff90ab, 0x7fd3f1, 0x9badd0, 0xd5e47d,
    ];
    Color::srgb(if dark { night[i % 8] } else { light[i % 8] })
}
fn dot(s: Shape, p: [f32; 2], diameter: f32, c: Color) -> Shape {
    s.line(p, [p[0] + 0.001, p[1]], diameter, LineCap::Round, c)
}
pub struct Chart<'a> {
    pub kind: Kind,
    pub data: &'a [Datum],
    pub viewport: &'a Viewport,
    pub selected: &'a [usize],
    pub dark: bool,
    pub accent: Color,
    pub grid: Color,
    pub width: f32,
    pub height: f32,
}
pub struct Painting {
    shape: Shape,
    hits: Hits,
    w: f32,
    h: f32,
    pub bounds: Option<(f64, f64)>,
}
impl Painting {
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.at(x, y)
    }
    pub fn interactive<S: 'static>(
        self,
        name: &str,
        send: impl Fn(&mut S, Gesture) + Copy + 'static,
    ) -> El {
        let Self {
            shape, hits, w, h, ..
        } = self;
        let drag = Rc::new(hits);
        let hover = drag.clone();
        canvas(shape.view_box(w, h))
            .grow(1.)
            .min_w(0.)
            .h(h)
            .key("plot")
            .role("group")
            .label(name)
            .on_pointer_move_local(move |s: &mut S, p, tx| {
                if !p.pressing {
                    tx.instant();
                    send(
                        s,
                        Gesture::Hover(hover.at(p.x * w / p.w.max(1.), p.y * h / p.h.max(1.))),
                    );
                }
            })
            .on_hover_change(move |s: &mut S, over, _| {
                if !over {
                    send(s, Gesture::Hover(None))
                }
            })
            .on_drag(move |s: &mut S, p, tx| {
                tx.instant();
                let index = drag.at(
                    (p.x * w / p.w.max(1.)).clamp(0., w),
                    (p.y * h / p.h.max(1.)).clamp(0., h),
                );
                match (p.phase, index) {
                    (Phase::Down, Some(i)) => send(s, Gesture::Start(i)),
                    (Phase::Move, Some(i)) => send(s, Gesture::Sweep(i)),
                    (Phase::Up, Some(i)) if !p.cancelled() => send(s, Gesture::Finish(i)),
                    (Phase::Up, _) => send(s, Gesture::Cancel),
                    _ => {}
                }
            })
    }
}
impl Chart<'_> {
    pub fn paint(&self) -> Painting {
        let (w, h) = (self.width.max(1.), self.height.max(1.));
        let mut p = Painting {
            shape: Shape::new(),
            hits: Hits::default(),
            w,
            h,
            bounds: None,
        };
        let range = self.viewport.range(self.data.len());
        let data = &self.data[range.clone()];
        if !data.is_empty() && matches!(self.kind, Kind::Line | Kind::Area | Kind::Sparkline) {
            self.series(&mut p, data, range.start);
            return p;
        }
        if data.is_empty() || data.iter().any(|d| !d.valid()) {
            return p;
        }
        match self.kind {
            Kind::Donut
            | Kind::Pie
            | Kind::Radar
            | Kind::Treemap
            | Kind::Heatmap
            | Kind::Gauge
            | Kind::Funnel => self.special(&mut p, data, range.start),
            _ => self.cartesian(&mut p, data, range.start),
        };
        p
    }
    /// Apply the same selection and hover colors to marks and legend swatches.
    pub fn ink(&self, i: usize, base: Color) -> Color {
        let v = self.viewport;
        if matches!(self.kind, Kind::Pie | Kind::Donut)
            && (v.focus == Some(i) || self.selected.contains(&i))
        {
            return base;
        }
        if v.focus == Some(i) {
            return color(2, self.dark);
        }
        if self.selected.contains(&i) {
            return color(4, self.dark);
        }
        if !self.selected.is_empty() {
            return base.alpha(0.36);
        }
        base
    }
}
/// A real series in a grid cell. Gaps split runs and a constant series stays centered.
pub fn sparkline(values: &[f64], ink: Color, height: f32) -> El {
    let idx = envelope(values, 96);
    let (min, max) = idx
        .iter()
        .map(|&i| values[i])
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| {
            (a.min(n), b.max(n))
        });
    let mut shape = Shape::new();
    for run in idx.split(|&i| !values[i].is_finite()) {
        let path: Vec<_> = run
            .iter()
            .map(|&i| {
                let k = if min == max {
                    0.5
                } else {
                    (values[i] - min) / (max - min)
                };
                [
                    i as f32 / (values.len().saturating_sub(1).max(1) as f32) * 96.,
                    18. - 16. * k as f32,
                ]
            })
            .collect();
        if path.len() > 1 {
            shape = shape.stroke(path, 1.6, ink)
        } else if let Some(&v) = path.first() {
            shape = dot(shape, v, 3., ink)
        }
    }
    canvas(shape.view_box(96., 20.)).w_full().h(height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;
    fn plot(kind: Kind, data: &[Datum]) -> Painting {
        Chart {
            kind,
            data,
            viewport: &Viewport::default(),
            selected: &[],
            dark: false,
            accent: color(0, false),
            grid: color(2, false),
            width: 320.,
            height: 160.,
        }
        .paint()
    }
    #[test]
    fn all_kinds_handle_empty_single_and_positive_series() {
        let points: Vec<_> = (0..8)
            .map(|i| Datum {
                other: (8 - i) as f64,
                low: 1.,
                high: 10.,
                open: 2.,
                ..Datum::new(i.to_string(), i as f64 + 1.)
            })
            .collect();
        for kind in [
            Line, Area, Bar, Stacked, Grouped, Histogram, Scatter, Bubble, Sparkline, Volume,
            Candle, Waterfall, Heatmap, Gauge, Treemap, Radar, Pie, Donut, Funnel,
        ] {
            assert!(plot(kind, &[]).shape.is_empty());
            for len in [1, 8] {
                let p = plot(kind, &points[..len]);
                assert!(!p.shape.is_empty(), "{kind:?}");
                assert_eq!(
                    p.hits.0.len(),
                    if matches!(kind, Line | Area | Sparkline) {
                        1
                    } else {
                        len
                    }
                );
            }
        }
        let line = plot(Line, &[Datum::new("initial", 40_000.)]);
        assert_eq!(line.bounds, Some((38_000., 42_000.)));
        assert_eq!(plot(Scatter, &points).hit_test(12., 152.), None);
        let d = plot(Donut, &points);
        assert_eq!(d.hit_test(160., 80.), None);
        assert_eq!(d.hit_test(161., 20.), Some(0));
        assert_eq!(d.hit_test(159., 20.), Some(7));
    }
    #[test]
    fn dense_traces_preserve_extrema_and_original_hit_indices() {
        let mut data = vec![Datum::default(); 64_000];
        data[12_345].value = 91.;
        data[123].value = f64::NAN;
        for kind in [Line, Area] {
            let p = plot(kind, &data);
            assert_eq!(p.bounds, Some((0., 91.)));
            assert_eq!(p.hit_test(12_345.5 / 200., 40.), Some(12_345));
            assert_eq!(p.hit_test(320., 160.), Some(63_999));
            assert_eq!(p.hit_test(-1., 160.), None);
        }
    }
    #[test]
    fn diverging_stacks_and_waterfall_cover_negative_values() {
        let data = [
            Datum {
                other: -20.,
                ..Datum::new("a", 5.)
            },
            Datum {
                other: 3.,
                ..Datum::new("b", 4.)
            },
            Datum::new("c", -10.),
        ];
        let stack = plot(Stacked, &data);
        assert_eq!(stack.bounds, Some((-20., 7.)));
        assert_eq!(stack.hit_test(160., 95.), Some(1));
        assert_eq!(plot(Waterfall, &data).bounds, Some((-1., 9.)));
    }
}
