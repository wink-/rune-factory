//! Estimate contrast for text on known solid fills in declared sRGB.
//! Skip content whose backdrop or compositing cannot be reconstructed.
use super::Report;
use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;
type Rgba = [f64; 4];
pub(super) fn rgba(v: &Value) -> Option<Rgba> {
    let s = v.as_str()?.strip_prefix('#')?;
    if !matches!(s.len(), 6 | 8) || !s.is_ascii() {
        return None;
    }
    let mut c = [1.; 4];
    for (i, channel) in c.iter_mut().enumerate().take(s.len() / 2) {
        *channel = f64::from(u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?) / 255.;
    }
    Some(c)
}
fn over(f: Rgba, b: Option<Rgba>) -> Option<Rgba> {
    if f[3] >= 1. {
        return Some(f);
    }
    let mut out = b?;
    for i in 0..3 {
        out[i] = f[i] * f[3] + out[i] * (1. - f[3])
    }
    Some(out)
}
fn luminance(c: Rgba) -> f64 {
    [0.2126, 0.7152, 0.0722]
        .into_iter()
        .zip(c)
        .map(|(w, v)| {
            w * if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055_f64).powf(2.4)
            }
        })
        .sum()
}
fn ratio(a: Rgba, b: Rgba) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
fn threshold(t: &Value) -> f64 {
    let size = t["size"].as_f64().unwrap_or_default();
    let bold = t["weight"].as_f64().unwrap_or_default() >= 700.;
    if size >= 24. || (bold && size >= 14. * 4. / 3.) {
        3.
    } else {
        4.5
    }
}
pub fn run(tree: &Value, r: &mut Report) -> Result<()> {
    let mut fills: BTreeMap<&str, Option<Rgba>> = BTreeMap::new();
    let mut labels: BTreeMap<&str, String> = BTreeMap::new();
    let mut skipped = std::collections::BTreeSet::new();
    let elements = tree["elements"].as_array().ok_or("missing elements")?;
    if elements.is_empty() {
        return Err("no elements to analyze".into());
    }
    for (i, e) in elements.iter().enumerate() {
        let path = e["path"].as_str();
        let parent = path.and_then(|p| p.rsplit_once('/').map(|s| s.0));
        // Anchor unkeyed text to its nearest keyed parent so moving a whole
        // control into a stack does not count as a new contrast problem.
        if let Some(p) = path {
            let label = if let Some(k) = e["key"].as_str() {
                k.to_owned()
            } else if let Some((owner, child)) = p.rsplit_once('/')
                && let Some(base) = labels.get(owner)
            {
                format!("{base}/{child}")
            } else {
                p.to_owned()
            };
            labels.insert(p, label);
        }
        if parent.is_some_and(|p| skipped.contains(p))
            || ["opacity", "layerOpacity"]
                .iter()
                .any(|s| e[*s].as_f64().is_some_and(|v| v < 1.))
            || ["gradient", "image"].iter().any(|s| !e[*s].is_null())
            || ["disabled", "inert", "hidden"]
                .iter()
                .any(|s| e[*s] == true)
        {
            if let Some(p) = path {
                skipped.insert(p);
            }
            if e["text"].is_string() {
                r.count("contrast_skipped")
            }
            continue;
        }
        let behind = parent.and_then(|p| fills.get(p).copied().flatten());
        let bg = if e["fill"].is_null() {
            behind
        } else {
            rgba(&e["fill"]).and_then(|c| over(c, behind))
        };
        if let Some(p) = path {
            fills.insert(p, bg);
        }
        if e["text"].as_str().is_none_or(|t| t.trim().is_empty()) {
            continue;
        }
        let Some((bg, ink)) = bg.zip(rgba(&e["color"])) else {
            r.count("contrast_skipped");
            continue;
        };
        if ink[3] <= 0. {
            r.count("contrast_skipped");
            continue;
        }
        let contrast = ratio(bg, over(ink, Some(bg)).unwrap());
        let minimum = threshold(&e["textStyle"]);
        r.count("contrast_checked");
        if contrast < minimum {
            let fallback = format!("element/{i}");
            let key = e["key"]
                .as_str()
                .or_else(|| path.and_then(|p| labels.get(p).map(String::as_str)))
                .unwrap_or(&fallback);
            r.issue(
                "low_contrast",
                key,
                json!({"ratio":(contrast*1000.).round()/1000.,"minimum":minimum}),
            );
        }
    }
    Ok(())
}
