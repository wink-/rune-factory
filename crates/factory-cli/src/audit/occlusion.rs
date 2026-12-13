//! Conservative cross-panel checks on Rune's flat, parent-first element dump.
//! Paint order is inferred, so report evidence rather than asserting hit-test failure.
use super::{
    Report,
    checks::{Rect, inside, rect},
    contrast::rgba,
};
use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct BoxInfo<'a> {
    key: &'a str,
    path: &'a str,
    bounds: Rect,
    order: usize,
}

#[derive(Clone, Default)]
struct Context<'a> {
    panel: Option<BoxInfo<'a>>,
    scroll: Option<&'a str>,
    viewport: Option<Rect>,
    ignore: bool,
    translucent: bool,
    uncertain: bool,
}

fn center_inside(box_: Rect, point: [f64; 2]) -> bool {
    (0..2).all(|i| point[i] >= box_[i] && point[i] < box_[i] + box_[i + 2])
}

fn intersection(a: Rect, b: Rect) -> Rect {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    [
        x,
        y,
        (a[0] + a[2]).min(b[0] + b[2]) - x,
        (a[1] + a[3]).min(b[1] + b[3]) - y,
    ]
}

#[derive(Default)]
pub(super) struct Layers<'a> {
    contexts: BTreeMap<&'a str, Context<'a>>,
    panels: Vec<(BoxInfo<'a>, Context<'a>)>,
    controls: Vec<(BoxInfo<'a>, Context<'a>)>,
}

impl<'a> Layers<'a> {
    pub fn push(&mut self, e: &'a Value, order: usize, bounds: Rect, control: bool, scroll: bool) {
        let Some(path) = e["path"].as_str() else {
            return;
        };
        let parent = path.rsplit_once('/').map(|(p, _)| p);
        let mut cx = parent
            .and_then(|p| self.contexts.get(p))
            .cloned()
            .unwrap_or_default();
        cx.ignore |= matches!(
            e["role"].as_str(),
            Some("dialog" | "alert-dialog" | "tooltip" | "menu" | "popup" | "popover")
        ) || ["overlay", "floating", "portal", "anchored", "absolute"]
            .iter()
            .any(|s| e[*s] == true);
        cx.translucent |= ["opacity", "layerOpacity"]
            .iter()
            .any(|s| e[*s].as_f64().is_some_and(|v| v < 1.0));
        cx.uncertain |= ["clip", "clipX", "clipY", "clipSoft"]
            .iter()
            .any(|s| e[*s] == true)
            || e["zIndex"].as_i64().is_some_and(|z| z != 0);
        let key = e["key"].as_str().unwrap_or(path);
        let node = BoxInfo {
            key,
            path,
            bounds,
            order,
        };
        if scroll || e["role"] == "scroll-view" {
            cx.scroll = Some(path);
            cx.viewport = Some(
                cx.viewport
                    .map_or(bounds, |clip| intersection(clip, bounds)),
            );
        }
        if !cx.ignore {
            if control {
                self.controls.push((node, cx.clone()));
            } else if !cx.translucent
                && e["text"].is_null()
                && e["image"].is_null()
                && e["gradient"].is_null()
                && rgba(&e["fill"]).is_some_and(|c| c[3] == 1.)
            {
                self.panels.push((node, cx.clone()));
                cx.panel = Some(node);
            }
        }
        self.contexts.insert(path, cx);
    }

    pub fn check(&self, view: [f64; 2], r: &mut Report) {
        for (control, cx) in &self.controls {
            let [x, y, w, h] = control.bounds;
            let point = [x + w / 2., y + h / 2.];
            if !center_inside([0., 0., view[0], view[1]], point)
                || cx.viewport.is_some_and(|clip| !center_inside(clip, point))
            {
                continue;
            }
            // Prefer the visible card. A transparent group can own controls, too.
            let Some((parent, _)) = control.path.rsplit_once('/') else {
                continue;
            };
            let start = self
                .panels
                .partition_point(|(p, _)| p.order <= control.order);
            for (other, layer) in &self.panels[start..] {
                let owner = cx
                    .panel
                    .filter(|p| !inside(other.path, p.path))
                    .map_or(parent, |p| p.path);
                if inside(other.path, control.path)
                    || layer.scroll != cx.scroll
                    || inside(other.path, owner)
                    || inside(owner, other.path)
                    || !center_inside(other.bounds, point)
                {
                    continue;
                }
                let area = intersection(control.bounds, other.bounds);
                let confidence =
                    if layer.uncertain || cx.uncertain || area[2] * area[3] < w * h - 0.01 {
                        "low"
                    } else {
                        "likely"
                    };
                let label = cx
                    .panel
                    .filter(|p| p.path == owner)
                    .map_or_else(|| owner.rsplit('/').next().unwrap_or(owner), |p| p.key);
                r.issue(
                    "possible_occlusion",
                    control.key,
                    json!({"owner":label,"other":other.key,
                    "intersection":area,"confidence":confidence}),
                );
                break;
            }
        }
    }
}

// Import only known overflow diagnostics. Never echo arbitrary warnings or text.
pub(super) fn upstream(tree: &Value, r: &mut Report) -> Result<()> {
    let Some(warnings) = tree["warnings"].as_array() else {
        return Ok(());
    };
    let by_path: BTreeMap<_, _> = tree["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e["path"].as_str()?, e)))
        .collect();
    for warning in warnings.iter().filter_map(Value::as_str) {
        let Some(rest) = warning.strip_prefix("overflow: ") else {
            continue;
        };
        let Some((subject, kind)) = [
            "past its parent",
            "unwrapped text past its box",
            "unbreakable word past its box",
        ]
        .iter()
        .find_map(|suffix| Some((rest.strip_suffix(suffix)?.trim_end(), suffix))) else {
            continue;
        };
        let Some((path, pt)) = subject.rsplit_once(' ') else {
            continue;
        };
        let Some(distance) = pt
            .strip_suffix("pt")
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && *x > 0.)
        else {
            continue;
        };
        let Some(e) = by_path.get(path) else { continue };
        let key = e["key"].as_str().unwrap_or(path);
        r.issue(
            "rune_overflow",
            key,
            json!({"reason":kind,"overflow_pt":distance,"rect":rect(&e["rect"])?}),
        );
    }
    Ok(())
}
