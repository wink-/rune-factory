use crate::Result;
use std::fs;
use std::path::Path;

// Allowlist the source files. No target directory, verification output or local secrets.
macro_rules! template {
    ($($file:literal),+ $(,)?) => {
        &[$(($file, include_str!(concat!("../../../templates/desktop-app/", $file)))),+]
    };
}

pub(crate) const FILES: &[(&str, &str)] = template![
    ".gitignore",
    "AGENTS.md",
    "CHANGELOG.md",
    "LICENSE",
    "README.md",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "factory.json",
    "gallery.json",
    "scripts/check.ps1",
    "scripts/gallery.html",
    "scripts/gallery.ps1",
    "scripts/layout.ps1",
    "scripts/package.ps1",
    "scripts/archive.ps1",
    "scripts/common.ps1",
    "scripts/scenes.ps1",
    "crates/pulse-cli/Cargo.toml",
    "crates/pulse-cli/src/main.rs",
    "crates/pulse-core/Cargo.toml",
    "crates/pulse-core/src/lib.rs",
    "crates/pulse-studio/Cargo.toml",
    "crates/pulse-studio/Cargo.lock",
    "crates/pulse-studio/.rune-pin.json",
    "crates/pulse-studio/build.rs",
    "crates/pulse-studio/examples/minimal.rs",
    "crates/pulse-studio/examples/gallery/main.rs",
    "crates/pulse-studio/examples/gallery/library.rs",
    "crates/pulse-studio/examples/gallery/activity.rs",
    "crates/pulse-studio/examples/gallery/datatable.rs",
    "crates/pulse-studio/examples/gallery/trend.rs",
    "crates/pulse-studio/examples/gallery/preferences.rs",
    "crates/pulse-studio/examples/gallery/tests.rs",
    "crates/pulse-studio/src/lib.rs",
    "crates/pulse-studio/src/main.rs",
    "crates/pulse-studio/src/components.rs",
    "crates/pulse-studio/src/theme.rs",
    "crates/pulse-studio/src/views.rs",
    "crates/pulse-studio/tests/ui_bounds.rs",
    "crates/pulse-studio/tests/accessibility.rs",
    "crates/pulse-studio/tests/focus_recovery.rs",
    "crates/pulse-studio/tests/support/mod.rs",
];

fn valid(name: &str) -> bool {
    let reserved = ["con", "prn", "aux", "nul", "com0", "lpt0"];
    let device = (name.starts_with("com") || name.starts_with("lpt"))
        && name.len() == 4
        && name.as_bytes()[3].is_ascii_digit();
    !device
        && !reserved.contains(&name)
        && name.len() <= 40
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

pub fn create(parent: &Path, name: &str) -> Result<()> {
    if !valid(name) {
        return Err(
            "use a non-reserved lowercase app name up to 40 characters, e.g. desk-monitor".into(),
        );
    }
    let dest = parent.join(name);
    fs::create_dir(&dest).map_err(|err| format!("cannot create {}: {err}", dest.display()))?;
    let title = name
        .split('-')
        .map(|part| format!("{}{}", part[..1].to_ascii_uppercase(), &part[1..]))
        .collect::<Vec<_>>()
        .join(" ");
    let ident = name.replace('-', "_");
    for &(file, content) in FILES {
        let path = dest.join(file.replace("pulse-", &format!("{name}-")));
        fs::create_dir_all(path.parent().expect("template file has a parent"))?;
        // Only replace the sample's crate names, title and config field.
        let body = content
            .replace("pulse_", &format!("{ident}_"))
            .replace("pulse-", &format!("{name}-"))
            .replace("\"pulse\"", &format!("\"{name}\""))
            .replace("Pulse", &title);
        fs::write(path, body)?;
    }
    println!("Created {name}. Run 'cd {name}' then 'rf check' or 'rf verify'.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_and_windows_devices() {
        for bad in [
            "", "a/b", "..", "a\\b", "bad name", "a--b", "-abc", "abc-", "1app", "con", "lpt2",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        assert!(valid("board-2"));
    }

    #[test]
    fn renames_crates_and_refuses_to_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "desk-watch").unwrap();
        let dest = dir.path().join("desk-watch");
        assert_eq!(
            fs::read_to_string(dest.join("LICENSE")).unwrap(),
            include_str!("../../../LICENSE")
        );
        let main = dest.join("crates/desk-watch-studio/src/main.rs");
        let body = fs::read_to_string(&main).unwrap();
        assert!(body.contains("desk_watch_studio"));
        assert!(
            fs::read_to_string(dest.join("crates/desk-watch-studio/src/lib.rs"))
                .unwrap()
                .contains("Desk Watch")
        );
        fs::write(&main, "preserve").unwrap();
        assert!(create(dir.path(), "desk-watch").is_err());
        assert_eq!(fs::read_to_string(main).unwrap(), "preserve");
    }
}
