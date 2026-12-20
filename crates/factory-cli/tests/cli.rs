#![forbid(unsafe_code)]
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::tempdir;

fn rf(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}
fn read(dir: &Path, args: &[&str], success: bool) -> Value {
    let out = rf(dir, args);
    assert_eq!(out.status.success(), success, "{args:?} {out:?}");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

#[test]
fn help_is_local_and_never_dispatches() {
    let dir = tempdir().unwrap();
    for cmd in [
        "api", "audit", "discover", "adopt", "check", "verify", "inspect", "package", "trial",
        "upstream", "doctor", "diff", "extras", "gallery", "demo", "new", "samples", "sample",
    ] {
        for flag in ["--help", "-h"] {
            let out = rf(dir.path(), &[cmd, flag]);
            assert!(out.status.success(), "{cmd} {out:?}");
            assert!(
                String::from_utf8(out.stdout)
                    .unwrap()
                    .starts_with(&format!("rf {cmd} "))
            );
        }
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
#[test]
fn samples_explain_dependencies_and_dont_need_a_workspace() {
    let tmp = tempdir().unwrap();
    let list = read(tmp.path(), &["samples", "accessibility", "--json"], true);
    assert!(
        list["samples"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "accessibility" && s["requires"] == json!(["rune"]))
    );
    let sample = read(tmp.path(), &["sample", "accessibility", "--json"], true);
    assert!(
        sample["code"]
            .as_str()
            .unwrap()
            .contains("rt.accessibility_tree()")
    );
    let extras = read(tmp.path(), &["extras", "form", "--json"], true);
    assert_eq!(extras["requires"][1], "rune-kit-core");
    assert_eq!(extras["rev"], sample["rev"]);
}
fn write_png(path: &Path, pixel: u8) {
    let mut encoder = png::Encoder::new(fs::File::create(path).unwrap(), 1, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[pixel; 3])
        .unwrap();
}
#[test]
fn strict_diff_reports_all_pairs_and_intersection_never_hides_changes() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    for side in ["a", "b"] {
        fs::create_dir(p.join(side)).unwrap();
        write_png(&p.join(side).join("x.png"), 0)
    }
    write_png(&p.join("a/old.png"), 0);
    write_png(&p.join("b/new.png"), 0);
    let text = rf(p, &["diff", "a", "b"]);
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(stdout.contains("missing: old.png") && stdout.contains("extra: new.png"));
    assert!(
        !String::from_utf8(text.stderr)
            .unwrap()
            .contains("Difference(")
    );
    let strict = read(p, &["diff", "--json", "a", "b"], false);
    assert_eq!(strict["only_in_before"], json!(["old.png"]));
    assert_eq!(strict["only_in_after"], json!(["new.png"]));
    let args = ["diff", "--intersection", "a", "b", "--json"];
    assert_eq!(read(p, &args, true)["unchanged"], 1);
    write_png(&p.join("b/x.png"), 2);
    assert_eq!(read(p, &args, false)["files"][0]["changed_pixels"], 1);
    fs::remove_file(p.join("b/x.png")).unwrap();
    assert_eq!(read(p, &args, false)["files"], json!([]));
    fs::remove_file(p.join("b/new.png")).unwrap();
    assert_eq!(
        read(p, &args, false)["only_in_before"],
        json!(["old.png", "x.png"])
    );
}

#[test]
fn discovers_an_excluded_app_without_running_its_script_or_writing_before_adoption() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let ui = p.join("crates/editor");
    fs::create_dir_all(ui.join("src")).unwrap();
    fs::create_dir(p.join("scripts")).unwrap();
    fs::write(
        p.join("scripts/check.ps1"),
        "throw 'do not run discovery scripts'",
    )
    .unwrap();
    fs::write(
        p.join("Cargo.toml"),
        "[workspace]\nmembers=[]\nexclude=['crates/editor']\nresolver='3'",
    )
    .unwrap();
    let sha = "a".repeat(40);
    fs::write(ui.join("Cargo.toml"),format!("[workspace]\n[package]\nname='editor'\nversion='1.0.0'\nedition='2024'\n[dependencies]\nrune={{git='https://github.com/anomalyco/rune',rev='{sha}',features=['tooling']}}")).unwrap();
    let lock = format!(
        "version = 4\n[[package]]\nname = \"rune\"\nversion = \"0.1.0\"\nsource = \"git+https://github.com/anomalyco/rune?rev={sha}#{sha}\"\n"
    );
    fs::write(ui.join("Cargo.lock"), &lock).unwrap();
    fs::write(
        ui.join("src/main.rs"),
        r#"fn main(){let spec=AppSpec {scenes:&[("editor", |_|{})]};}"#,
    )
    .unwrap();
    let report = read(p, &["discover", "--json"], true);
    assert_eq!(report["apps"][0]["bins"][0]["scenes"], json!(["editor"]));
    assert_eq!(report["apps"][0]["rev"], sha);
    assert_eq!(report["scripts"].as_array().unwrap().len(), 1);
    let elsewhere = tempdir().unwrap();
    let explicit = read(
        elsewhere.path(),
        &[
            "discover",
            "--manifest-path",
            ui.join("Cargo.toml").to_str().unwrap(),
            "--json",
        ],
        true,
    );
    assert_eq!(explicit["scripts"], report["scripts"]);
    assert_eq!(explicit["root"], report["root"]);
    assert_eq!(
        read(p, &["doctor", "--project", "--json"], true)["apps"][0]["kit"],
        false
    );
    let preview = read(
        p,
        &["adopt", "--dry-run", "--bin", "editor", "--json"],
        true,
    );
    assert_eq!(preview["profile"]["bin"], "editor");
    assert!(!p.join(".rune-factory.json").exists());
    assert!(!ui.join("target").exists());
    assert!(!p.join("Cargo.lock").exists());
    assert_eq!(fs::read_to_string(ui.join("Cargo.lock")).unwrap(), lock);
    let applied = read(p, &["adopt", "--bin", "editor", "--json"], true);
    assert_eq!(preview["profile"], applied["profile"]);
    assert!(!rf(p, &["adopt"]).status.success());
    assert!(rf(p, &["api", "--rev", "bad", "--help"]).status.success());
}

#[test]
fn adopted_path_app_runs_its_tests_and_keeps_its_native_gate_opt_in() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("rune/src")).unwrap();
    fs::create_dir_all(root.join("scripts")).unwrap();
    fs::write(root.join("scripts/check.ps1"), "throw 'wrong command'").unwrap();
    fs::write(root.join("Cargo.toml"),"[workspace]\n[package]\nname='mock-host'\nversion='0.1.0'\nedition='2024'\n[dependencies]\nrune={path='rune'}").unwrap();
    fs::write(
        root.join("rune/Cargo.toml"),
        "[package]\nname='rune'\nversion='0.1.0'\nedition='2024'",
    )
    .unwrap();
    fs::write(root.join("rune/src/lib.rs"), "#![forbid(unsafe_code)]").unwrap();
    fs::write(
        root.join("src/main.rs"),
        "#![forbid(unsafe_code)]\nfn main(){panic!()}\n#[test] fn from_host(){assert_eq!(2+2,4)}",
    )
    .unwrap();
    let lock = "version = 4\n[[package]]\nname = \"mock-host\"\nversion = \"0.1.0\"\ndependencies = [\"rune\"]\n[[package]]\nname = \"rune\"\nversion = \"0.1.0\"\n";
    fs::write(root.join("Cargo.lock"), lock).unwrap();
    assert!(!rf(root, &["check"]).status.success());
    let preview = read(root, &["doctor", "--project", "--json"], false);
    assert!(preview["apps"][0]["rev"].is_null());
    read(root, &["adopt", "--bin", "mock-host", "--json"], true);
    for args in [
        vec!["check"],
        vec!["verify", "--no-render"],
        vec![
            "verify",
            "--manifest-path",
            "Cargo.toml",
            "--bin",
            "mock-host",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_rf"))
            .args(&args)
            .current_dir(root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        if args[0] == "verify" {
            assert!(
                String::from_utf8(result.stdout)
                    .unwrap()
                    .contains("from_host")
            )
        }
    }
    assert_eq!(fs::read_to_string(root.join("Cargo.lock")).unwrap(), lock);
}

#[test]
fn unknown_flags_identify_the_command_and_token_before_any_work() {
    let tmp = tempdir().unwrap();
    for command in [
        "discover", "verify", "api", "audit", "diff", "samples", "adopt",
    ] {
        let out = rf(tmp.path(), &[command, "--not-a-real-flag", "--json"]);
        assert!(!out.status.success() && out.stdout.is_empty());
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(
            err.contains("--not-a-real-flag") && err.contains(&format!("Usage: rf {command} ")),
            "{err}"
        );
    }
    assert!(tmp.path().read_dir().unwrap().next().is_none());
}

#[test]
fn trial_compares_finished_apps_without_a_build_and_rejects_bad_arguments() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let rev = "0123456789abcdef0123456789abcdef01234567";
    for side in ["a", "b"] {
        let app = p.join(side);
        fs::create_dir_all(app.join("build/runs/one")).unwrap();
        write_png(&app.join("build/runs/one/overview.png"), 0);
        let scene = json!({"scene":"overview","viewport":[1,1],"controls":{},"png":"build/runs/one/overview.png"});
        for file in ["evidence", "gallery"] {
            fs::write(
                app.join(format!("build/{file}.json")),
                serde_json::to_vec(&json!({"status":"passed","rune":rev,"scenes":[scene]}))
                    .unwrap(),
            )
            .unwrap();
        }
    }
    let out = rf(p, &["trial", "--compare", "a", "b"]);
    assert!(out.status.success(), "{out:?}");
    let runs: Vec<_> = fs::read_dir(p.join("build/upstream"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(runs.len(), 1);
    let report: Value =
        serde_json::from_slice(&fs::read(runs[0].join("trial.json")).unwrap()).unwrap();
    assert_eq!(report["status"], "passed");
    assert_eq!(report["baseline"]["rev"], rev);
    assert_eq!(report["stage"], "complete");
    write_png(&p.join("b/build/runs/one/overview.png"), 1);
    let out = rf(p, &["trial", "--compare", "a", "b"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("1 scene(s) changed")
    );
    for (args, message) in [
        (vec!["trial", "--compare", "a"], "expected two directories"),
        (
            vec!["trial", "--compare", "a", "b", "--starter-patch", "x.patch"],
            "does not apply to --compare",
        ),
        (
            vec!["trial", "--starter-patch"],
            "--starter-patch requires a value",
        ),
        (vec!["trial", "--bogus"], "unknown option --bogus for trial"),
        (vec!["trial"], "expected one 40-digit commit"),
    ] {
        let out = rf(p, &args);
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "{args:?} {out:?}"
        );
        assert!(
            String::from_utf8(out.stderr).unwrap().contains(message),
            "{args:?}"
        );
    }
}
