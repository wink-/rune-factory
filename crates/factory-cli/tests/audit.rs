#![forbid(unsafe_code)]
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

fn tree() -> Value {
    json!({
      "viewport":[320,180],"scale":1.0,"dark_system":true,
      "accessibility":{"role":"window","children":[
        {"role":"button","key":"apply","name":"Private name","value":"Private value","actions":["focus","click","private-action"],"bounds":[20,10,110,32]},
        {"role":"switch","key":"ignored","states":["disabled"]},
        {"role":"scroll-view","key":"list","actions":["scroll-down"],"children":[
            {"role":"button","name":"Next","key":"next","actions":["click","focus"]}
        ]}
      ]},
      "elements":[
        {"path":"root","rect":[0,0,320,180],"fill":"#000000ff"},
        {"path":"root/apply","rect":[20,10,110,32],"fill":"#0f766eff","role":"button","key":"apply"},
        {"path":"root/apply/#0","rect":[22,12,70,18],"fill":"#00000000","color":"#ffffffff","text":"Private contents","textStyle":{"size":12}},
        {"path":"root/list","rect":[20,60,120,80],"key":"list"},
        {"path":"root/list/next","rect":[20,200,110,32],"key":"next","role":"button"},
        {"path":"root/ignored","key":"ignored","rect":[321,10,80,32],"role":"switch","disabled":true}
      ]
    })
}

fn run(dir: &Path, args: &[&str], pass: bool) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_rf"))
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(out.status.success(), pass, "{out:?}");
    let raw = String::from_utf8(out.stdout).unwrap();
    assert!(!raw.to_ascii_lowercase().contains("private"));
    serde_json::from_str(&raw).unwrap()
}
fn save(p: &Path, t: &Value) {
    fs::write(p, serde_json::to_vec(t).unwrap()).unwrap()
}
#[test]
fn private_offline_inspection_and_disabled_and_scroll_exceptions() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    save(&p.join("a.json"), &tree());
    let out = run(
        p,
        &["inspect", "--tree", ".", "--scene", "a", "--key", "apply"],
        true,
    );
    let controls = &out["scenes"]["a"]["controls"];
    assert_eq!(controls.as_array().unwrap().len(), 1);
    assert_eq!(controls[0]["actions"], json!(["focus", "click"]));
    let out = run(p, &["verify", "--tree", "a.json"], true);
    assert_eq!(out["scenes"]["a"]["counts"]["interactive"], 2);
    assert_eq!(out["scenes"]["a"]["counts"]["contrast_checked"], 1);
}
#[test]
fn reports_actionable_issues_and_compares_like_for_like() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    for dir in ["before", "after"] {
        fs::create_dir(p.join(dir)).unwrap()
    }
    let mut t = tree();
    save(&p.join("before/a.json"), &t);
    t["accessibility"]["children"][0]["actions"] = json!(["click"]);
    t["accessibility"]["children"][0]["name"] = "".into();
    t["accessibility"]["children"][0]["role"] = "group".into();
    t["elements"][1]["fill"] = "#0d9488ff".into();
    t["elements"][4]["rect"] = json!([330, 200, 110, 32]);
    t["elements"]
        .as_array_mut()
        .unwrap()
        .push(json!({"path":"root/cancel","key":"cancel","role":"button","rect":[104,21,100,23]}));
    save(&p.join("after/a.json"), &t);
    let out = run(p, &["audit", "all", "--tree", "after"], false);
    for issue in [
        "missing_role",
        "missing_name",
        "missing_focus",
        "possible_overlap",
        "unreachable",
        "horizontal_overflow",
        "low_contrast",
    ] {
        assert_eq!(out["scenes"]["a"]["counts"][issue], 1, "{issue}");
    }
    let out = run(p, &["audit", "contrast", "--tree", "after"], false);
    assert_eq!(out["scenes"]["a"]["findings"][0]["details"]["ratio"], 3.744);
    let out = run(p, &["audit", "compare", "before", "after"], false);
    assert_eq!(out["regressions"], 7);
    assert_eq!(
        run(p, &["audit", "compare", "after", "before"], true)["resolved"],
        7
    );
    t["viewport"] = json!([1000, 180]);
    save(&p.join("before/a.json"), &t);
    let mismatch = run(p, &["audit", "compare", "after", "before"], false);
    assert_eq!(mismatch["scenes"]["a"]["capture_mismatch"], true);
    save(&p.join("before/b.json"), &tree());
    assert_eq!(
        run(p, &["audit", "compare", "before", "after"], false)["only_in_before"],
        json!(["b"])
    );
}
#[test]
fn skipped_and_large_text_and_overlay_handling() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut t = tree();
    t["elements"][1]["fill"] = "#0d9488ff".into();
    t["elements"][2]["textStyle"] = json!({"weight":700,"size":20});
    t["elements"].as_array_mut().unwrap().push(
        json!({"path":"root/fly","overlay":true,"key":"fly","role":"button","rect":[26,12,70,23]}),
    );
    save(&p.join("a.json"), &t);
    run(p, &["audit", "all", "--tree", "a.json"], true);
    t["elements"][1]["opacity"] = json!(0.3);
    save(&p.join("a.json"), &t);
    let skipped = run(p, &["audit", "contrast", "--tree", "a.json"], true);
    assert_eq!(skipped["scenes"]["a"]["counts"]["contrast_skipped"], 1);
    for invalid in [
        json!({}),
        json!({"accessibility":{},"viewport":[1,1],"elements":[]}),
    ] {
        save(&p.join("bad.json"), &invalid);
        assert!(
            !Command::new(env!("CARGO_BIN_EXE_rf"))
                .args(["audit", "all", "--tree", "bad.json"])
                .current_dir(p)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}
