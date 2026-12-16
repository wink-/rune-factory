//! Embed the index and source so lookup works outside the Factory checkout.
use super::Result;
use serde_json::Value;

fn source(name: &str) -> Result<&'static str> {
    macro_rules! modules {
        ($($file:literal),+) => {
            match name {
                $($file => Ok(include_str!(concat!("../../../components/rune-extras/src/", $file))),)+
                _ => Err(format!("Unregistered component source {name}").into()),
            }
        };
    }
    modules!(
        "design.rs",
        "shortcuts.rs",
        "shortcuts/catalog.rs",
        "shortcuts/panel.rs",
        "grid.rs",
        "grid/window.rs",
        "grid/search.rs",
        "grid/layout.rs",
        "query.rs",
        "form.rs",
        "tree.rs",
        "dock.rs",
        "palette.rs",
        "sheet.rs",
        "plan.rs",
        "workflow.rs",
        "kanban.rs",
        "tags.rs",
        "wizard.rs",
        "transfer.rs",
        "date_range.rs"
    )
}
fn catalog() -> Result<Value> {
    let mut index: Value = serde_json::from_str(include_str!("../../../components/catalog.json"))?;
    let pin: Value = serde_json::from_str(include_str!("../../../components/.rune-pin.json"))?;
    index["rev"] = pin["rev"].clone();
    let mark = |item: &mut Value| {
        item["rev"] = pin["rev"].clone();
        item["requires"] = serde_json::json!(["rune", "rune-kit-core", "rune-extras-core"]);
        item["host_crate"] = "rune-extras".into();
    };
    mark(&mut index["design"]);
    mark(&mut index["shortcuts"]);
    for item in index["components"]
        .as_array_mut()
        .ok_or("Invalid component catalog")?
    {
        mark(item)
    }
    Ok(index)
}
pub fn show(id: Option<&str>, machine: bool) -> Result<()> {
    let index = catalog()?;
    let entries = index["components"]
        .as_array()
        .ok_or("Invalid component catalog")?;
    if let Some(id) = id {
        let mut entry = entries
            .iter()
            .chain([&index["design"], &index["shortcuts"]])
            .find(|e| e["id"] == id)
            .ok_or_else(|| format!("Unknown component {id}. Run rf extras to list IDs."))?
            .clone();
        let code = source(entry["source"].as_str().ok_or("Missing source")?)?;
        let mut modules = std::collections::BTreeMap::new();
        if let Some(files) = entry["modules"].as_array() {
            for path in files {
                let name = path.as_str().ok_or("Invalid module")?;
                modules.insert(name.to_owned(), source(name)?);
            }
        }
        if machine {
            if !modules.is_empty() {
                entry["sources"] = serde_json::to_value(modules)?;
            }
            entry["rev"] = index["rev"].clone();
            entry["code"] = code.into();
            println!("{entry}");
        } else {
            eprintln!(
                "Rune {} · rune-extras · requires {}",
                entry["rev"], entry["requires"]
            );
            println!("{code}");
            for (name, contents) in modules {
                println!("\n// {name}\n{contents}");
            }
        }
    } else if machine {
        println!("{index}");
    } else {
        println!(
            "Rune Extras   components/rune-extras   {}   requires rune-kit-core and rune-extras-core",
            index["rev"].as_str().unwrap_or_default()
        );
        for entry in [&index["design"], &index["shortcuts"]]
            .into_iter()
            .chain(entries)
        {
            println!(
                "{:<12} {:<20} {}",
                entry["id"].as_str().unwrap_or_default(),
                entry["api"].as_str().unwrap_or_default(),
                entry["features"].as_str().unwrap_or_default()
            );
        }
        println!(
            "rf extras <id> prints a module. Use the crate for its dependencies and shared models."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn index_matches_embedded_modules_and_controls() {
        let index = catalog().unwrap();
        let mut ids = HashSet::new();
        let mut scenes = HashSet::new();
        for e in index["components"].as_array().unwrap() {
            assert!(ids.insert(e["id"].as_str().unwrap()));
            let code = source(e["source"].as_str().unwrap()).unwrap();
            let api = e["api"].as_str().unwrap().split(['<', ':']).next().unwrap();
            assert!(code.contains(&format!("pub struct {api}")));
            if let Some(modules) = e["modules"].as_array() {
                for module in modules {
                    assert!(!source(module.as_str().unwrap()).unwrap().is_empty());
                }
            }
            for scene in e["scenes"].as_array().unwrap() {
                let name = scene.as_str().unwrap();
                assert!(scenes.insert(name) && index["controls"][name].is_object());
            }
        }
        assert_eq!(scenes.len(), index["controls"].as_object().unwrap().len());
        assert_eq!(ids.len(), 15);
        let keys = &index["shortcuts"];
        assert!(
            source(keys["source"].as_str().unwrap())
                .unwrap()
                .contains("pub struct Shortcuts")
        );
        for file in keys["modules"].as_array().unwrap() {
            assert!(!source(file.as_str().unwrap()).unwrap().is_empty());
        }
        assert_eq!(index["design"]["id"], "design");
        assert!(
            source(index["design"]["source"].as_str().unwrap())
                .unwrap()
                .contains("pub struct Design")
        );
        assert_eq!(index["design"]["consumers"].as_array().unwrap().len(), 5);
        assert!(show(Some("missing"), false).is_err());
    }
}
