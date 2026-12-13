use crate::{Bind, muted};
use rune::{El, col, row};
use rune_kit_core::{
    Button, ClipTone, Kit, Timeline, TimelineClip, TimelineDragTransaction, TimelineState,
    TimelineTrack,
};
use std::collections::HashMap;

/// Each day is one integer frame. Finish times are exclusive.
#[derive(Clone, Debug)]
pub struct Task {
    pub id: &'static str,
    pub name: &'static str,
    pub owner: &'static str,
    pub start: i64,
    pub days: i64,
    pub after: Option<&'static str>,
}
pub struct Plan {
    key: String,
    timeline: TimelineState,
    tasks: Vec<Task>,
    history: Vec<Vec<Task>>,
    message: String,
}
impl Plan {
    pub fn new(key: &str, tasks: Vec<Task>) -> Result<Self, String> {
        Self::validate(&tasks)?;
        let mut plan = Self {
            key: key.into(),
            tasks,
            timeline: TimelineState::new(),
            history: vec![],
            message: String::new(),
        };
        plan.rebuild(27.);
        Ok(plan)
    }
    fn validate(tasks: &[Task]) -> Result<(), String> {
        let mut ends = HashMap::new();
        for t in tasks {
            let end = t
                .start
                .checked_add(t.days)
                .ok_or("Task outside date range")?;
            if t.id.is_empty() || t.days < 1 || t.start < 0 || ends.insert(t.id, end).is_some() {
                return Err("Check task IDs, start days and durations".into());
            }
        }
        for t in tasks {
            if let Some(parent) = t.after
                && ends.get(parent).is_none_or(|&end| end > t.start)
            {
                return Err(format!("{} needs its predecessor to finish first", t.name));
            }
        }
        Ok(())
    }
    fn rebuild(&mut self, scale: f64) {
        let mut timeline = TimelineState::new().with_fps(1.);
        timeline.set_zoom_limits(4., 100.);
        timeline.set_px_per_frame(scale);
        for (i, t) in self.tasks.iter().enumerate() {
            let tone = [
                ClipTone::Info,
                ClipTone::Accent,
                ClipTone::Success,
                ClipTone::Warning,
            ][i % 4];
            timeline.add_track(
                TimelineTrack::new(t.id, format!("{} / {}", t.name, t.owner)).height(60.),
            );
            timeline.add_clip(
                TimelineClip::new(t.id, t.id, t.start, t.days)
                    .label(t.name)
                    .tone(tone),
            );
        }
        self.timeline = timeline;
    }
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }
    pub fn zoom(&self) -> f64 {
        self.timeline.px_per_frame()
    }
    pub fn undo(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.tasks = prev;
            self.rebuild(self.zoom());
            self.message.clear();
        }
    }
    fn scale_by(&mut self, factor: f64) {
        self.timeline.set_px_per_frame(self.zoom() * factor);
    }
    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("timeline.in", move |s, _| (b.edit)(s).scale_by(1.25));
        a.on("timeline.out", move |s, _| (b.edit)(s).scale_by(0.8));
        if !(b.get)(s).history.is_empty() {
            a.on("timeline.undo", move |s, _| (b.edit)(s).undo());
        }
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, size: [f32; 2]) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let mut controls = row().gap(7.).center_y();
        for (title, amount, id) in [("Zoom out", 0.8, "out"), ("Zoom in", 1.25, "in")] {
            controls = controls.child(
                Button::new(title)
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).scale_by(amount);
                    })
                    .build(k)
                    .key(format!("{key}-{id}")),
            );
        }
        controls = controls.child(
            Button::new("Undo")
                .disabled(m.history.is_empty())
                .on_press(move |s: &mut S| (b.edit)(s).undo())
                .build(k)
                .key(format!("{key}-undo")),
        );
        let baseline = m.tasks.clone();
        let timeline = Timeline::new(move |s: &mut S| &mut (b.edit)(s).timeline)
            .key(key)
            .label("Project schedule in days")
            .show_timecode(false)
            .header_width(168.)
            .validator(move |preview| {
                let mut tasks = baseline.clone();
                for d in std::iter::once(&preview.primary_diff).chain(&preview.ripple_diffs) {
                    if d.before_track_id != d.after_track_id {
                        return Err("Tasks stay in their assigned lane".into());
                    }
                    if let Some(t) = tasks.iter_mut().find(|t| t.id == d.clip_id.as_str()) {
                        t.start = d.after_start;
                        t.days = d.after_duration;
                    }
                }
                Self::validate(&tasks)
            })
            .on_transaction(move |s, event, _| {
                let m = (b.edit)(s);
                match event {
                    TimelineDragTransaction::Commit { diffs, .. } => {
                        m.history.push(m.tasks.clone());
                        for d in diffs {
                            if let Some(t) = m.tasks.iter_mut().find(|t| t.id == d.clip_id.as_str())
                            {
                                t.start = d.after_start;
                                t.days = d.after_duration;
                            }
                        }
                        m.message = "Schedule updated".into();
                    }
                    TimelineDragTransaction::Reject { .. } => {
                        m.message = "Change rejected. Check the lane and dependencies.".into()
                    }
                    _ => {}
                }
            })
            .build(&m.timeline, [size[0], (size[1] - 84.).max(100.)], k);
        let days = m.tasks.iter().map(|t| t.start + t.days).max().unwrap_or(0);
        col().gap(12.).child(controls).child(timeline).child(muted(
            if m.message.is_empty() {
                format!("{days} days   ·   1f = 1 day   ·   Drag a task or trim its ends")
            } else {
                m.message.clone()
            },
            k,
        ))
    }
}
