#![forbid(unsafe_code)]

mod audit;
mod diff;
mod doctor;
mod extras;
mod help;
mod inspect;
mod new;
mod options;
mod project;
mod samples;
mod source;
mod symbols;
mod trial;

use std::error::Error;
use std::path::Path;
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn script(root: &Path, file: &str, args: &[&str], target: Option<&Path>) -> Result<()> {
    let script = Path::new("scripts").join(file);
    if !root.join("factory.json").is_file() || !root.join(&script).is_file() {
        return Err(format!("missing {file} or factory.json. Run from a Rune Factory app that includes this command.").into());
    }
    let mut cmd = Command::new("pwsh");
    if let Some(target) = target {
        cmd.env("CARGO_TARGET_DIR", target);
    }
    let status = cmd
        .current_dir(root)
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(script)
        .args(args)
        .status()?;
    if !status.success() {
        return Err(format!("{file} failed ({status})").into());
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut words = args.iter().map(String::as_str).collect::<Vec<_>>();
    if let ["help", cmd] = words.as_slice() {
        return help::show(Some(cmd));
    }
    if words.len() > 1 && words[1..].iter().any(|s| matches!(*s, "--help" | "-h")) {
        return help::show(Some(words[0]));
    }
    help::validate_options(&words)?;
    let machine = options::flag(&mut words, "--json");
    if machine
        && !matches!(
            words.first().copied(),
            Some(
                "doctor"
                    | "discover"
                    | "adopt"
                    | "api"
                    | "upstream"
                    | "samples"
                    | "sample"
                    | "extras"
                    | "diff"
                    | "audit"
                    | "inspect"
                    | "verify"
            )
        )
    {
        return Err("this command does not support --json".into());
    }
    let root = source::app(Path::new("."));
    let app_script = |file: &str, args: &[&str]| script(&root, file, args, None);
    match words.as_slice() {
        [] | ["help" | "--help" | "-h"] => return help::show(None),
        ["--version" | "-V"] => println!("rf {}", env!("CARGO_PKG_VERSION")),
        ["doctor"] => doctor::check(machine)?,
        ["doctor" | "discover" | "adopt", args @ ..] => project::info(words[0], args, machine)?,
        ["audit", args @ ..] => audit::run(args, machine)?,
        ["inspect" | "verify", args @ ..] if args.contains(&"--tree") => {
            audit::capture(words[0], args, machine)?
        }
        [cmd @ ("check" | "verify"), args @ ..]
            if !root.join("factory.json").is_file()
                || args.contains(&"--manifest-path")
                || args.contains(&"--check-script") =>
        {
            project::gate(cmd, args, machine)?
        }
        ["verify", ..] if machine => return Err("verify --json requires --tree".into()),
        ["demo", options @ ..] => demo(options)?,
        ["new", name] => new::create(Path::new("."), name)?,
        ["extras"] => extras::show(None, machine)?,
        ["extras", id] => extras::show(Some(id), machine)?,
        ["samples", terms @ ..] => samples::list(terms, machine)?,
        ["sample", id] => samples::show(id, machine)?,
        ["api", name, options @ ..] => source::api(name, options, machine)?,
        ["upstream", options @ ..] => source::upstream(options, machine)?,
        ["trial", args @ ..] => trial::run(args)?,
        ["check"] => app_script("check.ps1", &["-Fast"])?,
        ["inspect", options @ ..] => inspect::show(&root, options, machine)?,
        ["verify"] => app_script("check.ps1", &[])?,
        ["verify", "--no-render"] => app_script("check.ps1", &["-NoRender"])?,
        ["verify", "--scene", scene]
            if scene.starts_with(|c: char| c.is_ascii_lowercase())
                && scene
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') =>
        {
            app_script("check.ps1", &["-Scene", scene])?
        }
        ["gallery"] => app_script("gallery.ps1", &[])?,
        ["package"] => app_script("package.ps1", &[])?,
        ["diff", args @ ..] => diff::run(args, machine)?,
        _ => return Err("invalid arguments. Run rf help or rf <command> --help".into()),
    }
    Ok(())
}

fn demo(options: &[&str]) -> Result<()> {
    let offline = options.last() == Some(&"--no-render");
    let name = match options.strip_suffix(&["--no-render"]).unwrap_or(options) {
        [] => "rune-demo",
        [name] => *name,
        _ => return Err("Usage: rf demo [name] [--no-render]".into()),
    };
    let path = Path::new(name);
    new::create(Path::new("."), name)?;
    let args = if offline {
        &["-NoRender"][..]
    } else {
        &["-Scene", "overview"][..]
    };
    if let Err(e) = script(path, "check.ps1", args, None) {
        return Err(format!(
            "{e}. Your project is in {name}. Run rf doctor and retry rf verify inside it."
        )
        .into());
    }
    if !offline {
        inspect::show(path, &["--scene", "overview"], false)?;
    }
    println!("Next, cd {name} and run rf gallery to browse the examples.");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rf: {error}");
            ExitCode::FAILURE
        }
    }
}
