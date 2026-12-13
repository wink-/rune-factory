//! Compare like-for-like evidence. A missing scene or changed viewport cannot resolve an issue.
use super::{analyze, paths, scene_result};
use crate::{Result, source};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

type Identity<'a> = (&'a str, &'a str, &'a str);

fn identity(f: &Value) -> Result<Identity<'_>> {
    Ok((
        f["kind"].as_str().ok_or("missing finding kind")?,
        f["key"].as_str().ok_or("missing finding key")?,
        f["details"]["other"].as_str().unwrap_or(""),
    ))
}

pub(super) fn groups(scenes: &BTreeMap<String, Value>) -> Result<Vec<Value>> {
    let mut index: BTreeMap<Identity<'_>, Vec<(&str, usize)>> = BTreeMap::new();
    for (scene, report) in scenes {
        for (i, f) in report["findings"]
            .as_array()
            .ok_or("missing findings")?
            .iter()
            .enumerate()
        {
            index.entry(identity(f)?).or_default().push((scene, i));
        }
    }
    let mut groups: Vec<_> = index
        .into_iter()
        .map(|((kind, key, other), hits)| {
            json!({
                "kind":kind,"key":key,"other":other,"count":hits.len(),"instances":hits
            })
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g["count"].as_u64().unwrap()));
    Ok(groups)
}

fn load(path: &Path, reports: bool) -> Result<BTreeMap<String, Value>> {
    if !reports {
        return paths(path, None)?
            .into_iter()
            .map(|(id, file)| {
                let tree = source::read(&file)?;
                let report = analyze(&tree, "all")?;
                Ok((id, scene_result(&tree, report)))
            })
            .collect();
    }
    let mut data = source::read(path)?;
    if data["mode"] != "all"
        || data["source"] != "saved-trees"
        || data["scenes"].as_object().is_none_or(|m| m.is_empty())
    {
        return Err("expected a complete rf audit all JSON report".into());
    }
    let scenes: BTreeMap<String, Value> = serde_json::from_value(data["scenes"].take())?;
    let mut instances = 0;
    for scene in scenes.values() {
        if !scene["counts"].is_object() || !scene["viewport"].is_array() {
            return Err("incomplete audit scene".into());
        }
        for f in scene["findings"].as_array().ok_or("missing findings")? {
            identity(f)?;
            instances += 1;
        }
    }
    if data["findings"] != instances {
        return Err("inconsistent audit finding count".into());
    }
    Ok(scenes)
}

pub(super) fn regroup(path: &Path, machine: bool) -> Result<()> {
    let scenes = load(path, true)?;
    let groups = groups(&scenes)?;
    let findings: usize = scenes
        .values()
        .map(|s| s["findings"].as_array().unwrap().len())
        .sum();
    if machine {
        println!("{}", json!({"findings":findings,"groups":groups}));
    } else {
        println!(
            "{findings} instances in {} groups (scene, finding index)",
            groups.len()
        );
        for group in groups {
            println!("{group}");
        }
    }
    Ok(())
}

fn counts(scene: &Value) -> Result<BTreeMap<Identity<'_>, usize>> {
    let mut counts = BTreeMap::new();
    for f in scene["findings"].as_array().ok_or("missing findings")? {
        *counts.entry(identity(f)?).or_default() += 1;
    }
    Ok(counts)
}

fn difference<'a>(
    a: &BTreeMap<Identity<'a>, usize>,
    b: &BTreeMap<Identity<'_>, usize>,
) -> Vec<Identity<'a>> {
    a.iter()
        .flat_map(|(key, count)| {
            std::iter::repeat_n(*key, count.saturating_sub(*b.get(key).unwrap_or(&0)))
        })
        .collect()
}

pub(super) fn run(a: &Path, b: &Path, machine: bool, reports: bool) -> Result<()> {
    let before = load(a, reports)?;
    let after = load(b, reports)?;
    let missing: Vec<_> = before.keys().filter(|k| !after.contains_key(*k)).collect();
    let extra: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    let mut pairs = BTreeMap::new();
    let mut regressions = 0;
    let mut resolved = 0;
    for (name, left) in &before {
        let Some(right) = after.get(name) else {
            continue;
        };
        let mismatched = ["viewport", "scale", "dark_system", "settle", "scene"]
            .iter()
            .any(|k| left[*k] != right[*k]);
        let (added, removed) = if mismatched {
            (vec![], vec![])
        } else {
            let (x, y) = (counts(left)?, counts(right)?);
            (difference(&y, &x), difference(&x, &y))
        };
        regressions += added.len() + usize::from(mismatched);
        resolved += removed.len();
        if !machine {
            println!(
                "{name}: {} new, {} resolved, capture mismatch {mismatched}",
                added.len(),
                removed.len()
            );
        }
        pairs.insert(name,json!({"before":left["counts"],"after":right["counts"],"new":added,"resolved":removed,"capture_mismatch":mismatched}));
    }
    let ok = !pairs.is_empty() && missing.is_empty() && extra.is_empty() && regressions == 0;
    if machine {
        println!(
            "{}",
            json!({"ok":ok,"scenes":pairs,"only_in_before":missing,"only_in_after":extra,
            "regressions":regressions,"resolved":resolved})
        )
    } else {
        println!(
            "{regressions} regressions, {resolved} resolved, missing {missing:?}, extra {extra:?}"
        )
    }
    if !ok {
        return Err("audit comparison needs review".into());
    }
    Ok(())
}
