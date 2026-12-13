//! Read only the public surface of the last successful scene verification.
//! Never execute project code or forward a raw tree, a dynamic name or a field value.
use super::{Result, source};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn tokens<'a>(field: &'a Value, allowed: &[&str]) -> Vec<&'a str> {
    field
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| allowed.contains(s))
        .collect()
}

fn project(
    config: &Value,
    report: &Value,
    scene: Option<&str>,
    key: Option<&str>,
) -> Result<Value> {
    let app = config["name"].as_str().ok_or("missing app name")?;
    if report["status"] != "passed"
        || report["app"] != app
        || !matches!(report["mode"].as_str(), Some("scene" | "full"))
    {
        return Err(
            "No successful scene capture for this app. Run rf verify or rf verify --scene ID."
                .into(),
        );
    }
    let mut scenes = BTreeMap::new();
    let names = config["scenes"]
        .as_array()
        .ok_or("missing scene contract")?;
    for item in report["scenes"]
        .as_array()
        .ok_or("missing scene evidence")?
    {
        let id = item["scene"].as_str().ok_or("missing scene name")?;
        if scene.is_some_and(|wanted| wanted != id) {
            continue;
        }
        if !names.iter().any(|name| name == id) {
            return Err("Scene contract changed. Run rf verify.".into());
        }
        // Match Test-SceneLayout precedence. Ignore geometry-only keys and undeclared data.
        let mut declared = BTreeMap::new();
        for group in [&config["controls"], &config["byScene"][id]] {
            if let Some(map) = group.as_object() {
                declared.extend(map);
            }
        }
        let mut controls = BTreeMap::new();
        for (control, role) in declared {
            let node = &item["controls"][control];
            if role.as_str().is_none() || node["role"] != *role {
                return Err(format!(
                    "{id} > {control} no longer matches the contract. Run rf verify."
                )
                .into());
            }
            if key.is_some_and(|wanted| wanted != control) {
                continue;
            }
            let actions = tokens(
                &node["actions"],
                &[
                    "click",
                    "focus",
                    "set-value",
                    "increment",
                    "decrement",
                    "expand",
                    "collapse",
                    "show-context-menu",
                    "scroll-into-view",
                    "set-text-selection",
                    "replace-selected-text",
                ],
            );
            let states = tokens(
                &node["states"],
                &[
                    "checked",
                    "unchecked",
                    "mixed",
                    "selected",
                    "expanded",
                    "collapsed",
                    "disabled",
                    "focused",
                    "pressed",
                    "busy",
                    "read-only",
                    "required",
                    "invalid",
                ],
            );
            controls.insert(
                control,
                json!({"role":role,"actions":actions,"states":states}),
            );
        }
        if key.is_some() && controls.is_empty() {
            continue;
        }
        if scenes.insert(id, controls).is_some() {
            return Err("Duplicate scene in evidence. Run rf verify.".into());
        }
    }
    if scenes.is_empty() {
        return Err("No matching scene or declared control in this capture. Run rf verify to capture all scenes.".into());
    }
    Ok(json!({"app":app,"source":"verified-scenes","scenes":scenes}))
}

pub fn show(root: &Path, options: &[&str], machine: bool) -> Result<()> {
    let (mut scene, mut key) = (None, None);
    for pair in options.chunks(2) {
        match pair {
            ["--scene", id] if scene.is_none() => scene = Some(*id),
            ["--key", id] if key.is_none() => key = Some(*id),
            _ => return Err("Usage: rf inspect [--scene ID] [--key KEY] [--json]".into()),
        }
    }
    if !root.join("factory.json").is_file() {
        return Err(
            "existing app: use rf inspect --tree <file or directory> [--key KEY] [--json]".into(),
        );
    }
    let config = source::read(&root.join("factory.json"))?;
    let path = root.join("build/evidence.json");
    if !path.is_file() {
        return Err("Missing build/evidence.json. Run rf verify.".into());
    }
    let result = project(&config, &source::read(&path)?, scene, key)?;
    if machine {
        println!("{result}");
    } else {
        println!("{} · last verified scenes", result["app"].as_str().unwrap());
        for (name, controls) in result["scenes"].as_object().unwrap() {
            println!("{name}");
            for (id, c) in controls.as_object().unwrap() {
                let tokens = |k: &str| {
                    c[k].as_array()
                        .unwrap()
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                println!(
                    "  {id:<22} {:<14} {:<16} {}",
                    c["role"].as_str().unwrap(),
                    tokens("states"),
                    tokens("actions")
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_declared_controls_and_known_tokens_leave_the_report() {
        let config = json!({"name":"demo","scenes":["main"],"controls":{"theme":"switch"},
            "byScene":{"main":{"query":"text-input"}}});
        let mut report = json!({"app":"demo","status":"passed","mode":"scene","scenes":[
            {"scene":"main","controls":{"theme":{"role":"switch","states":["checked","private"],"actions":["click","focus"]},
            "query":{"role":"text-input","name":"private","value":"private","actions":["set-value","private"]},
            "private":{"role":"button"}}}]});
        let out = project(&config, &report, None, None).unwrap();
        assert!(!out.to_string().contains("private"));
        assert_eq!(out["scenes"]["main"]["theme"]["states"], json!(["checked"]));
        assert_eq!(
            out["scenes"]["main"]["query"]["actions"],
            json!(["set-value"])
        );
        let one = project(&config, &report, Some("main"), Some("query")).unwrap();
        assert!(one["scenes"]["main"]["theme"].is_null());
        assert!(project(&config, &report, None, Some("private")).is_err());
        assert!(project(&config, &report, Some("other"), None).is_err());
        for (field, bad) in [("status", "failed"), ("app", "other"), ("mode", "offline")] {
            let mut invalid = report.clone();
            invalid[field] = bad.into();
            assert!(project(&config, &invalid, None, None).is_err());
        }
        report["scenes"][0]["controls"]["theme"]["role"] = "button".into();
        assert!(project(&config, &report, None, None).is_err());
    }
}
