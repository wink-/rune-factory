use crate::{Result, new, source};
use serde_json::{Value, json};

fn catalog() -> Value {
    let mut index: Value =
        serde_json::from_str(include_str!("../../../templates/desktop-app/gallery.json")).unwrap();
    let items = index["samples"].as_array_mut().unwrap();
    for item in items.iter_mut() {
        item["requires"] = json!(["rune", "rune-kit-core"]);
        item["rev"] = source::bundled().into();
    }
    items.push(json!({
        "id":"accessibility",
        "title":"Keyboard and AccessKit test without Kit",
        "tags":"accessibility focus tab switch live region raw rune keyboard",
        "source":"tests/accessibility.rs",
        "scenes":[],
        "requires":["rune"],
        "features":["accessibility"],
        "rev":source::bundled(),
        "tested_revisions":[source::bundled(),"dbe04be337a7072e7ed16dee5e01a266c13c2b87"]
    }));
    items.push(json!({
        "id":"focus-recovery",
        "title":"Keyboard traversal, scroll reveal and validation without Kit",
        "tags":"focus keyboard tab shift scroll reveal invalid edit recovery",
        "source":"tests/focus_recovery.rs",
        "scenes":[],
        "requires":["rune"],
        "rev":source::bundled(),
        "tested_revisions":[source::bundled()]
    }));
    index
}

fn code(sample: &Value) -> Result<&'static str> {
    let path = format!("crates/pulse-studio/{}", sample["source"].as_str().unwrap());
    new::FILES
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, text)| *text)
        .ok_or_else(|| format!("missing embedded {path}").into())
}

fn matches_query(sample: &Value, terms: &[&str]) -> Result<bool> {
    let index = format!("{} {}", sample, code(sample)?).to_lowercase();
    Ok(terms.iter().flat_map(|t| t.split_whitespace()).all(|term| {
        if sample["id"]
            .as_str()
            .is_some_and(|id| id.eq_ignore_ascii_case(term))
        {
            return true;
        }
        let prefix = term.to_lowercase();
        index
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|word| word.starts_with(&prefix))
    }))
}

pub fn list(terms: &[&str], machine: bool) -> Result<()> {
    let data = catalog();
    let mut matches = Vec::new();
    for sample in data["samples"].as_array().unwrap() {
        if matches_query(sample, terms)? {
            matches.push(sample);
        }
    }
    if machine {
        println!("{}", json!({"rev":source::bundled(),"samples":matches}));
    } else {
        println!(
            "Bundled Rune {} · rf sample <id> prints Rust",
            source::bundled()
        );
        for sample in &matches {
            println!(
                "{:13} {}  {}\n              {}",
                sample["id"].as_str().unwrap(),
                sample["title"].as_str().unwrap(),
                sample["requires"],
                sample["tags"].as_str().unwrap()
            );
        }
        if matches.is_empty() {
            println!("No matching samples. Try rf samples or rf api <identifier>.");
        }
    }
    Ok(())
}

pub fn show(id: &str, machine: bool) -> Result<()> {
    let data = catalog();
    let sample = data["samples"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .ok_or("unknown example. Run rf samples for available IDs.")?;
    let text = code(sample)?;
    if machine {
        println!(
            "{}",
            json!({"rev":source::bundled(),"sample":sample,"code":text})
        );
    } else {
        eprintln!(
            "Rune {} · {} · requires {}",
            source::bundled(),
            sample["source"].as_str().unwrap(),
            sample["requires"]
        );
        print!("{text}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn matches_source_identifiers_without_matching_inside_words() {
        let data = catalog();
        let find = |id: &str| {
            data["samples"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id)
                .unwrap()
        };
        assert!(matches_query(find("focus-recovery"), &["focus-recovery"]).unwrap());
        assert!(matches_query(find("activity"), &["TABLE", "on_sort"]).unwrap());
        assert!(!matches_query(find("library"), &["table"]).unwrap());
        assert!(matches_query(find("library"), &["empty textinp"]).unwrap());
    }

    #[test]
    fn catalog_covers_every_scene_and_ships_real_modules() {
        let data = catalog();
        let mut ids = BTreeSet::new();
        let mut scenes = BTreeSet::new();
        for item in data["samples"].as_array().unwrap() {
            assert!(ids.insert(item["id"].as_str().unwrap()));
            assert!(code(item).unwrap().contains("fn "));
            let pages = item["scenes"].as_array().unwrap();
            assert_eq!(
                pages.is_empty(),
                matches!(
                    item["id"].as_str(),
                    Some("accessibility" | "focus-recovery")
                )
            );
            scenes.extend(pages.iter().map(|s| s.as_str().unwrap()));
        }
        let expected = [&data, &data["minimal"]]
            .into_iter()
            .flat_map(|group| group["scenes"].as_array().unwrap())
            .map(|s| s.as_str().unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(scenes, expected);
    }
}
