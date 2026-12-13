use crate::{Bind, label};
use rune::{DragPayload, El, col, row};
use rune_kit_core::{Button, Dock, DockEdge, DockLayout, Kit};

/// Pane contents stay in host state. Only the geometry and maximized ID are serialized.
pub struct Panels {
    key: String,
    pub layout: DockLayout<String>,
    initial: DockLayout<String>,
}
impl Panels {
    pub fn actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("dock.reset", move |s, _| (b.edit)(s).reset());
    }
    pub fn new(key: &str, mut layout: DockLayout<String>) -> Self {
        layout.sanitize();
        Self {
            key: key.into(),
            initial: layout.clone(),
            layout,
        }
    }
    pub fn split(key: &str, left: &str, right: &str) -> Self {
        let mut layout = DockLayout::single(left.to_owned());
        layout.dock_at_leaf(right.to_owned(), &left.to_owned(), DockEdge::Right, 0.5);
        Self::new(key, layout)
    }
    pub fn json(&self) -> Result<String, String> {
        serde_json::to_string(&self.layout).map_err(|e| e.to_string())
    }
    pub fn restore(&mut self, json: &str) -> Result<(), String> {
        let mut layout: DockLayout<String> =
            serde_json::from_str(json).map_err(|e| e.to_string())?;
        layout.sanitize();
        if layout.pane_count() != self.initial.pane_count()
            || layout.panes().iter().any(|p| !self.initial.contains(p))
        {
            return Err("Panel IDs do not match".into());
        }
        self.layout = layout;
        Ok(())
    }
    pub fn reset(&mut self) {
        self.layout = self.initial.clone();
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, pane: impl Fn(&str) -> El) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        Dock::new(&m.layout, |id| {
            let drag = id.clone();
            let focus = id.clone();
            let bar = row()
                .center_y()
                .gap(6.)
                .padding(9.)
                .fill(k.c.bg_deep)
                .child(
                    label(id, k)
                        .grow(1.)
                        .shrink()
                        .key(format!("{key}-drag-{id}"))
                        .help("Drag to dock")
                        .on_drag_payload(move |_: &S| Some(DragPayload::new(drag.clone()))),
                )
                .child(
                    Button::new(if m.layout.is_maximized(id) {
                        "Restore"
                    } else {
                        "Maximize"
                    })
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).layout.toggle_maximize(focus.clone());
                    })
                    .build(k)
                    .key(format!("{key}-maximize-{id}")),
                );
            col()
                .clip_soft(0.)
                .child(bar)
                .child(pane(id).grow(1.).min_h(0.))
        })
        .key(key)
        // Reserve the full hit target instead of covering the adjacent panes.
        .divider_width(6.)
        .handle_size(6.)
        .tab_stop(true)
        .pane_key(|id| format!("{key}-pane-{id}"))
        .on_pane_drop(move |s: &mut S, id, target, _| {
            let m = (b.edit)(s);
            if m.layout.contains(id) {
                m.layout.apply_drop(id.clone(), &target, 0.5);
            }
        })
        .on_ratio_change(move |s: &mut S, path, v| {
            (b.edit)(s).layout.set_ratio(&path, v);
        })
        .on_divider_double_press(move |s: &mut S, path| {
            (b.edit)(s).layout.reset_ratio(&path);
        })
        .build(k)
        .grow(1.)
        .min_h(0.)
    }
}
