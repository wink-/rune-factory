#![forbid(unsafe_code)]

mod diff;
mod doctor;
mod extras;
mod inspect;
mod new;
mod samples;
mod source;
mod trial;

use std::error::Error;
use std::path::Path;
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "Rune Factory
  rf doctor [--json]                    Check local build tools and the Rune revision
  rf demo [name] [--no-render]           Create and verify a starter (default rune-demo)
  rf new <app-name>                     Create a new directory in the current folder
  rf samples [words...]                 Search bundled examples by component or task
  rf sample <id>                        Print the bundled Rust source to stdout
  rf extras [id]                        List Rune Extras or print a UI module
  rf api <identifier> [revision]        Find exact source lines in Cargo's Rune checkout
  rf upstream [revision]                Compare a pin with upstream dev (network)
  rf trial <40-digit-commit>            Test two fresh starters under build/upstream
  rf check                              Test core and CLI, including offline replay
  rf verify [--no-render | --scene ID]  Check Studio and render all or selected scenes
  rf inspect [--scene ID] [--key KEY]   Read declared controls from verified scenes
  rf gallery                            Test examples and build an offline HTML guide
  rf diff <baseline-dir> <current-dir>  Compare PNG pixels for matching scene sets
  rf package                            Verify and package a Windows release

Revision defaults to the app's lock or the bundled pin outside a project.
Use --manifest-path <Studio Cargo.toml> or --rev <40-digit-commit> to override.
Append --json to doctor, inspect, samples, sample, extras, api or upstream for structured output.
Run app scripts from a trusted Factory project root. Trial builds upstream code.";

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
    let machine = words.last() == Some(&"--json");
    if machine {
        if !matches!(
            words.first(),
            Some(&("api" | "doctor" | "extras" | "inspect" | "samples" | "sample" | "upstream"))
        ) {
            return Err(
                "--json is available for api, doctor, extras, inspect, samples, sample and upstream".into(),
            );
        }
        words.pop();
    }
    let root = source::app(Path::new("."));
    let app_script = |file: &str, args: &[&str]| script(&root, file, args, None);
    match words.as_slice() {
        [] | ["help" | "--help" | "-h"] => println!("{HELP}"),
        ["--version" | "-V"] => println!("rf {}", env!("CARGO_PKG_VERSION")),
        ["doctor"] => doctor::check(machine)?,
        ["demo", options @ ..] => demo(options)?,
        ["new", name] => new::create(Path::new("."), name)?,
        ["extras"] => extras::show(None, machine)?,
        ["extras", id] => extras::show(Some(id), machine)?,
        ["samples", terms @ ..] => samples::list(terms, machine)?,
        ["sample", id] => samples::show(id, machine)?,
        ["api", name, options @ ..] => source::api(name, options, machine)?,
        ["upstream", options @ ..] => source::upstream(options, machine)?,
        ["trial", sha] => trial::run(sha)?,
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
        ["diff", baseline, candidate] => diff::compare(Path::new(baseline), Path::new(candidate))?,
        _ => return Err(format!("invalid arguments\n{HELP}").into()),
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
