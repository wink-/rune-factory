use super::*;

pub(super) fn grid_lines(width: f32, height: f32, grid: Color) -> Shape {
    let mut shape = Shape::new();
    for band in 0..=4 {
        let y = 2. + (height - 4.) * band as f32 / 4.;
        shape = shape.line([0., y], [width, y], 1., LineCap::Butt, grid);
    }
    shape
}

impl Chart<'_> {
    pub(super) fn series(&self, p: &mut Painting, data: &[Datum], offset: usize) {
        let (w, h) = (p.w, p.h);
        let len = data.len();
        let indices = if len > (4. * w) as usize {
            envelope_by(data, w.ceil() as usize, |d| d.value)
        } else {
            (0..len).collect()
        };
        let (mut lo, mut hi) = indices
            .iter()
            .map(|&n| data[n].value)
            .filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
        if !lo.is_finite() {
            return;
        }
        if lo == hi {
            // Leave enough headroom for distinct labels when a feed has only one value.
            let margin = (lo.abs() * 0.05).max(1.);
            lo -= margin;
            hi += margin;
        }
        let mut shape = if self.kind == Kind::Sparkline {
            Shape::new()
        } else {
            p.bounds = Some((lo, hi));
            grid_lines(w, h, self.grid)
        };
        let step = w / len as f32;
        let y = |v: f64| 2. + (h - 4.) * (1. - ((v - lo) / (hi - lo)) as f32);
        let xy = |n: usize| [(n as f32 + 0.5) * step, y(data[n].value)];
        if lo < 0. && hi > 0. {
            shape = shape.line(
                [0., y(0.)],
                [w, y(0.)],
                1.2,
                LineCap::Butt,
                self.accent.alpha(0.45),
            );
        }
        if let (Some(a), Some(b)) = (self.viewport.brush, self.viewport.focus) {
            let start = a.min(b).saturating_sub(offset).min(len);
            let end = a.max(b).saturating_add(1).saturating_sub(offset).min(len);
            shape = shape.rect(
                [start as f32 * step, 0., (end - start) as f32 * step, h],
                self.accent.alpha(0.14),
            );
        }
        for run in indices
            .split(|&i| !data[i].value.is_finite())
            .filter(|r| !r.is_empty())
        {
            let path: Vec<_> = run.iter().copied().map(xy).collect();
            if self.kind == Kind::Area {
                for pair in path.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    shape =
                        shape.fill_crisp(vec![a, b, [b[0], h], [a[0], h]], self.accent.alpha(0.19));
                }
            }
            if len < 18 || path.len() == 1 {
                for &point in &path {
                    shape = dot(shape, point, 5., self.accent);
                }
            }
            if path.len() > 1 {
                shape = shape.stroke(path, 2.2, self.accent);
            }
        }
        // Mark the exact original sample even when it fell between retained extrema.
        for idx in self.selected.iter().copied().chain(self.viewport.focus) {
            if (offset..offset + len).contains(&idx) && data[idx - offset].value.is_finite() {
                let pt = xy(idx - offset);
                let c = self.ink(idx, self.accent);
                shape = shape.line([pt[0], 0.], [pt[0], h], 1., LineCap::Butt, c.alpha(0.65));
                shape = dot(shape, pt, 9., c);
            }
        }
        p.hits.0.push((
            offset,
            Hit::Samples {
                width: w,
                height: h,
                len,
            },
        ));
        p.shape = shape;
    }
}
