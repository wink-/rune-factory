//! Build the embedded starter twice. Only the scratch candidate is repinned, after any starter patch.
use crate::{Result, diff, new, options, script, source};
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

/// Whether any file under a fresh copy of the starter ends its lines in CRLF, as a checkout with
/// `core.autocrlf` makes them.
fn crlf(dir: &Path) -> Result<bool> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if crlf(&path)? {
                return Ok(true);
            }
        } else if fs::read(&path)?.windows(2).any(|w| w == b"\r\n") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Lay a `git diff` of `templates/desktop-app` over a fresh copy of the starter. The copy stands in for
/// that directory, so the patch's paths are taken from `templates/desktop-app/` on.
fn starter_patch(app: &Path, file: &Path) -> Result<()> {
    if !file.is_file() {
        return Err(format!("--starter-patch file not found: {}", file.display()).into());
    }
    for check in [true, false] {
        let mut git = Command::new("git");
        git.current_dir(app)
            // Outside any enclosing repository: inside one, git takes the paths of a `git diff` as
            // relative to that repository's root and skips them without a word.
            .env(
                "GIT_CEILING_DIRECTORIES",
                app.parent().ok_or("invalid starter path")?,
            )
            // A diff has LF lines whatever the checkout; the copy keeps its own line endings.
            .args([
                "-c",
                if crlf(app)? {
                    "core.autocrlf=true"
                } else {
                    "core.autocrlf=false"
                },
            ])
            .args(["apply", "-p3", "--allow-empty"]);
        if check {
            git.arg("--check");
        }
        let out = git.arg(file).output()?;
        if out.status.success() {
            continue;
        }
        let detail = String::from_utf8_lossy(&out.stderr);
        let (what, hint) = if check {
            (
                "does not apply to the embedded starter",
                ". It must be `git diff --binary <base>..<head> -- templates/desktop-app`, with <base> the commit rf embeds",
            )
        } else {
            ("could not be applied", "")
        };
        return Err(format!(
            "--starter-patch {what} ({}): {}{hint}",
            out.status,
            detail.trim()
        )
        .into());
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

    /// Add what one evidence file of a finished app declares: its controls and the folders of its PNGs.
    fn collect(
        &mut self,
        app: &Path,
        file: &str,
        sha: &str,
        report: &mut Value,
        side: &str,
    ) -> Result<()> {
        let evidence = source::read(&app.join(format!("build/{file}.json")))?;
        if evidence["status"] != "passed" || evidence["rune"] != sha {
            return Err(format!("expected passed {file} evidence for {sha}").into());
        }
        let scenes = evidence["scenes"]
            .as_array()
            .filter(|s| !s.is_empty())
            .ok_or("missing scenes")?;
        for scene in scenes {
            self.record(file, scene)?;
            let png = app.join(scene["png"].as_str().ok_or("missing PNG path")?);
            let parent = png.parent().ok_or("invalid PNG path")?.to_owned();
            if !self.dirs.contains(&parent) {
                self.dirs.push(parent);
            }
        }
        report[side][file] = json!(scenes.len());
        Ok(())
    }
}

fn verify(app: &Path, target: &Path, sha: &str, report: &mut Value, side: &str) -> Result<Run> {
    let mut run = Run::default();
    for (check, file) in [("check.ps1", "evidence"), ("gallery.ps1", "gallery")] {
        report["stage"] = json!(format!("{side} {file}"));
        script(app, check, &[], Some(target))?;
        run.collect(app, file, sha, report, side)?;
    }
    Ok(run)
}

/// One side that was built earlier. No script runs; its evidence names its own pin.
fn recorded(app: &Path, report: &mut Value, side: &str) -> Result<Run> {
    let mut run = Run::default();
    let sha = source::read(&app.join("build/evidence.json"))?["rune"]
        .as_str()
        .ok_or("missing Rune pin in the evidence")?
        .to_owned();
    report[side] = json!({ "rev": sha });
    for file in ["evidence", "gallery"] {
        run.collect(app, file, &sha, report, side)?;
    }
    Ok(run)
}

/// The comparison a trial makes once both sides are collected. Any difference fails it.
fn compare(baseline: &Run, candidate: &Run, report: &mut Value) -> Result<()> {
    if baseline.dirs.len() != candidate.dirs.len() {
        return Err("snapshot group count changed".into());
    }
    let mut failures = Vec::new();
    let changed = baseline.differences(candidate);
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

fn check(
    root: &Path,
    run: &Path,
    sha: &str,
    patch: Option<&Path>,
    report: &mut Value,
) -> Result<()> {
    let a = scaffold(&run.join("baseline"))?;
    let b = scaffold(&run.join("candidate"))?;
    let base_target = match env::var_os("RF_BASELINE_TARGET_DIR") {
        Some(dir) => env::current_dir()?.join(dir),
        None => root.join("baseline-target"),
    };
    let target = root.join("target");
    if let Some(file) = patch {
        // Before the re-pin: `rune pins sync` then resolves the lockfile for the patched manifest, where a
        // manifest patched in afterwards leaves one that `--locked` rejects.
        report["stage"] = json!("patch candidate");
        starter_patch(&b, file)?;
    }
    report["stage"] = json!("sync candidate");
    sync(&b, sha, &target)?;
    let baseline = verify(&a, &base_target, &source::bundled(), report, "baseline")?;
    let candidate = verify(&b, &target, sha, report, "candidate")?;
    report["stage"] = json!("compare snapshots");
    compare(&baseline, &candidate, report)
}

/// One folder under `build/upstream` with its `trial.json`, written before the work and again after it.
fn trial(
    name: &str,
    title: String,
    mut report: Value,
    work: impl FnOnce(&Path, &mut Value) -> Result<()>,
) -> Result<()> {
    let root = env::current_dir()?.join("build/upstream");
    fs::create_dir_all(&root)?;
    let run = root.join(format!(
        "{name}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
    ));
    fs::create_dir(&run)?;
    let file = run.join("trial.json");
    println!("{title}. Report in {}", file.display());
    fs::write(&file, serde_json::to_string_pretty(&report)?)?;
    let result = work(&run, &mut report);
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

/// `rf trial <commit> [--starter-patch FILE]` re-pins a scratch copy of the starter. `rf trial --compare
/// BEFORE AFTER` compares two copies that were built earlier, and builds nothing.
pub fn run(args: &[&str]) -> Result<()> {
    let mut args = args.to_vec();
    let patch = match options::value(&mut args, "--starter-patch")? {
        Some(file) => Some(env::current_dir()?.join(file)),
        None => None,
    };
    if options::flag(&mut args, "--compare") {
        if patch.is_some() {
            return Err("--starter-patch does not apply to --compare".into());
        }
        let (before, after) = options::pair(&args)?;
        let title = format!("Comparing {} against {}", before.display(), after.display());
        let first =
            json!({"rf":env!("CARGO_PKG_VERSION"),"status":"incomplete","stage":"record baseline"});
        return trial("compare", title, first, |_, report| {
            let a = recorded(before, report, "baseline")?;
            let b = recorded(after, report, "candidate")?;
            report["stage"] = json!("compare snapshots");
            compare(&a, &b, report)
        });
    }
    let [value] = args.as_slice() else {
        return Err("expected one 40-digit commit, or --compare BEFORE AFTER".into());
    };
    let sha = source::revision(value)?;
    let title = format!("Testing {} against {}", sha, source::bundled());
    let first = json!({"rf":env!("CARGO_PKG_VERSION"),"status":"incomplete","stage":"scaffold",
        "baseline":{"rev":source::bundled()},"candidate":{"rev":sha},"starter_patch":patch.is_some()});
    trial(&sha[..10], title, first, |run, report| {
        check(
            &env::current_dir()?.join("build/upstream"),
            run,
            &sha,
            patch.as_deref(),
            report,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "0123456789abcdef0123456789abcdef01234567";
    const AFTER: &str = "fedcba9876543210fedcba9876543210fedcba98";
    const TEST: &str = "crates/pulse-studio/tests/accessibility.rs";
    const SUPPORT: &str = "crates/pulse-studio/tests/support/mod.rs";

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

    /// Every file under a directory, by path relative to it.
    fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, files);
                } else {
                    files.insert(
                        path.strip_prefix(root).unwrap().to_owned(),
                        fs::read(&path).unwrap(),
                    );
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(root, root, &mut files);
        files
    }

    fn copy(from: &Path, to: &Path) {
        for (path, bytes) in tree(from) {
            let target = to.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, bytes).unwrap();
        }
    }

    fn git(dir: &Path, args: &[&str]) -> std::process::Output {
        Command::new("git")
            .current_dir(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap()
    }

    /// The patch a refresh branch carries for a pin: `git diff` of the starter after the given edits.
    fn refresh_patch(dir: &Path, edits: &[(&str, &str)]) -> PathBuf {
        let app = scaffold(&dir.join("base")).unwrap();
        let repo = dir.join("repo");
        copy(&app, &repo.join("templates/desktop-app"));
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "base"]);
        for (path, text) in edits {
            fs::write(repo.join("templates/desktop-app").join(path), text).unwrap();
        }
        let diff = git(
            &repo,
            &["diff", "--binary", "HEAD", "--", "templates/desktop-app"],
        );
        assert!(diff.status.success(), "{diff:?}");
        let patch = dir.join("starter.patch");
        fs::write(&patch, &diff.stdout).unwrap();
        patch
    }

    #[test]
    fn starter_patch_applies_the_branch_diff_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let patch = refresh_patch(
            dir.path(),
            &[
                (TEST, "changed by the refresh\n"),
                (SUPPORT, "changed too\n"),
            ],
        );
        let fresh = scaffold(&dir.path().join("fresh")).unwrap();
        let before = tree(&fresh);
        starter_patch(&fresh, &patch).unwrap();
        let after = tree(&fresh);
        let changed: Vec<_> = after
            .iter()
            .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
            .map(|(path, _)| path.clone())
            .collect();
        assert_eq!(changed, [PathBuf::from(TEST), PathBuf::from(SUPPORT)]);
        assert_eq!(after.len(), before.len());
    }

    #[test]
    fn starter_patch_that_does_not_apply_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let patch = refresh_patch(
            dir.path(),
            &[
                (TEST, "changed by the refresh\n"),
                (SUPPORT, "changed too\n"),
            ],
        );
        let fresh = scaffold(&dir.path().join("fresh")).unwrap();
        // The embedded starter already carries another change where the patch expects its context.
        fs::write(fresh.join(SUPPORT), "something else\n").unwrap();
        let before = tree(&fresh);
        let err = starter_patch(&fresh, &patch).unwrap_err().to_string();
        assert!(
            err.contains("--starter-patch does not apply") && err.contains("git diff --binary"),
            "{err}"
        );
        assert_eq!(
            tree(&fresh),
            before,
            "the hunk that would have matched is not applied either"
        );
    }

    #[test]
    fn an_empty_starter_patch_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let patch = refresh_patch(dir.path(), &[]);
        assert_eq!(fs::metadata(&patch).unwrap().len(), 0);
        let fresh = scaffold(&dir.path().join("fresh")).unwrap();
        let before = tree(&fresh);
        starter_patch(&fresh, &patch).unwrap();
        assert_eq!(tree(&fresh), before);
    }

    /// The repository `rf trial` runs in, with its own line-ending setting, around a fresh copy of the
    /// starter under `build/`.
    fn enclosing_repository(dir: &Path, autocrlf: &str) -> PathBuf {
        let outer = dir.join("outer");
        fs::create_dir_all(&outer).unwrap();
        git(&outer, &["init", "-q"]);
        git(&outer, &["config", "core.autocrlf", autocrlf]);
        fs::create_dir_all(outer.join("build/upstream/run")).unwrap();
        scaffold(&outer.join("build/upstream/run/candidate")).unwrap()
    }

    fn rewritten(root: &Path, endings: impl Fn(String) -> String) {
        for (path, bytes) in tree(root) {
            fs::write(root.join(path), endings(String::from_utf8(bytes).unwrap())).unwrap();
        }
    }

    #[test]
    fn starter_patch_applies_inside_a_repository_and_keeps_crlf_when_the_files_have_it() {
        let dir = tempfile::tempdir().unwrap();
        let patch = refresh_patch(dir.path(), &[(TEST, "changed by the refresh\n")]);
        // Inside a repository, git takes the paths of a `git diff` as relative to the repository's
        // root, finds none under the current directory, and skips the patch with exit 0.
        let fresh = enclosing_repository(dir.path(), "false");
        let crlf = |text: String| text.replace("\r\n", "\n").replace('\n', "\r\n");
        rewritten(&fresh, crlf);
        starter_patch(&fresh, &patch).unwrap();
        assert_eq!(
            fs::read_to_string(fresh.join(TEST)).unwrap(),
            crlf("changed by the refresh\n".to_owned())
        );
        let original = fs::read_to_string(dir.path().join("base/pulse").join(SUPPORT)).unwrap();
        assert_eq!(
            fs::read_to_string(fresh.join(SUPPORT)).unwrap(),
            crlf(original)
        );
    }

    #[test]
    fn starter_patch_leaves_lf_alone_inside_a_repository_set_to_autocrlf() {
        let dir = tempfile::tempdir().unwrap();
        let patch = refresh_patch(dir.path(), &[(TEST, "changed by the refresh\n")]);
        let fresh = enclosing_repository(dir.path(), "true");
        rewritten(&fresh, |text| text.replace("\r\n", "\n"));
        starter_patch(&fresh, &patch).unwrap();
        assert_eq!(
            fs::read_to_string(fresh.join(TEST)).unwrap(),
            "changed by the refresh\n"
        );
        let original = fs::read_to_string(dir.path().join("base/pulse").join(SUPPORT)).unwrap();
        assert_eq!(
            fs::read_to_string(fresh.join(SUPPORT)).unwrap(),
            original.replace("\r\n", "\n")
        );
    }

    /// A finished app: evidence and gallery that passed for `rev`, each declaring one scene and its PNG.
    fn finished(app: &Path, rev: &str, pixel: u8, save: &str) {
        fs::create_dir_all(app.join("build/runs/one")).unwrap();
        let mut encoder = png::Encoder::new(
            fs::File::create(app.join("build/runs/one/overview.png")).unwrap(),
            1,
            1,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[pixel; 3])
            .unwrap();
        for file in ["evidence", "gallery"] {
            let scene = json!({"scene":"overview","viewport":[400,300],"controls":{"save":{"name":save}},
                "png":"build/runs/one/overview.png"});
            let report = json!({"status":"passed","rune":rev,"scenes":[scene]});
            fs::write(
                app.join(format!("build/{file}.json")),
                serde_json::to_vec(&report).unwrap(),
            )
            .unwrap();
        }
    }

    /// What `rf trial --compare` does with two finished apps.
    fn compared(a: &Path, b: &Path) -> (Result<()>, Value) {
        let mut report = json!({});
        let sides = recorded(a, &mut report, "baseline")
            .and_then(|x| recorded(b, &mut report, "candidate").map(|y| (x, y)));
        let result = sides.and_then(|(x, y)| {
            report["stage"] = json!("compare snapshots");
            compare(&x, &y, &mut report)
        });
        (result, report)
    }

    #[test]
    fn recorded_sides_compare_without_a_build_and_name_what_differs() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        finished(&a, BEFORE, 20, "Save");
        finished(&b, AFTER, 20, "Save");
        let (result, report) = compared(&a, &b);
        result.unwrap();
        assert_eq!(
            report["baseline"],
            json!({"rev": BEFORE, "evidence": 1, "gallery": 1})
        );
        assert_eq!(report["candidate"]["rev"], json!(AFTER));
        assert_eq!(report["changed_controls"], json!([]));
        assert_eq!(report["stage"], "complete");

        finished(&b, AFTER, 21, "Save");
        let (result, report) = compared(&a, &b);
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("1 scene(s) changed, 0 missing, 0 extra"),
            "{err}"
        );
        assert_eq!(report["changed_controls"], json!([]));

        finished(&b, AFTER, 20, "Send");
        let (result, report) = compared(&a, &b);
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("gallery/overview/save")
        );
        assert_eq!(
            report["changed_controls"],
            json!(["evidence/overview/save", "gallery/overview/save"])
        );
    }

    #[test]
    fn recorded_sides_must_have_passed_both_scripts_for_one_pin() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        finished(&a, BEFORE, 20, "Save");
        finished(&b, AFTER, 20, "Save");
        let gallery = b.join("build/gallery.json");
        let mut value = source::read(&gallery).unwrap();
        value["rune"] = json!(BEFORE);
        fs::write(&gallery, serde_json::to_vec(&value).unwrap()).unwrap();
        let (result, _) = compared(&a, &b);
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("expected passed gallery evidence")
        );
        value["rune"] = json!(AFTER);
        value["status"] = json!("failed");
        fs::write(&gallery, serde_json::to_vec(&value).unwrap()).unwrap();
        let (result, _) = compared(&a, &b);
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("expected passed gallery evidence")
        );
        assert!(recorded(&dir.path().join("missing"), &mut json!({}), "baseline").is_err());
    }
}
