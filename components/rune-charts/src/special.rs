use super::*;
use Kind::*;

fn split(values: &[Datum], r: [f32; 4], out: &mut Vec<[f32; 4]>) {
    if values.len() == 1 {
        out.push(r);
        return;
    }
    let total: f64 = values.iter().map(|d| d.value.max(0.)).sum();
    let mut sum = 0.;
    let mut cut = 1;
    for (i, d) in values[..values.len() - 1].iter().enumerate() {
        sum += d.value.max(0.);
        cut = i + 1;
        if sum >= total / 2. {
            break;
        }
    }
    let f = if total > 0. {
        (sum / total) as f32
    } else {
        0.5
    };
    let [x, y, w, h] = r;
    let (a, b) = if w >= h {
        ([x, y, w * f, h], [x + w * f, y, w * (1. - f), h])
    } else {
        ([x, y, w, h * f], [x, y + h * f, w, h * (1. - f)])
    };
    split(&values[..cut], a, out);
    split(&values[cut..], b, out);
}
fn polar(origin: [f32; 2], angle: f32, r: f32) -> [f32; 2] {
    [origin[0] + angle.sin() * r, origin[1] - angle.cos() * r]
}
fn sector(mut s: Shape, center: [f32; 2], a: f32, b: f32, r1: f32, r2: f32, c: Color) -> Shape {
    if b <= a {
        return s;
    }
    let n = ((b - a) * 24.).ceil() as usize;
    let ang = |i| a + (b - a) * i as f32 / n as f32;
    let mut path: Vec<_> = (0..=n).map(|i| polar(center, ang(i), r2)).collect();
    if r1 > 0. {
        path.extend((0..=n).rev().map(|i| polar(center, ang(i), r1)))
    } else {
        path.push(center)
    }
    s = s.fill(path, c);
    s
}
impl Chart<'_> {
    pub(super) fn special(&self, p: &mut Painting, data: &[Datum], offset: usize) {
        let (w, h) = (p.w, p.h);
        let n = data.len();
        let mut s = Shape::new();
        let max = data
            .iter()
            .map(|d| d.value)
            .fold(0f64, f64::max)
            .max(f64::EPSILON);
        let total = data
            .iter()
            .map(|d| d.value.max(0.))
            .sum::<f64>()
            .max(f64::EPSILON);
        let min = data.iter().map(|d| d.value).fold(f64::INFINITY, f64::min);
        let center = [w / 2., h / 2.];
        let radius = w.min(h) * 0.46;
        let mut areas = vec![];
        if self.kind == Treemap {
            split(data, [0., 0., w, h], &mut areas)
        }
        let mut a = 0.;
        let mut polygon = vec![];
        if self.kind == Radar {
            for m in 1..=4 {
                let path: Vec<_> = (0..=n)
                    .map(|i| polar(center, TAU * i as f32 / n as f32, radius * m as f32 / 4.))
                    .collect();
                s = s.stroke(path, 1., self.grid)
            }
        }
        for (i, d) in data.iter().enumerate() {
            let idx = i + offset;
            let fraction = (d.value.max(0.) / max) as f32;
            let ink = self.ink(idx, color(idx, self.dark));
            let hit = match self.kind {
                Pie | Donut => {
                    let b = a + TAU * (d.value.max(0.) / total) as f32;
                    let inner = if self.kind == Donut {
                        radius * 0.61
                    } else {
                        0.
                    };
                    let outer = if self.viewport.focus == Some(idx) {
                        radius * 1.07
                    } else {
                        radius
                    };
                    let gap = ((b - a) * 0.04).min(0.012);
                    s = sector(s, center, a + gap, b - gap, inner, outer, ink);
                    let hit = Hit::Arc {
                        origin: center,
                        from: a,
                        to: b,
                        inner,
                        outer,
                    };
                    a = b;
                    hit
                }
                Gauge => {
                    let step = w / n as f32;
                    let r = (step * 0.47).min(h * 0.85);
                    let center = [(i as f32 + 0.5) * step, (h + r) * 0.5];
                    let start = -TAU / 4.;
                    s = sector(s, center, start, -start, r * 0.69, r, self.grid);
                    s = sector(
                        s,
                        center,
                        start,
                        start + fraction * TAU / 2.,
                        r * 0.69,
                        r,
                        ink,
                    );
                    Hit::Rect([step * i as f32, 0., step, h])
                }
                Radar => {
                    let theta = TAU * i as f32 / n as f32;
                    let pt = polar(center, theta, radius * fraction);
                    s = s.line(
                        center,
                        polar(center, theta, radius),
                        1.,
                        LineCap::Butt,
                        self.grid,
                    );
                    s = dot(s, pt, 7., ink);
                    polygon.push(pt);
                    Hit::Dot(pt)
                }
                Funnel => {
                    let step = h / n as f32;
                    let y = step * i as f32;
                    let half = fraction * w * 0.48;
                    let next = data
                        .get(i + 1)
                        .map_or(half, |p| (p.value.max(0.) / max) as f32 * w * 0.48);
                    s = s.fill(
                        vec![
                            [w / 2. - half, y],
                            [w / 2. + half, y],
                            [w / 2. + next, y + step - 1.],
                            [w / 2. - next, y + step - 1.],
                        ],
                        ink,
                    );
                    Hit::Rect([0., y, w, step])
                }
                _ => {
                    let (rect, c) = if self.kind == Heatmap {
                        let cols = ((n as f32 * w / h).sqrt().round() as usize).clamp(1, n);
                        let (dx, dy) = (w / cols as f32, h / n.div_ceil(cols) as f32);
                        let f = if max > min {
                            ((d.value - min) / (max - min)) as f32
                        } else {
                            0.8
                        };
                        (
                            [dx * (i % cols) as f32, dy * (i / cols) as f32, dx, dy],
                            self.ink(idx, self.accent.alpha(0.18 + 0.82 * f)),
                        )
                    } else {
                        (areas[i], ink)
                    };
                    let [x, y, width, height] = rect;
                    if width > 1. && height > 1. {
                        s = s.rounded_rect([x, y, width - 1., height - 1.], 3., c)
                    }
                    Hit::Rect(rect)
                }
            };
            p.hits.0.push((idx, hit));
        }
        if polygon.len() >= 3 {
            s = s.fill(polygon.clone(), self.accent.alpha(0.18));
            polygon.push(polygon[0]);
            s = s.stroke(polygon, 2., self.accent)
        }
        p.shape = s;
    }
}
