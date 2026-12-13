//! Read-only analysis of Rune --tree captures. Never run the host or print field contents.
mod checks;
mod contrast;
use crate::{
    Result,
    options::{finish, pair, value},
    source,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
struct Report {
    counts: BTreeMap<&'static str, usize>,
    findings: Vec<Value>,
    controls: Vec<Value>,
}
impl Report {
    fn count(&mut self, key: &'static str) {
        *self.counts.entry(key).or_default() += 1
    }
    fn issue(&mut self, kind: &'static str, key: &str, details: Value) {
        self.count(kind);
        self.findings
            .push(json!({"kind":kind,"key":key,"details":details}));
    }
}

fn paths(path: &Path, scene: Option<&str>) -> Result<BTreeMap<String, PathBuf>> {
    let mut files = vec![];
    if !path.exists() {
        return Err(format!("missing capture {}", path.display()).into());
    }
    if path.is_dir() {
        for result in fs::read_dir(path)? {
            let entry = result?;
            if entry.file_type()?.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                files.push(entry.path())
            }
        }
    } else {
        files.push(path.to_owned())
    }
    let mut scenes = BTreeMap::new();
    for file in files {
        let name = file
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid scene filename")?;
        if scene.is_none_or(|s| s == name) && scenes.insert(name.to_string(), file).is_some() {
            return Err("duplicate scene name".into());
        }
    }
    if scenes.is_empty() {
        return Err(format!("no matching JSON scenes at {}", path.display()).into());
    }
    Ok(scenes)
}

fn analyze(tree: &Value, mode: &str) -> Result<Report> {
    let mut r = Report::default();
    let a11y = matches!(mode, "all" | "accessibility" | "inspect");
    let layout = matches!(mode, "all" | "layout");
    if a11y || layout {
        checks::run(tree, &mut r, a11y, layout)?;
    }
    if matches!(mode, "all" | "contrast") {
        contrast::run(tree, &mut r)?;
    }
    Ok(r)
}

fn saved(
    path: &Path,
    mode: &str,
    scene: Option<&str>,
    key: Option<&str>,
    machine: bool,
) -> Result<()> {
    let mut scenes = BTreeMap::new();
    let mut failures = 0;
    for (id, file) in paths(path, scene)? {
        let tree = source::read(&file)?;
        let mut report = analyze(&tree, mode).map_err(|e| format!("{id}: {e}"))?;
        if mode == "inspect" {
            report
                .controls
                .retain(|c| key.is_none_or(|k| c["key"] == k));
            if key.is_some() && report.controls.is_empty() {
                continue;
            }
            scenes.insert(id, json!({"controls":report.controls}));
        } else {
            failures += report.findings.len();
            scenes.insert(id,json!({"viewport":tree["viewport"],"counts":report.counts,"findings":report.findings}));
        }
    }
    if scenes.is_empty() {
        return Err("no matching control in saved scenes".into());
    }
    if machine {
        println!(
            "{}",
            json!({"mode":mode,"ok":failures==0,"source":"saved-trees","scenes":scenes,"findings":failures})
        );
    } else {
        for (name, scene) in scenes {
            println!("{name}");
            if let Some(items) = scene["controls"].as_array() {
                for c in items {
                    println!("  {c}")
                }
            } else {
                println!("  {}", scene["counts"]);
                for f in scene["findings"].as_array().unwrap() {
                    println!(
                        "  {}  {}  {}",
                        f["kind"].as_str().unwrap(),
                        f["key"].as_str().unwrap(),
                        f["details"]
                    )
                }
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} audit finding(s) to review").into());
    }
    Ok(())
}

fn identities(report: &Report) -> BTreeSet<(String, String, String)> {
    report
        .findings
        .iter()
        .map(|f| {
            (
                f["kind"].as_str().unwrap().to_string(),
                f["key"].as_str().unwrap().to_string(),
                f["details"]["other"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn compare(a: &Path, b: &Path, machine: bool) -> Result<()> {
    let before = paths(a, None)?;
    let after = paths(b, None)?;
    let missing: Vec<_> = before.keys().filter(|k| !after.contains_key(*k)).collect();
    let extra: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    let mut pairs = BTreeMap::new();
    let mut regressions = 0;
    let mut resolved = 0;
    for (name, file) in &before {
        let Some(other) = after.get(name) else {
            continue;
        };
        let (left, right) = (source::read(file)?, source::read(other)?);
        let (old, new) = (analyze(&left, "all")?, analyze(&right, "all")?);
        let (x, y) = (identities(&old), identities(&new));
        let added: Vec<_> = y.difference(&x).collect();
        let removed: Vec<_> = x.difference(&y).collect();
        let mismatched = ["viewport", "scale", "dark_system"]
            .iter()
            .any(|k| left[*k] != right[*k]);
        regressions += added.len() + usize::from(mismatched);
        resolved += removed.len();
        if !machine {
            println!(
                "{name}: {} new, {} resolved, capture mismatch {mismatched}",
                added.len(),
                removed.len()
            )
        }
        pairs.insert(name,json!({"before":old.counts,"after":new.counts,"new":added,"resolved":removed,"capture_mismatch":mismatched}));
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

pub fn run(args: &[&str], machine: bool) -> Result<()> {
    let Some((mode, tail)) = args.split_first() else {
        return Err("see rf audit --help".into());
    };
    match *mode {
        "compare" => {
            let (a, b) = pair(tail)?;
            compare(a, b, machine)
        }
        "all" | "accessibility" | "layout" | "contrast" => capture(mode, tail, machine),
        _ => Err("expected accessibility, layout, contrast, all or compare".into()),
    }
}

pub fn capture(cmd: &str, args: &[&str], machine: bool) -> Result<()> {
    let mut args = args.to_vec();
    let path = value(&mut args, "--tree")?.ok_or("expected --tree FILE_OR_DIR")?;
    let key = if cmd == "inspect" {
        value(&mut args, "--key")?
    } else {
        None
    };
    let scene = value(&mut args, "--scene")?;
    finish(&args)?;
    saved(
        Path::new(path),
        if cmd == "verify" { "all" } else { cmd },
        scene,
        key,
        machine,
    )
}
