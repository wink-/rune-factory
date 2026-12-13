#![forbid(unsafe_code)]
use charts::{Datum, Gesture, Kind, Viewport, shortcuts::Spec};
pub use rune_charts as charts;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
mod view;
pub use view::view;

pub const COMMANDS: &[Spec] = &[
    Spec::new("chart.toggle", "Show or hide dashboard", "mod+shift+d"),
    Spec::new("chart.next", "Next chart point", "alt+right"),
    Spec::new("chart.prev", "Previous chart point", "alt+left"),
    Spec::new("chart.select", "Filter by chart point", "alt+enter"),
    Spec::new("chart.switch", "Switch active chart", "alt+down"),
    Spec::new("chart.configure", "Configure active chart", ""),
    Spec::new("chart.in", "Zoom in on chart", ""),
    Spec::new("chart.out", "Zoom out of chart", ""),
    Spec::new("chart.left", "Pan chart left", ""),
    Spec::new("chart.right", "Pan chart right", ""),
    Spec::new("chart.fit", "Reset chart zoom", ""),
    Spec::new("chart.range", "Filter by visible chart range", ""),
];
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Panel {
    pub kind: Kind,
    pub title: String,
    pub axis: String,
    pub measure: String,
    pub second: String,
    pub operation: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Layout {
    pub visible: bool,
    pub split: f32,
    pub height: f32,
    pub panels: [Panel; 2],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            visible: false,
            split: 0.56,
            height: 238.,
            panels: Default::default(),
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Series {
    pub points: Vec<Datum>,
    pub unit: String,
    pub second_unit: String,
    pub note: String,
    pub legend: String,
    pub selected: Vec<usize>,
    pub ticker: String,
    pub error: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Data {
    pub plots: [Series; 2],
    pub sparks: BTreeMap<String, Vec<f64>>,
    pub revision: i64,
    pub generation: u32,
}
#[derive(Default)]
pub struct Dashboard {
    pub layout: Layout,
    pub active: usize,
    pub views: [Viewport; 2],
    pub data: Data,
}
#[derive(Clone, Copy)]
pub enum Action {
    Input(usize, Gesture),
    Command(usize, &'static str),
    Split(f32),
    Height(f32),
}
impl Dashboard {
    pub fn restore(&mut self, mut layout: Layout) {
        layout.height = layout.height.clamp(184., 460.);
        layout.split = layout.split.clamp(0.32, 0.68);
        if self.layout.panels != layout.panels || !layout.visible {
            self.views = Default::default();
            self.data = Default::default();
        }
        self.layout = layout
    }
    pub fn replace(&mut self, data: Data) {
        for (i, plot) in data.plots.iter().enumerate() {
            let old = &self.data.plots[i];
            if old.ticker != plot.ticker
                || !old
                    .points
                    .iter()
                    .map(|d| &d.key)
                    .eq(plot.points.iter().map(|d| &d.key))
            {
                self.views[i] = Viewport::default();
            }
        }
        self.data = data;
    }
    pub fn state(&self) -> Value {
        let panels:Vec<_>=self.data.plots.iter().enumerate().map(|(i,s)|{
            let v=&self.views[i];let r=v.range(s.points.len());
            json!({"n":s.points.len(),"first":r.start,"end":r.end,"focus":v.focus,"brush":v.brush,"selected":s.selected,"ticker":s.ticker,"error":s.error})
        }).collect();
        json!({"active":self.active,"revision":self.data.revision,"generation":self.data.generation,"panels":panels,"sparks":self.data.sparks.len()})
    }
    pub fn handle(&mut self, action: Action) -> Option<Value> {
        let (i, id) = match action {
            Action::Height(v) => {
                self.layout.height = v.clamp(184., 460.);
                return None;
            }
            Action::Split(v) => {
                self.layout.split = v.clamp(0.32, 0.68);
                return None;
            }
            Action::Command(i, id) => (i.min(1), id),
            Action::Input(i, g) => {
                let i = i.min(1);
                let len = self.data.plots[i].points.len();
                let v = &mut self.views[i];
                match g {
                    Gesture::Cancel => {
                        v.brush = None;
                        return None;
                    }
                    Gesture::Hover(idx) => {
                        if let Some(n) = idx.filter(|&n| n < len) {
                            v.focus = Some(n);
                            self.active = i
                        }
                        return None;
                    }
                    Gesture::Start(n) => {
                        self.active = i;
                        v.focus = Some(n);
                        v.brush = Some(n);
                        return None;
                    }
                    Gesture::Sweep(n) => {
                        if v.brush.is_some() {
                            v.focus = Some(n)
                        }
                        return None;
                    }
                    Gesture::Finish(n) => {
                        let start = v.brush.take()?;
                        if start != n {
                            v.set(start, n, len);
                            return None;
                        }
                        v.focus = Some(n);
                        (i, "select")
                    }
                }
            }
        };
        self.active = i;
        let len = self.data.plots[i].points.len();
        let v = &mut self.views[i];
        match id {
            "toggle" => {
                self.layout.visible = !self.layout.visible;
                if !self.layout.visible {
                    self.data = Data::default()
                }
            }
            "configure" => return Some(json!({"type":"configure","panel":i})),
            "switch" => self.active = 1 - i,
            "next" | "prev" => v.step(id == "next", len),
            "in" | "out" => v.zoom(id == "in", len),
            "left" | "right" => v.pan(id == "right", len),
            "fit" => *v = Viewport::default(),
            "select" | "range" if len > 0 => {
                let r = v.range(len);
                let point = v.focus.filter(|q| r.contains(q)).unwrap_or(r.start);
                let (start, end) = if id == "range" {
                    (r.start, r.end - 1)
                } else {
                    (point, point)
                };
                return Some(
                    json!({"type":"filter","panel":i,"start":start,"end":end,"generation":self.data.generation}),
                );
            }
            _ => {}
        }
        None
    }
}
