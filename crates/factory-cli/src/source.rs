//! Resolve the application's revision before consulting any examples or APIs.
use crate::Result;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const REPO: &str = "https://github.com/anomalyco/rune";
const PIN: &str = include_str!("../../../templates/desktop-app/crates/pulse-studio/.rune-pin.json");

pub fn revision(value: &str) -> Result<String> {
    if value.len() != 40 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("expected a full 40-digit Rune git commit".into());
    }
    Ok(value.to_ascii_lowercase())
}

pub fn bundled() -> String {
    serde_json::from_str::<Value>(PIN).unwrap()["rev"]
        .as_str()
        .unwrap()
        .to_string()
}

pub fn app(root: &Path) -> PathBuf {
    if root.join("templates/desktop-app/factory.json").is_file() {
        root.join("templates/desktop-app")
    } else {
        root.to_owned()
    }
}

pub fn read(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn current_manifest() -> Result<Option<PathBuf>> {
    for dir in env::current_dir()?.ancestors() {
        if let Some((file, _)) = crate::project::adopted(dir)? {
            return Ok(Some(file));
        }
        let base = app(dir);
        if base.join("factory.json").is_file() {
            let config = read(&base.join("factory.json"))?;
            let name = config["name"].as_str().ok_or("missing app name")?;
            if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err("invalid app name".into());
            }
            return Ok(Some(base.join(format!("crates/{name}-studio/Cargo.toml"))));
        }
        if dir.join("Cargo.toml").is_file()
            && (dir.join(".rune-pin.json").exists() || dir.join("Cargo.lock").is_file())
        {
            return Ok(Some(dir.join("Cargo.toml")));
        }
    }
    Ok(None)
}

pub fn locked_revision(lock: &str) -> Result<String> {
    let mut ids = std::collections::BTreeSet::new();
    for pkg in lock.split("[[package]]").skip(1) {
        if !pkg.lines().any(|line| line.trim() == "name = \"rune\"") {
            continue;
        }
        for line in pkg.lines().map(str::trim) {
            if let Some(source) = line
                .strip_prefix("source = \"git+")
                .and_then(|s| s.strip_suffix('"'))
                && let Some((url, rev)) = source.rsplit_once('#')
                && url.split('?').next().unwrap_or("").trim_end_matches(".git") == REPO
            {
                ids.insert(revision(rev)?);
            }
        }
    }
    if ids.len() != 1 {
        return Err("expected one locked anomalyco/rune git source. Specify the Studio Cargo.toml with --manifest-path or an explicit --rev SHA".into());
    }
    Ok(ids.pop_first().unwrap())
}

pub fn resolve(args: &[&str]) -> Result<String> {
    let manifest = match args {
        ["--rev", sha] => return revision(sha),
        ["--manifest-path", file] => PathBuf::from(file),
        [] => match current_manifest()? {
            Some(m) => m,
            None => return Ok(bundled()),
        },
        _ => return Err("use --manifest-path <Cargo.toml> or --rev <sha>".into()),
    };
    let manifest = manifest
        .canonicalize()
        .map_err(|e| format!("{}: {e}", manifest.display()))?;
    let metadata = metadata(&manifest)?;
    let root = Path::new(
        metadata["workspace_root"]
            .as_str()
            .ok_or("no Cargo workspace root")?,
    );
    let pin = workspace_pin(root);
    if args.is_empty()
        && pin.is_err()
        && !root.join(".rune-pin.json").exists()
        && !metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|p| {
                p["dependencies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|d| d["name"] == "rune")
            })
        && let Ok(sha) = crate::project::excluded_pin(root)
    {
        return Ok(sha);
    }
    pin
}

pub fn metadata(manifest: &Path) -> Result<Value> {
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--no-deps",
            "--frozen",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(manifest)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub fn workspace_pin(root: &Path) -> Result<String> {
    let lock = root.join("Cargo.lock");
    let sha = locked_revision(
        &fs::read_to_string(&lock).map_err(|e| format!("{}: {e}", lock.display()))?,
    )?;
    let pin = root.join(".rune-pin.json");
    if pin.exists() && read(&pin)?["rev"] != sha {
        return Err(
            "Cargo.lock and .rune-pin.json disagree. Run rune pins check in Studio.".into(),
        );
    }
    Ok(sha)
}

pub fn checkout(sha: &str) -> Result<PathBuf> {
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|s| PathBuf::from(s).join(".cargo"))
        })
        .ok_or("cannot determine Cargo home")?;
    let cache = home.join("git").join("checkouts");
    for repo in fs::read_dir(&cache).into_iter().flatten().flatten() {
        if !repo.file_name().to_string_lossy().starts_with("rune-") {
            continue;
        }
        for entry in fs::read_dir(repo.path())? {
            let path = entry?.path();
            if !path.join("crates/rune/src/lib.rs").is_file() {
                continue;
            }
            let head = Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["rev-parse", "HEAD"])
                .output()?;
            if head.status.success() && String::from_utf8_lossy(&head.stdout).trim() == sha {
                return Ok(path);
            }
        }
    }
    Err(format!(
        "Rune {sha} is not checked out under {}. Run cargo fetch --locked in the UI workspace.",
        cache.display()
    )
    .into())
}

pub fn upstream(args: &[&str], machine: bool) -> Result<()> {
    let pin = resolve(args)?;
    let output = Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["ls-remote", "--exit-code", REPO, "refs/heads/dev"])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cannot read Rune dev: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let sha = revision(
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            .unwrap_or(""),
    )?;
    let compare = format!("{REPO}/compare/{pin}...{sha}");
    if machine {
        println!(
            "{}",
            json!({"pin":pin,"dev":sha,"same":pin==sha,"compare":compare,"bundled":bundled()})
        );
    } else {
        println!("App pin  {pin}\nRune dev {sha}");
        if pin == sha {
            println!("Current with upstream dev.")
        } else {
            println!("{compare}\nTest the bundled starter separately with rf trial {sha}");
        }
    }
    Ok(())
}

fn rank(line: &str, name: &str) -> u8 {
    let line = line.trim();
    if line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') {
        return 4;
    }
    if [
        "struct ", "enum ", "fn ", "trait ", "type ", "const ", "mod ",
    ]
    .iter()
    .any(|word| line.contains("pub ") && line.contains(&format!("{word}{name}")))
    {
        0
    } else if line.starts_with('[') && line.contains("=>") || line.starts_with(&format!("{name}("))
    {
        1
    } else if line.starts_with("pub use") {
        2
    } else {
        3
    }
}

pub fn api(name: &str, options: &[&str], machine: bool) -> Result<()> {
    let mut args = options.to_vec();
    let limit = crate::options::limit(&mut args)?;
    let krate = crate::options::value(&mut args, "--crate")?;
    let methods = crate::options::flag(&mut args, "--methods");
    if methods || name.contains("::") || name == "--diff" {
        return crate::symbols::run(
            name,
            &args,
            methods,
            limit,
            krate.unwrap_or("rune"),
            machine,
        );
    }
    let include_docs = crate::options::flag(&mut args, "--include-docs");
    if name.is_empty()
        || name.len() > 100
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err("use one Rust identifier, e.g. rf api TextInput or rf api on_press".into());
    }
    let pin = resolve(&args)?;
    let scope = match krate {
        Some(k) => format!("crates/{}/src/*.rs", crate::symbols::crate_name(k)?),
        None => "crates/rune*/src/*.rs".to_owned(),
    };
    let dir = checkout(&pin)?;
    // Search committed objects, so local edits in a shared cache cannot change results.
    let output = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args([
            "grep",
            "--no-color",
            "-n",
            "-w",
            "-I",
            "-F",
            "-e",
            name,
            &pin,
            "--",
            &scope,
        ])
        .args(krate.is_none().then_some("examples/*.rs"))
        .output()?;
    if !output.status.success() && output.status.code() != Some(1) {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    let contents = String::from_utf8_lossy(&output.stdout);
    let mut hits = Vec::new();
    for line in contents.lines() {
        let mut pieces = line.splitn(4, ':');
        let (Some(_), Some(path), Some(number), Some(code)) =
            (pieces.next(), pieces.next(), pieces.next(), pieces.next())
        else {
            continue;
        };
        if !include_docs && rank(code, name) == 4 {
            continue;
        }
        let kind = if path.starts_with("examples/") {
            "example"
        } else if path.contains("test") {
            "test"
        } else {
            "source"
        };
        hits.push((
            kind,
            rank(code, name),
            path,
            number.parse::<usize>()?,
            code.trim(),
        ));
    }
    if hits.is_empty() {
        return Err(format!("no exact matches for {name} in Rune {pin}").into());
    }
    hits.sort();
    let mut results = Vec::new();
    for (kind, default) in [("source", 6), ("example", 4), ("test", 2)] {
        let remaining = limit.map_or(default, |n| n.saturating_sub(results.len()));
        for (_, _, path, line, text) in hits.iter().filter(|hit| hit.0 == kind).take(remaining) {
            let snippet: String = text.chars().take(230).collect();
            results.push(json!({"kind":kind,"path":path,"line":line,"code":snippet,"url":format!("{REPO}/blob/{pin}/{path}#L{line}")}));
        }
    }
    if machine {
        println!(
            "{}",
            json!({"rev":pin,"root":dir,"total":hits.len(),"matches":results})
        );
    } else {
        println!("Rune {pin} · {} hits\n{}", hits.len(), dir.display());
        for hit in results {
            println!(
                "{}:{}  {}",
                hit["path"].as_str().unwrap(),
                hit["line"],
                hit["code"].as_str().unwrap()
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_canonical_rune_and_rejects_ambiguous_locks() {
        let lock = include_str!("../../../templates/desktop-app/crates/pulse-studio/Cargo.lock");
        assert_eq!(locked_revision(lock).unwrap(), bundled());
        assert!(locked_revision(&lock.replace("anomalyco/rune", "someone/rune")).is_err());
        assert!(
            locked_revision(&format!(
                "{}\n{}",
                lock,
                lock.replace(&bundled(), &"a".repeat(40))
            ))
            .is_err()
        );
        assert!(revision("dev").is_err());
    }

    #[test]
    fn definition_beats_examples_or_comments() {
        assert!(rank("pub struct El {", "El") < rank("/// # pub struct El;", "El"));
        assert!(rank("pub struct Table {", "Table") < rank("Table::new(", "Table"));
        assert!(rank("[set] width(w: f32) => size;", "width") < rank("/// width", "width"));
    }
}
