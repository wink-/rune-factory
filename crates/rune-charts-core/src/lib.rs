#![forbid(unsafe_code)]
//! Renderer-independent data, navigation and peak-preserving reduction.
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Line,
    Area,
    #[default]
    Bar,
    Grouped,
    Stacked,
    Pie,
    Donut,
    Scatter,
    Bubble,
    Histogram,
    Heatmap,
    Treemap,
    Waterfall,
    Radar,
    Gauge,
    Candle,
    Volume,
    Funnel,
    Sparkline,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Datum {
    /// Source value for drill-through. A bin spans key through end inclusive.
    pub key: String,
    pub end: String,
    pub label: String,
    pub value: f64,
    pub other: f64,
    pub count: u64,
    pub open: f64,
    pub low: f64,
    pub high: f64,
}
impl Datum {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        let key = key.into();
        Self {
            label: key.clone(),
            key,
            value,
            count: 1,
            ..Self::default()
        }
    }
    pub fn valid(&self) -> bool {
        [self.value, self.other, self.low, self.open, self.high]
            .iter()
            .all(|n| n.is_finite())
    }
}
#[derive(Clone, Debug, Default)]
pub struct Viewport {
    pub start: usize,
    pub span: usize,
    pub focus: Option<usize>,
    pub brush: Option<usize>,
}
impl Viewport {
    pub fn range(&self, len: usize) -> Range<usize> {
        let size = if self.span == 0 {
            len
        } else {
            self.span.min(len)
        };
        let start = self.start.min(len - size);
        start..start + size
    }
    pub fn set(&mut self, a: usize, b: usize, len: usize) {
        let first = a.min(b).min(len.saturating_sub(1));
        let last = a.max(b).min(len.saturating_sub(1));
        self.start = first;
        self.span = (last - first + 1).min(len);
        self.focus = (len > 0).then_some(first);
        self.brush = None;
    }
    pub fn zoom(&mut self, closer: bool, len: usize) {
        if len == 0 {
            return;
        }
        let range = self.range(len);
        let focus = self
            .focus
            .filter(|i| range.contains(i))
            .unwrap_or(range.start + range.len() / 2);
        let size = if closer {
            range.len().div_ceil(2).max(2)
        } else {
            range.len() * 2
        }
        .min(len);
        self.span = size;
        self.start = focus.saturating_sub(size / 2).min(len - size);
        self.focus = Some(focus);
    }
    pub fn pan(&mut self, right: bool, len: usize) {
        let range = self.range(len);
        let step = (range.len() / 3).max(1);
        self.start = if right {
            (range.start + step).min(len - range.len())
        } else {
            range.start.saturating_sub(step)
        };
        self.focus = None;
    }
    pub fn step(&mut self, next: bool, len: usize) {
        if len == 0 {
            return;
        }
        let range = self.range(len);
        self.focus = Some(match self.focus.filter(|i| range.contains(i)) {
            Some(i) if next && i + 1 < range.end => i + 1,
            Some(i) if !next && i > range.start => i - 1,
            _ if next => range.start,
            _ => range.end - 1,
        })
    }
}

/// Keep the first, last and both extrema of each pixel bucket in source order.
/// Non-finite samples are gaps. The optional gap marker breaks the line.
pub fn envelope(values: &[f64], pixels: usize) -> Vec<usize> {
    envelope_by(values, pixels, |v| *v)
}
/// Reduce structured samples without allocating a second copy of the series.
pub fn envelope_by<T>(values: &[T], pixels: usize, value: impl Fn(&T) -> f64) -> Vec<usize> {
    if pixels == 0 || values.is_empty() {
        return Vec::new();
    }
    let stride = values.len().div_ceil(pixels);
    let mut indices = Vec::with_capacity(values.len().min(pixels.saturating_mul(5)));
    for (b, slice) in values.chunks(stride).enumerate() {
        let mut min = 0;
        let mut max = 0;
        let mut gap = None;
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for (i, sample) in slice.iter().enumerate() {
            let v = value(sample);
            if !v.is_finite() {
                gap = Some(i);
                continue;
            }
            if v < low {
                low = v;
                min = i
            }
            if v > high {
                high = v;
                max = i
            }
        }
        let mut ordered = [0, min, max, gap.unwrap_or(0), slice.len() - 1];
        ordered.sort_unstable();
        for i in ordered {
            let id = b * stride + i;
            if indices.last() != Some(&id) {
                indices.push(id)
            }
        }
    }
    indices
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extreme_buckets_and_gaps_survive() {
        let mut data = vec![1.; 1_000_000];
        data[1254] = 50.;
        data[1253] = -8.;
        data[1256] = f64::NAN;
        let out = envelope(&data, 860);
        assert!(out.len() <= 4300 && out.windows(2).all(|p| p[0] < p[1]));
        for i in [0, 1253, 1254, 1256, 999999] {
            assert!(out.contains(&i))
        }
        assert!(envelope(&data, 0).is_empty());
        assert_eq!(envelope(&[42.], 999), vec![0]);
    }
    #[test]
    fn focus_and_zoom_stay_in_range() {
        let mut v = Viewport::default();
        v.set(10, 4, 11);
        assert_eq!(v.range(11), 4..11);
        v.pan(true, 11);
        assert_eq!(v.start, 4);
        v.zoom(true, 11);
        assert_eq!(v.range(11).len(), 4);
        v.step(false, 11);
        assert!(v.range(11).contains(&v.focus.unwrap()));
        v.step(true, 2);
        assert!(v.focus.unwrap() < 2);
        assert_eq!(v.range(0), 0..0);
    }
}
