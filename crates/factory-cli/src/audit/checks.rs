use super::Report;
use crate::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Rect = [f64; 4];
pub(super) fn rect(v: &Value) -> Result<Rect> {
    let r: Rect =
        serde_json::from_value(v.clone()).map_err(|_| "expected numeric [x,y,width,height]")?;
    if r[2] < 0. || r[3] < 0. {
        return Err("negative bounds".into());
    }
    Ok(r)
}
fn tokens<'a>(node: &'a Value, key: &str) -> Vec<&'a str> {
    node[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}
fn disabled(n: &Value) -> bool {
    n["disabled"] == true
        || n["inert"] == true
        || n["hidden"] == true
        || n["a11yHidden"] == true
        || tokens(n, "states")
            .iter()
            .any(|s| matches!(*s, "disabled" | "hidden" | "inert"))
}
fn interactive(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "switch"
            | "radio-button"
            | "check-box"
            | "checkbox"
            | "radio"
            | "tab"
            | "text-input"
            | "textbox"
            | "combo-box"
            | "link"
            | "slider"
            | "spin-button"
            | "menu-item"
            | "toggle-button"
            | "search-input"
            | "multiline-text-input"
            | "list-box"
    )
}
fn usable_name(node: &Value) -> bool {
    node["name"].as_str().is_some_and(|s| !s.trim().is_empty())
}
fn id(n: &Value, fallback: &str) -> String {
    n["key"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or(n["path"].as_str())
        .unwrap_or(fallback)
        .into()
}

#[derive(Default)]
struct Access {
    state_names: BTreeMap<String, Vec<String>>,
    enabled: BTreeSet<String>,
    passive: BTreeMap<String, Vec<Rect>>,
    disabled: BTreeSet<String>,
    scroll: BTreeMap<String, (bool, bool)>,
    controls: BTreeMap<String, Rect>,
}
impl Access {
    fn visit(
        &mut self,
        n: &Value,
        path: &str,
        scope: &str,
        r: &mut Report,
        check: bool,
    ) -> Result<()> {
        if !n.is_object() {
            return Err("malformed accessibility node".into());
        }
        let key = id(n, path);
        if disabled(n) || self.disabled.contains(&key) {
            self.disabled.insert(key);
            return Ok(());
        }
        let actions = tokens(n, "actions");
        let states = tokens(n, "states");
        let role = n["role"].as_str().unwrap_or("");
        let scope = if usable_name(n)
            && matches!(
                role,
                "group" | "radio-group" | "form" | "region" | "list-item" | "row"
            ) {
            path
        } else {
            scope
        };
        let has = |a: &str| actions.contains(&a);
        let horizontal = has("scroll-left") || has("scroll-right");
        let vertical = has("scroll-up") || has("scroll-down");
        if horizontal || vertical || role == "scroll-view" {
            self.scroll
                .insert(key.clone(), (horizontal, vertical || !horizontal));
        }
        let actionable = interactive(role) || has("click") || has("set-value");
        if actionable {
            self.enabled.insert(key.clone());
            if let Some(bounds) = n.get("bounds") {
                self.controls.insert(key.clone(), rect(bounds)?);
            }
            r.count("interactive");
            if check {
                let named = usable_name(n);
                if matches!(
                    role,
                    "button"
                        | "switch"
                        | "toggle-button"
                        | "check-box"
                        | "checkbox"
                        | "radio-button"
                        | "radio"
                ) && n["name"].as_str().is_some_and(|s| {
                    matches!(
                        s.trim().to_ascii_lowercase().as_str(),
                        "on" | "off"
                            | "true"
                            | "false"
                            | "enabled"
                            | "disabled"
                            | "checked"
                            | "unchecked"
                    )
                }) {
                    self.state_names
                        .entry(scope.to_owned())
                        .or_default()
                        .push(key.clone());
                }
                if !named {
                    r.issue("missing_name", &key, json!({"role":role}))
                }
                if !has("focus") {
                    r.issue("missing_focus", &key, json!({"role":role}))
                }
                if matches!(
                    role,
                    "" | "unknown" | "group" | "generic-container" | "generic"
                ) {
                    r.issue("missing_role", &key, json!({}));
                }
                if matches!(role, "switch" | "check-box" | "radio-button")
                    && !states.iter().any(|s| {
                        matches!(
                            *s,
                            "checked" | "unchecked" | "mixed" | "selected" | "unselected"
                        )
                    })
                    && n.get("checked").is_none()
                {
                    r.issue("missing_state", &key, json!({"role":role}))
                }
                let safe_actions: Vec<_> = actions
                    .iter()
                    .filter(|a| {
                        matches!(
                            **a,
                            "click"
                                | "focus"
                                | "set-value"
                                | "increment"
                                | "decrement"
                                | "scroll-into-view"
                                | "blur"
                        )
                    })
                    .collect();
                let safe_states: Vec<_> = states
                    .iter()
                    .filter(|a| {
                        matches!(
                            **a,
                            "checked"
                                | "unchecked"
                                | "mixed"
                                | "selected"
                                | "unselected"
                                | "focused"
                                | "expanded"
                                | "collapsed"
                        )
                    })
                    .collect();
                r.controls.push(json!({"key":key,"role":role,"named":named,"actions":safe_actions,"states":safe_states,"bounds":self.controls.get(&key)}));
            }
        }
        if !actionable
            && n["key"].is_string()
            && let Some(bounds) = n.get("bounds")
        {
            self.passive.entry(key).or_default().push(rect(bounds)?);
        }
        if let Some(children) = n.get("children") {
            for (i, c) in children
                .as_array()
                .ok_or("invalid accessibility children")?
                .iter()
                .enumerate()
            {
                self.visit(c, &format!("{path}/{i}"), scope, r, check)?
            }
        }
        Ok(())
    }
}

pub(super) fn inside(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|s| s.starts_with('/'))
}
fn overflow(r: Rect, view: [f64; 2]) -> (bool, bool) {
    (
        r[0] < -1.5 || r[0] + r[2] > view[0] + 1.5,
        r[1] < -1.5 || r[1] + r[3] > view[1] + 1.5,
    )
}
fn overlap(a: Rect, b: Rect) -> bool {
    (0..2)
        .all(|axis| (a[axis] + a[axis + 2]).min(b[axis] + b[axis + 2]) - a[axis].max(b[axis]) > 1.5)
}
fn viewport(tree: &Value) -> Result<[f64; 2]> {
    let v: [f64; 2] = serde_json::from_value(tree["viewport"].clone())
        .map_err(|_| "expected viewport [width,height]")?;
    if v.iter().any(|x| *x <= 0.) {
        return Err("invalid viewport".into());
    }
    Ok(v)
}
pub fn run(tree: &Value, r: &mut Report, check: bool, layout: bool) -> Result<()> {
    let mut access = Access::default();
    let elements = tree["elements"].as_array();
    let mut blocked = vec![];
    for e in elements.into_iter().flatten() {
        if disabled(e) || e["opacity"] == 0.0 || e["layerOpacity"] == 0.0 {
            if let Some(k) = e["key"].as_str() {
                access.disabled.insert(k.to_string());
            }
            if let Some(p) = e["path"].as_str() {
                blocked.push(p)
            }
        }
    }
    if let Some(a) = tree.get("accessibility") {
        if a["role"].as_str().is_none() && !a["children"].is_array() && a["actions"].is_null() {
            return Err("empty accessibility tree".into());
        }
        access.visit(a, "root", "root", r, check)?;
        for group in access.state_names.values().filter(|v| v.len() > 1) {
            for key in group {
                r.issue(
                    "ambiguous_state_name",
                    key,
                    json!({"severity":"low","controls_in_scope":group.len()}),
                );
            }
        }
    } else if check {
        return Err("missing accessibility tree".into());
    }
    if !layout && elements.is_none() {
        return Ok(());
    }
    let view = if layout { viewport(tree)? } else { [0., 0.] };
    let mut layers = super::occlusion::Layers::default();
    let mut siblings: BTreeMap<&str, Vec<(String, Rect)>> = BTreeMap::new();
    let mut scroll_paths = vec![];
    let mut seen = BTreeSet::new();
    let elements = elements.ok_or("missing elements")?;
    if layout && elements.is_empty() {
        return Err("no layout elements".into());
    }
    for (i, e) in elements.iter().enumerate() {
        let key = id(e, &format!("element/{i}"));
        let path = e["path"].as_str().unwrap_or(&key);
        if disabled(e) || access.disabled.contains(&key) || blocked.iter().any(|p| inside(path, p))
        {
            continue;
        }
        // Kit tables reuse the column key for the clickable header and each
        // passive cell. Only disambiguate on an actual bounds match.
        let passive = access.passive.get(&key).is_some_and(|rects| {
            rect(&e["rect"]).is_ok_and(|bounds| {
                rects.contains(&bounds) && access.controls.get(&key) != Some(&bounds)
            })
        });
        let active = access.enabled.contains(&key) && !passive;
        if check
            && !active
            && e["focusable"] == true
            && e["key"].is_string()
            && !matches!(
                e["role"].as_str(),
                Some("scroll-view" | "grid" | "list" | "tab-list" | "radio-group")
            )
        {
            r.issue("missing_semantics", &key, json!({}));
        }
        if !layout {
            continue;
        }
        let bounds = rect(&e["rect"])?;
        if bounds[2] <= 0. || bounds[3] <= 0. {
            if active {
                r.issue("unreachable", &key, json!({"rect":bounds}))
            }
            continue;
        }
        if let Some(axes) = access.scroll.get(&key) {
            scroll_paths.push((path.to_owned(), *axes))
        }
        let (h, v) = overflow(bounds, view);
        let in_scroll = |x: bool| {
            scroll_paths
                .iter()
                .any(|(p, (sx, sy))| (if x { *sx } else { *sy }) && path != p && inside(path, p))
        };
        if h && !in_scroll(true) {
            r.issue("horizontal_overflow", &key, json!({"rect":bounds}))
        }
        let control = active || interactive(e["role"].as_str().unwrap_or(""));
        if control
            && ((v && !in_scroll(false) && (bounds[1] >= view[1] || bounds[1] + bounds[3] <= 0.))
                || (h && !in_scroll(true) && (bounds[0] >= view[0] || bounds[0] + bounds[2] <= 0.)))
        {
            r.issue("unreachable", &key, json!({"rect":bounds}))
        }
        layers.push(e, i, bounds, control, access.scroll.contains_key(&key));
        if control {
            if !seen.insert(key.clone()) {
                r.issue("duplicate_control", &key, json!({}))
            }
            // Compare only directly related controls. Containers and floating layers overlap by design.
            if e["overlay"] != true && e["floating"] != true {
                let parent = e["path"]
                    .as_str()
                    .and_then(|p| p.rsplit_once('/'))
                    .map_or("", |p| p.0);
                let group = siblings.entry(parent).or_default();
                for (other, b) in group.iter() {
                    if overlap(bounds, *b) {
                        r.issue("possible_overlap", &key, json!({"other":other}))
                    }
                }
                group.push((key, bounds));
            }
        }
    }
    if layout {
        layers.check(view, r);
        super::occlusion::upstream(tree, r)?;
    }
    Ok(())
}
