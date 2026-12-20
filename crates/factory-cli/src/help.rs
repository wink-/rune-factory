//! One registry for top-level and command-specific help. Help never dispatches a command.
use crate::Result;

const COMMANDS: &[(&str, &str, &str)] = &[
    (
        "doctor",
        "[--project [DIR] | --manifest-path FILE] [--bin NAME] [--json]",
        "Check Factory prerequisites. Project mode reports the app lock, available binaries and compatibility separately.",
    ),
    (
        "discover",
        "[DIR] [--manifest-path FILE] [--bin NAME] [--json]",
        "Read frozen Cargo metadata and source, including excluded UI workspaces. Never runs the app or scripts.",
    ),
    (
        "adopt",
        "[--dry-run] [--manifest-path FILE] [--bin NAME] [--json]",
        "Preview or create .rune-factory.json in the current directory. Never changes Cargo files or overwrites a profile.",
    ),
    (
        "demo",
        "[name] [--no-render]",
        "Create and verify a dashboard in a fresh directory.",
    ),
    (
        "new",
        "<name>",
        "Create an editable desktop starter in a fresh directory.",
    ),
    (
        "samples",
        "[words...] [--json]",
        "Search bundled examples by component, source or task, e.g. rf samples accessibility.",
    ),
    (
        "sample",
        "<id> [--json]",
        "Print a Rust module and its prerequisites, e.g. rf sample accessibility.",
    ),
    (
        "extras",
        "[id] [--json]",
        "List components or print a UI module with Rune and Kit requirements.",
    ),
    (
        "api",
        "<identifier|Type::member|Type --methods|--diff SHA..SHA> [--include-docs] [--manifest-path FILE | --rev SHA] [--crate NAME] [--limit N] [--json]",
        "Search the locked checkout. Identifier lookup accepts --include-docs. Compare public declarations with rf api --diff SHA..SHA [--crate rune] [--limit N] [--json]. Use full SHAs.",
    ),
    (
        "upstream",
        "[--manifest-path FILE | --rev SHA] [--json]",
        "Compare the local pin with Rune dev over the network.",
    ),
    (
        "trial",
        "<40-digit-commit> [--starter-patch FILE]\nrf trial --compare BEFORE AFTER",
        "Build and compare two copies of the starter using trusted dependency code. --starter-patch applies a `git diff` of templates/desktop-app to the candidate before it is repinned, for a pin that needs changes in the starter. --compare takes two app folders that were built earlier, each with build/evidence.json, build/gallery.json and their PNGs, and compares them without a build. Across two pins the comparison is a report to read: any changed pixel fails it.",
    ),
    (
        "check",
        "[--manifest-path FILE] [--bin NAME] [--check-script FILE]",
        "Factory fast gate or locked Cargo check for a trusted existing app. Only an explicitly specified native PowerShell script is executed on existing apps.",
    ),
    (
        "verify",
        "[--no-render | --scene ID] [--manifest-path FILE] [--bin NAME] [--check-script FILE] [--tree FILE_OR_DIR] [--group] [--json]",
        "Run the Factory gate or existing-app locked tests. --tree instead audits saved captures without a build. --json is available for captures. No automatic GUI probes. Before tests or native scripts review constructors, profile and schema writes, devices, services and child processes. Run with disposable app data, e.g. python scripts/isolated_test.py -- rf verify --manifest-path UI/Cargo.toml. See docs/existing-apps.md.",
    ),
    (
        "inspect",
        "[--scene ID] [--key KEY] [--tree FILE_OR_DIR] [--json]",
        "Read verified controls or a saved Rune tree. Raw names, values and text stay private.",
    ),
    (
        "audit",
        "<accessibility|layout|contrast|all> --tree FILE_OR_DIR [--scene ID] [--group] [--json]\nrf audit compare BEFORE AFTER [--reports] [--json]\nrf audit group REPORT [--json]",
        "Audit offline trees. Compare tree directories or use --reports for two audit all JSON files. Use --group for per-key counts and scene references. Preview trusted capture batches with python scripts/rune_capture.py --help. Exit 1 on findings or comparison regressions. No app execution.",
    ),
    (
        "gallery",
        "",
        "Test and render the generated app's component gallery.",
    ),
    (
        "diff",
        "<baseline-dir> <current-dir> [--intersection] [--json]",
        "Compare exact PNG pixels. Exit 1 for changes, resizes, missing pairs or errors. --intersection reports unmatched files without failing on them. At least one pair is required.",
    ),
    (
        "package",
        "",
        "Verify and package a trusted Factory app for Windows.",
    ),
];

/// Reject typos before dispatch, including in commands that accept positional paths.
pub fn validate_options(words: &[&str]) -> Result<()> {
    let Some((cmd, args)) = words.split_first() else {
        return Ok(());
    };
    let Some((_, usage, _)) = COMMANDS.iter().find(|c| c.0 == *cmd) else {
        return Ok(());
    };
    for option in args.iter().filter(|word| word.starts_with('-')) {
        if !usage
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .any(|v| v == *option)
        {
            return Err(
                format!("unknown option {option} for {cmd}. Usage: rf {cmd} {usage}").into(),
            );
        }
    }
    Ok(())
}

pub fn show(command: Option<&str>) -> Result<()> {
    if let Some(cmd) = command {
        let (_, usage, details) = COMMANDS
            .iter()
            .find(|e| e.0 == cmd)
            .ok_or("unknown command")?;
        println!("rf {cmd} {usage}\n{details}");
    } else {
        println!("Rune Factory {}\n", env!("CARGO_PKG_VERSION"));
        for (cmd, usage, _) in COMMANDS {
            println!("  rf {cmd} {usage}");
        }
        println!(
            "\nRun rf <command> --help for details. Use project commands only with trusted code."
        );
    }
    Ok(())
}
