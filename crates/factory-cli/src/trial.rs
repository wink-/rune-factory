//! Build the embedded starter twice. Only the scratch candidate is repinned.
use crate::{Result, diff, new, script, source};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn scaffold(base: &Path) -> Result<PathBuf> {
    fs::create_dir(base)?;
    new::create(base, "pulse")?;
    Ok(base.join("pulse"))
}

fn sync(app: &Path, sha: &str, target: &Path) -> Result<()> {
    let studio = app.join("crates/pulse-studio");
    let status = Command::new("rune")
        .current_dir(&studio)
        .env("CARGO_TARGET_DIR", target)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["pins", "sync", "--rev", sha])
        .status()?;
    if !status.success() {
        return Err(format!("rune pins sync failed ({status})").into());
    }
    if source::read(&studio.join(".rune-pin.json"))?["rev"] != sha {
        return Err("sync produced an unexpected Rune pin".into());
    }
    Ok(())
}

#[derive(Default)]
struct Run {
    dirs: Vec<PathBuf>,
    controls: BTreeMap<String, Value>,
}

impl Run {
    fn record(&mut self, group: &str, scene: &Value) -> Result<()> {
        let id = scene["scene"].as_str().ok_or("missing scene name")?;
        let path = format!("{group}/{id}");
        self.controls
            .insert(format!("{path}/viewport"), scene["viewport"].clone());
        for (key, control) in scene["controls"].as_object().ok_or("missing controls")? {
            self.controls
                .insert(format!("{path}/{key}"), control.clone());
        }
        Ok(())
    }

    fn differences(&self, candidate: &Run) -> Vec<String> {
        let changes = self
            .controls
            .iter()
            .filter(|(key, value)| candidate.controls.get(*key) != Some(*value))
            .map(|(k, _)| k);
        let additions = candidate
            .controls
            .keys()
            .filter(|k| !self.controls.contains_key(*k));
        changes.chain(additions).cloned().collect()
    }
}

fn verify(app: &Path, target: &Path, sha: &str, report: &mut Value, side: &str) -> Result<Run> {
    let mut run = Run::default();
    for (check, file) in [("check.ps1", "evidence"), ("gallery.ps1", "gallery")] {
        report["stage"] = json!(format!("{side} {file}"));
        script(app, check, &[], Some(target))?;
        let evidence = source::read(&app.join(format!("build/{file}.json")))?;
        if evidence["status"] != "passed" || evidence["rune"] != sha {
            return Err(format!("expected passed {file} evidence for {sha}").into());
        }
        let scenes = evidence["scenes"]
            .as_array()
            .filter(|s| !s.is_empty())
            .ok_or("missing scenes")?;
        for scene in scenes {
            run.record(file, scene)?;
            let png = app.join(scene["png"].as_str().ok_or("missing PNG path")?);
            let parent = png.parent().ok_or("invalid PNG path")?.to_owned();
            if !run.dirs.contains(&parent) {
                run.dirs.push(parent);
            }
        }
        report[side][file] = json!(scenes.len());
    }
    Ok(run)
}

fn check(root: &Path, run: &Path, sha: &str, report: &mut Value) -> Result<()> {
    let a = scaffold(&run.join("baseline"))?;
    let b = scaffold(&run.join("candidate"))?;
    let base_target = match env::var_os("RF_BASELINE_TARGET_DIR") {
        Some(dir) => env::current_dir()?.join(dir),
        None => root.join("baseline-target"),
    };
    let target = root.join("target");
    report["stage"] = json!("sync candidate");
    sync(&b, sha, &target)?;
    let baseline = verify(&a, &base_target, &source::bundled(), report, "baseline")?;
    let candidate = verify(&b, &target, sha, report, "candidate")?;
    report["stage"] = json!("compare snapshots");
    if baseline.dirs.len() != candidate.dirs.len() {
        return Err("snapshot group count changed".into());
    }
    let mut failures = Vec::new();
    let changed = baseline.differences(&candidate);
    report["changed_controls"] = json!(changed);
    if !changed.is_empty() {
        failures.push(format!(
            "inspect changed layout or accessibility in {}",
            changed.join(", ")
        ));
    }
    for (a, b) in baseline.dirs.iter().zip(&candidate.dirs) {
        println!("{} vs {}", a.display(), b.display());
        if let Err(err) = diff::compare(a, b) {
            failures.push(err.to_string());
        }
    }
    if !failures.is_empty() {
        return Err(failures.join(", ").into());
    }
    report["stage"] = json!("complete");
    Ok(())
}

pub fn run(value: &str) -> Result<()> {
    let sha = source::revision(value)?;
    let root = env::current_dir()?.join("build/upstream");
    fs::create_dir_all(&root)?;
    let run = root.join(format!(
        "{}-{}",
        &sha[..10],
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
    ));
    fs::create_dir(&run)?;
    let file = run.join("trial.json");
    println!(
        "Testing {} against {}. Report in {}",
        sha,
        source::bundled(),
        file.display()
    );
    let mut report = json!({"rf":env!("CARGO_PKG_VERSION"),"status":"incomplete","stage":"scaffold",
        "baseline":{"rev":source::bundled()},"candidate":{"rev":sha}});
    fs::write(&file, serde_json::to_string_pretty(&report)?)?;
    let result = check(&root, &run, &sha, &mut report);
    match &result {
        Ok(()) => report["status"] = json!("passed"),
        Err(e) => {
            report["status"] = json!("failed");
            report["error"] = json!(e.to_string());
        }
    }
    fs::write(&file, serde_json::to_string_pretty(&report)?)?;
    println!("Trial {} · {}", report["status"], file.display());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_accessibility_changes_even_when_pixels_match() {
        let mut scene =
            json!({"scene":"settings","viewport":[400,300],"controls":{"save":{"name":"Save"}}});
        let mut a = Run::default();
        a.record("gallery", &scene).unwrap();
        let mut b = Run::default();
        scene["controls"]["save"]["name"] = json!("Send");
        b.record("gallery", &scene).unwrap();
        assert_eq!(a.differences(&b), ["gallery/settings/save"]);
        assert!(a.differences(&a).is_empty());
    }
}
