//! Read-only analysis of Rune --tree captures. Never run the host or print field contents.
mod checks;
mod compare;
mod contrast;
mod occlusion;
use crate::{
    Result,
    options::{finish, pair, value},
    source,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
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

fn scene_result(tree: &Value, report: Report) -> Value {
    json!({"viewport":tree["viewport"],"scale":tree["scale"],"dark_system":tree["dark_system"],
        "settle":tree["settle"],"scene":tree["scene"],
        "counts":report.counts,"findings":report.findings})
}

fn saved(
    path: &Path,
    mode: &str,
    scene: Option<&str>,
    key: Option<&str>,
    machine: bool,
    grouped: bool,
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
            scenes.insert(id, scene_result(&tree, report));
        }
    }
    if scenes.is_empty() {
        return Err("no matching control in saved scenes".into());
    }
    let groups = if grouped {
        Some(compare::groups(&scenes)?)
    } else {
        None
    };
    if machine {
        let mut out = json!({"mode":mode,"ok":failures==0,"source":"saved-trees","scenes":scenes,"findings":failures});
        if let Some(groups) = groups {
            out["groups"] = Value::Array(groups);
        }
        println!("{out}");
    } else if let Some(groups) = groups {
        println!(
            "{failures} instances in {} groups (scene, finding index)",
            groups.len()
        );
        for group in groups {
            println!("{group}");
        }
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

pub fn run(args: &[&str], machine: bool) -> Result<()> {
    let Some((mode, tail)) = args.split_first() else {
        return Err("see rf audit --help".into());
    };
    match *mode {
        "group" => {
            let [path] = tail else {
                return Err("Usage: rf audit group REPORT [--json]".into());
            };
            compare::regroup(Path::new(path), machine)
        }
        "compare" => {
            let mut tail = tail.to_vec();
            let reports = crate::options::flag(&mut tail, "--reports");
            let (a, b) = pair(&tail)?;
            compare::run(a, b, machine, reports)
        }
        "all" | "accessibility" | "layout" | "contrast" => capture(mode, tail, machine),
        _ => Err("expected accessibility, layout, contrast, all, group or compare".into()),
    }
}

pub fn capture(cmd: &str, args: &[&str], machine: bool) -> Result<()> {
    let mut args = args.to_vec();
    let grouped = cmd != "inspect" && crate::options::flag(&mut args, "--group");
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
        grouped,
    )
}
