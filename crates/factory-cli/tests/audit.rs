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

#[test]
fn panel_coverage_uses_paint_order_scroll_scope_and_solid_ancestors() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let baseline = json!({
        "viewport":[820,680],
        "elements":[
           {"path":"root","rect":[0,0,820,680],"fill":"#0d1017ff"},
           {"path":"root/card","key":"venus-thumb-card","rect":[238,111,240,209.5],"fill":"#171d29ff"},
           {"path":"root/card/map","rect":[252,152,212,154]},
           {"path":"root/card/map/tile","key":"venus-btn-9","role":"button","rect":[587.31,152.5,91.28,46]},
           {"path":"root/right","key":"venus-inspector","rect":[492,111,310,422.38],"fill":"#171d29ff"}
        ]
    });
    let audit = |t: &Value, pass| {
        save(&p.join("case.json"), t);
        run(p, &["audit", "layout", "--tree", "case.json"], pass)["scenes"]["case"].clone()
    };
    let report = audit(&baseline, false);
    let f = &report["findings"][0];
    assert_eq!(f["kind"], "possible_occlusion");
    assert_eq!(f["key"], "venus-btn-9");
    assert_eq!(f["details"]["owner"], "venus-thumb-card");
    assert_eq!(f["details"]["other"], "venus-inspector");
    assert_eq!(f["details"]["intersection"][3], 46.0);
    assert_eq!(f["details"]["confidence"], "likely");
    for (prop, value) in [
        ("rect", json!([238, 340, 564, 120])),
        ("overlay", json!(true)),
        ("fill", json!("#171d2900")),
        ("opacity", json!(0.5)),
        ("floating", json!(true)),
        ("role", json!("dialog")),
        ("path", json!("root/card/map/tile/decoration")),
    ] {
        let mut changed = baseline.clone();
        changed["elements"][4][prop] = value;
        audit(&changed, true);
    }
    let mut reversed = baseline.clone();
    reversed["elements"].as_array_mut().unwrap().swap(3, 4);
    audit(&reversed, true);
    let mut scroll = baseline.clone();
    scroll["accessibility"] =
        json!({"role":"scroll-view","key":"venus-thumb-card","actions":["scroll-right"]});
    audit(&scroll, true);
    let mut partial = baseline.clone();
    partial["elements"][4]["rect"] = json!([630, 111, 170, 420]);
    assert_eq!(
        audit(&partial, false)["findings"][0]["details"]["confidence"],
        "low"
    );
    let mut native = baseline;
    native["elements"].as_array_mut().unwrap().pop();
    native["warnings"] = json!([
        "overflow: root/card/map/tile 216.1pt past its parent",
        "overflow: private text"
    ]);
    let warning = audit(&native, false);
    assert_eq!(warning["counts"]["rune_overflow"], 1);
    assert_eq!(warning["findings"][0]["details"]["overflow_pt"], 216.1);
}

#[test]
fn state_only_labels_are_scoped_and_never_echoed() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let group = |id: &str, label: &str| {
        json!({"role":"group","name":"Private group","children":[
            {"role":"switch","name":label,"key":id,"actions":["click","focus"],"states":["checked"]}
        ]})
    };
    let mut t = json!({"accessibility":{"role":"window","children":[group("sound","ON"),group("wifi","ON")]}});
    let args = ["audit", "accessibility", "--tree", "labels.json"];
    save(&p.join("labels.json"), &t);
    run(p, &args, true);
    t["accessibility"]["children"][0]["name"] = Value::Null;
    t["accessibility"]["children"][1]["name"] = Value::Null;
    save(&p.join("labels.json"), &t);
    let report = run(p, &args, false);
    assert_eq!(
        report["scenes"]["labels"]["counts"]["ambiguous_state_name"],
        2
    );
    assert_eq!(
        report["scenes"]["labels"]["findings"][0]["details"]["severity"],
        "low"
    );
    t["accessibility"]["children"][0]["children"][0]["name"] = json!("Private Wi-Fi");
    save(&p.join("labels.json"), &t);
    run(p, &args, true);
}

#[test]
fn capture_conditions_prevent_resolution_credit() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    for dir in ["before", "after"] {
        fs::create_dir(p.join(dir)).unwrap();
    }
    let mut before = tree();
    before["settle"] = json!("on");
    before["scene"] = json!("overview");
    before["accessibility"]["children"][0]["actions"] = json!(["click"]);
    let mut after = before.clone();
    after["settle"] = json!("off");
    after["accessibility"]["children"][0]["actions"] = json!(["click", "focus"]);
    save(&p.join("before/a.json"), &before);
    save(&p.join("after/a.json"), &after);
    let out = run(p, &["audit", "compare", "before", "after"], false);
    assert_eq!(out["scenes"]["a"]["capture_mismatch"], true);
    assert_eq!(out["resolved"], 0);
    assert_eq!(out["regressions"], 1);
    // With matching capture conditions, the repaired finding is credited as resolved.
    after["settle"] = json!("on");
    save(&p.join("after/a.json"), &after);
    let out = run(p, &["audit", "compare", "before", "after"], true);
    assert_eq!(out["scenes"]["a"]["capture_mismatch"], false);
    assert_eq!(out["resolved"], 1);
}

#[test]
fn grouping_retains_every_instance_and_incomparable_cases_never_count_as_fixes() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut t = tree();
    t["accessibility"]["children"][0]["actions"] = json!(["click"]);
    for i in 0..36 {
        save(&p.join(format!("case-{i}.json")), &t)
    }
    let report = run(p, &["audit", "all", "--tree", ".", "--group"], false);
    let group = &report["groups"][0];
    assert_eq!(group["count"], 36);
    for pair in group["instances"].as_array().unwrap() {
        let scene = pair[0].as_str().unwrap();
        let index = pair[1].as_u64().unwrap() as usize;
        assert_eq!(
            report["scenes"][scene]["findings"][index]["kind"],
            "missing_focus"
        );
    }
    save(&p.join("a.json"), &report);
    let regrouped = run(p, &["audit", "group", "a.json"], true);
    assert_eq!(regrouped["groups"], report["groups"]);
    let args = ["audit", "compare", "a.json", "b.json", "--reports"];
    save(&p.join("b.json"), &report);
    assert_eq!(run(p, &args, true)["resolved"], 0);
    let mut next = report;
    next["scenes"].as_object_mut().unwrap().remove("case-1");
    next["scenes"]["case-2"]["findings"] = json!([]);
    next["scenes"]["case-2"]["viewport"] = json!([820, 680]);
    next["findings"] = json!(34);
    save(&p.join("b.json"), &next);
    let diff = run(p, &args, false);
    assert_eq!(diff["only_in_before"], json!(["case-1"]));
    assert_eq!(diff["scenes"]["case-2"]["capture_mismatch"], true);
    assert_eq!(diff["resolved"], 0);
}

#[test]
fn passive_cells_and_clipped_scroll_content_are_not_covered_controls() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let t = json!({
        "viewport":[320,240],
        "accessibility":{"role":"window","children":[
            {"key":"files","role":"column-header","actions":["click"],"bounds":[0,0,70,32]},
            {"key":"files","role":"grid-cell","bounds":[0,32,70,32]},
            {"key":"list","role":"scroll-view","actions":["scroll-down"]}
        ]},
        "elements":[
            {"path":"root/header/files","key":"files","rect":[0,0,70,32],"role":"columnheader"},
            {"path":"root/row/files","key":"files","rect":[0,32,70,32],"role":"gridcell"},
            {"path":"root/list","key":"list","rect":[0,70,300,50]},
            {"path":"root/list/form","rect":[0,70,100,180],"fill":"#000000"},
            {"path":"root/list/form/send","rect":[0,140,70,32],"role":"button"},
            {"path":"root/list/panel","rect":[0,140,180,32],"fill":"#ffffff"}
        ]
    });
    save(&p.join("table.json"), &t);
    run(p, &["audit", "layout", "--tree", "table.json"], true);
}
