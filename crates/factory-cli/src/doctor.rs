//! Probe installed tools without building an app or downloading a toolchain.
use crate::{Result, source};
use serde_json::{Value, json};
use std::process::Command;

fn version(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .next()?
        .trim()
        .to_owned();
    (!line.is_empty()).then_some(line)
}

fn meets_minimum(value: &str, min: (u32, u32)) -> bool {
    let Some(number) = value.split_whitespace().nth(1) else {
        return false;
    };
    let mut parts = number.split('.').map(str::parse::<u32>);
    matches!((parts.next(),parts.next()),(Some(Ok(a)),Some(Ok(b))) if (a,b)>=min)
}

fn rune_matches(value: &str, rev: &str) -> bool {
    value.split_whitespace().any(|part| {
        let sha = part.trim_matches(['(', ')']);
        sha.len() >= 7 && rev.starts_with(sha)
    })
}

fn row(tool: &str, found: Option<String>, valid: impl FnOnce(&str) -> bool, fix: &str) -> Value {
    let ok = found.as_deref().is_some_and(valid);
    json!({"tool":tool,"version":found,"ok":ok,"fix":(!ok).then_some(fix)})
}

pub fn check(machine: bool) -> Result<()> {
    let rev = source::bundled();
    let channel = include_str!("../../../rust-toolchain.toml")
        .lines()
        .find_map(|line| line.strip_prefix("channel = "))
        .ok_or("Missing toolchain channel")?
        .trim_matches('"');
    let rust_fix =
        format!("rustup toolchain install {channel} --profile minimal --component rustfmt,clippy");
    let mut checks = vec![
        row(
            "git",
            version("git", &["--version"]),
            |_| true,
            "Install Git and add it to PATH",
        ),
        row(
            "pwsh",
            version("pwsh", &["--version"]),
            |v| meets_minimum(v, (7, 3)),
            "Install PowerShell 7.3 or newer",
        ),
        row(
            "rustup",
            version("rustup", &["--version"]),
            |_| true,
            "Install Rustup and put its bin directory first on PATH",
        ),
    ];
    for tool in ["rustc", "cargo", "rustfmt", "clippy-driver"] {
        checks.push(row(
            tool,
            version("rustup", &["run", channel, tool, "--version"]),
            |_| true,
            &rust_fix,
        ));
    }
    checks.push(row(
        "rune",
        version("rune", &["--version"]),
        |v| rune_matches(v, &rev),
        &format!(
            "cargo install --locked --git https://github.com/anomalyco/rune --rev {rev} rune-cli"
        ),
    ));
    let ok = checks.iter().all(|item| item["ok"] == true);
    let rf = env!("CARGO_PKG_VERSION");
    if machine {
        println!(
            "{}",
            json!({"rf":rf,"ok":ok,"toolchain":channel,"rune":rev,"checks":checks})
        );
    } else {
        println!("Rune Factory {rf} · Rust {channel} · Rune {}", &rev[..12]);
        for item in checks {
            let label = if item["ok"] == true { "ok" } else { "check" };
            println!(
                "  {label:<6} {:<15} {}",
                item["tool"].as_str().unwrap(),
                item["version"].as_str().unwrap_or("unavailable")
            );
            if let Some(fix) = item["fix"].as_str() {
                println!("         {fix}");
            }
        }
    }
    if !ok {
        return Err("One or more tools need attention".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detect_wrong_revisions_and_minimum_shell() {
        assert!(!meets_minimum("PowerShell 7.2.9", (7, 3)));
        assert!(meets_minimum("PowerShell 7.10.0", (7, 3)));
        assert!(!meets_minimum("unknown", (7, 3)));
        let rev = source::bundled();
        assert!(rune_matches(&format!("rune 0.0.1 ({})", &rev[..12]), &rev));
        assert!(!rune_matches("rune 0.0.1 (badcafe)", &rev));
        assert!(!rune_matches("rune 0.0.1 ()", &rev));
        assert_eq!(row("git", None, |_| true, "get Git")["ok"], false);
    }
}
