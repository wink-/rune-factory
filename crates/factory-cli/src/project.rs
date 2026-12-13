//! Existing apps keep their native build and capture workflow. Discovery never runs it.
use crate::{
    Result,
    options::{finish, flag, value},
    source,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use syn::visit::Visit;

const PROFILE: &str = ".rune-factory.json";

pub fn adopted(root: &Path) -> Result<Option<(PathBuf, Option<String>)>> {
    let file = root.join(PROFILE);
    if !file.is_file() {
        return Ok(None);
    }
    let config = source::read(&file)?;
    if config["version"] != 1 {
        return Err("unknown adoption profile version".into());
    }
    let path = root.join(
        config["manifest"]
            .as_str()
            .ok_or("missing adopted manifest")?,
    );
    if !path.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("adopted manifest outside project".into());
    }
    let bin = match &config["bin"] {
        Value::Null => None,
        Value::String(b) => Some(b.clone()),
        _ => return Err("profile bin must be a name or null".into()),
    };
    Ok(Some((path, bin)))
}

pub fn excluded_pin(root: &Path) -> Result<String> {
    let report = discover(root, None, None)?;
    let app = single(&report)?;
    Ok(app["rev"]
        .as_str()
        .ok_or("unable to resolve UI lockfile")?
        .into())
}

#[derive(Default)]
struct Scenes(BTreeSet<String>);
impl Scenes {
    fn collect(&mut self, expr: &syn::Expr) {
        let mut expr = expr;
        while let syn::Expr::Reference(r) = expr {
            expr = &r.expr
        }
        if let syn::Expr::Array(a) = expr {
            for item in &a.elems {
                if let syn::Expr::Tuple(t) = item
                    && let Some(syn::Expr::Lit(l)) = t.elems.first()
                    && let syn::Lit::Str(s) = &l.lit
                {
                    self.0.insert(s.value());
                }
            }
        }
    }
}
impl<'ast> Visit<'ast> for Scenes {
    fn visit_field_value(&mut self, f: &'ast syn::FieldValue) {
        if matches!(&f.member,syn::Member::Named(i) if i=="scenes") {
            self.collect(&f.expr)
        }
        syn::visit::visit_field_value(self, f)
    }
    fn visit_expr_assign(&mut self, a: &'ast syn::ExprAssign) {
        if let syn::Expr::Field(f) = &*a.left
            && matches!(&f.member,syn::Member::Named(i) if i=="scenes")
        {
            self.collect(&a.right)
        }
        syn::visit::visit_expr_assign(self, a)
    }
}

fn scenes(path: &str) -> BTreeSet<String> {
    let mut result = Scenes::default();
    if let Ok(text) = fs::read_to_string(path)
        && let Ok(file) = syn::parse_file(&text)
    {
        result.visit_file(&file);
    }
    result.0
}

fn candidates(root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = vec![root.join("Cargo.toml")];
    // Cargo metadata omits excluded workspaces. Find their manifests without
    // descending into build output, arbitrary directory trees or symlinks.
    for parent in [root.to_owned(), root.join("crates"), root.join("apps")] {
        if !parent.is_dir() || parent.is_symlink() {
            continue;
        }
        for dir in fs::read_dir(parent)? {
            let dir = dir?;
            if !dir.file_type()?.is_dir()
                || matches!(
                    dir.file_name().to_str(),
                    Some("target" | "build" | "node_modules" | ".git")
                )
            {
                continue;
            }
            let file = dir.path().join("Cargo.toml");
            if file.is_file() && !file.is_symlink() {
                paths.push(file)
            }
        }
    }
    paths[1..].sort();
    Ok(paths)
}

fn workspace(
    meta: &Value,
    bin: Option<&str>,
    apps: &mut Vec<Value>,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    let root = Path::new(
        meta["workspace_root"]
            .as_str()
            .ok_or("missing workspace root")?,
    );
    let pin = source::workspace_pin(root);
    for pkg in meta["packages"].as_array().ok_or("missing packages")? {
        let path = Path::new(pkg["manifest_path"].as_str().ok_or("missing manifest")?);
        if !seen.insert(path.canonicalize()?) {
            continue;
        }
        let deps = pkg["dependencies"]
            .as_array()
            .ok_or("missing dependencies")?;
        let Some(rune) = deps.iter().find(|d| d["name"] == "rune") else {
            continue;
        };
        let requirements: BTreeSet<_> = deps.iter().filter_map(|d| d["name"].as_str()).collect();
        let kit = requirements.contains("rune-kit") || requirements.contains("rune-kit-core");
        let tooling = rune["features"]
            .as_array()
            .is_some_and(|f| f.iter().any(|v| v == "tooling"));
        let mut bins = vec![];
        for target in pkg["targets"].as_array().ok_or("missing targets")? {
            if target["kind"][0] == "bin" && bin.is_none_or(|b| target["name"] == b) {
                let src = target["src_path"].as_str().ok_or("missing binary source")?;
                bins.push(json!({"name":target["name"],"source":src,"scenes":scenes(src)}))
            }
        }
        if bin.is_some() && bins.is_empty() {
            continue;
        }
        let rev = pin.as_ref().ok().filter(|_| {
            rune["source"].as_str().is_some_and(|s| {
                s.split('?').next().is_some_and(|url| {
                    url.trim_end_matches(".git") == format!("git+{}", source::REPO)
                })
            })
        });
        let issue = if rev.is_none() {
            Some(pin.as_ref().err().map_or(
                "check the resolved Rune source manually".to_owned(),
                ToString::to_string,
            ))
        } else {
            None
        };
        apps.push(json!({"package":pkg["name"],"manifest":path,"workspace":root,"lockfile":root.join("Cargo.lock"),
            "rev":rev,"pin_issue":issue,"matches_bundled":rev.is_some_and(|r|r==&source::bundled()),
            "kit":kit,"dependencies":requirements,"rune_features":rune["features"],"tooling_requested":tooling,
            "bins":bins,"rune_source":rune["source"]}));
    }
    Ok(())
}

// Resolve scripts relative to the requested app even when rf was launched
// from another checkout. Never cross a nested repository boundary.
fn host_root(manifest: &Path) -> Result<PathBuf> {
    let file = std::path::absolute(manifest)?;
    let dir = file.parent().ok_or("missing manifest directory")?;
    for parent in dir.ancestors() {
        if parent.join(".git").exists() || parent.join("factory.json").is_file() {
            return Ok(parent.to_owned());
        }
        if matches!(
            parent.file_name().and_then(|n| n.to_str()),
            Some("crates" | "apps")
        ) && let Some(host) = parent.parent()
            && host.join("Cargo.toml").is_file()
        {
            return Ok(host.to_owned());
        }
    }
    Ok(dir.to_owned())
}

fn discover(root: &Path, manifest: Option<&str>, bin: Option<&str>) -> Result<Value> {
    let root = match manifest {
        Some(p) => host_root(Path::new(p))?,
        None => std::path::absolute(root)?,
    };
    let candidates = match manifest {
        Some(p) => vec![PathBuf::from(p)],
        None => candidates(&root)?,
    };
    let mut seen = BTreeSet::new();
    let mut apps = vec![];
    let mut errors = vec![];
    for file in candidates {
        if !file.is_file() && manifest.is_none() {
            continue;
        }
        if seen.contains(
            &file
                .canonicalize()
                .map_err(|e| format!("{}: {e}", file.display()))?,
        ) {
            continue;
        }
        match source::metadata(&file) {
            Ok(meta) => workspace(&meta, bin, &mut apps, &mut seen)?,
            Err(err) if manifest.is_none() => errors.push(format!("{}: {err}", file.display())),
            Err(err) => return Err(err),
        }
    }
    if let Some(path) = manifest {
        let path = Path::new(path).canonicalize()?;
        if apps.iter().any(|a| {
            a["manifest"]
                .as_str()
                .is_some_and(|p| Path::new(p).canonicalize().ok().as_ref() == Some(&path))
        }) {
            apps.retain(|a| {
                a["manifest"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).canonicalize().ok().as_ref() == Some(&path))
            })
        }
    }
    let scripts: Vec<_> = [
        "scripts/check.ps1",
        "scripts/check.sh",
        "check.ps1",
        "check.sh",
        "scripts/ui-diff.ps1",
    ]
    .into_iter()
    .map(|name| root.join(name))
    .filter(|p| p.is_file())
    .collect();
    let ok = !apps.is_empty() && errors.is_empty() && apps.iter().all(|a| a["rev"].is_string());
    Ok(
        json!({"ok":ok,"apps":apps,"root":root,"factory":root.join("factory.json").is_file(),
        "bundled":source::bundled(),"scripts":scripts,"errors":errors}),
    )
}

fn single(report: &Value) -> Result<&Value> {
    match report["apps"].as_array().map(Vec::as_slice) {
        Some([app]) => Ok(app),
        Some([]) => Err(
            "no Rune UI package found. Run rf discover or supply --manifest-path <UI Cargo.toml>"
                .into(),
        ),
        _ => Err("multiple Rune packages. Select --manifest-path or --bin".into()),
    }
}

fn profile(report: &Value, bin: Option<&str>) -> Result<Value> {
    let app = single(report)?;
    let manifest = Path::new(app["manifest"].as_str().unwrap());
    let cwd = std::env::current_dir()?;
    let manifest = manifest.canonicalize()?;
    let relative = manifest
        .strip_prefix(cwd.canonicalize()?)
        .map_err(|_| "adopt from the app root with a manifest inside it")?;
    Ok(json!({"version":1,"manifest":relative,"bin":bin}))
}

pub fn info(cmd: &str, args: &[&str], machine: bool) -> Result<()> {
    let mut args = args.to_vec();
    let manifest = value(&mut args, "--manifest-path")?;
    let bin = value(&mut args, "--bin")?;
    let dry = cmd == "adopt" && flag(&mut args, "--dry-run");
    if cmd == "doctor" && !flag(&mut args, "--project") && manifest.is_none() {
        return Err("use rf doctor --project [DIR]".into());
    }
    let root = match args.as_slice() {
        [] => Path::new("."),
        [dir] if cmd != "adopt" && !dir.starts_with('-') && manifest.is_none() => Path::new(dir),
        _ => return Err("expected project directory or --manifest-path FILE".into()),
    };
    let mut report = discover(root, manifest, bin)?;
    if cmd == "adopt" {
        let config = profile(&report, bin)?;
        if !dry {
            let mut f = fs::File::create_new(PROFILE)?;
            writeln!(f, "{}", serde_json::to_string_pretty(&config)?)?;
        }
        report["profile"] = config;
        report["dry_run"] = dry.into();
    }
    if cmd == "doctor" {
        let apps = report["apps"].as_array().unwrap();
        report["checks"] = json!({
            "rune_workspace_found":!apps.is_empty(),
            "locked_revision_resolved":!apps.is_empty() && apps.iter().all(|a|a["rev"].is_string()),
            "all_metadata_read":report["errors"]==json!([])
        });
    }
    if machine {
        println!("{report}")
    } else {
        println!("Factory Rune {}", source::bundled());
        for app in report["apps"].as_array().unwrap() {
            println!(
                "{} · {}\n  Rune {} · Kit {} · tooling requested {}",
                app["package"].as_str().unwrap(),
                app["manifest"].as_str().unwrap(),
                app["rev"].as_str().unwrap_or("unresolved"),
                app["kit"],
                app["tooling_requested"]
            );
            if let Some(reason) = app["pin_issue"].as_str() {
                println!("  {reason}")
            } else if app["matches_bundled"] == false {
                println!("  Different Rune revision. Check APIs against the application lock.")
            }
            for binary in app["bins"].as_array().unwrap() {
                println!("  {} · literal scenes {}", binary["name"], binary["scenes"])
            }
        }
        println!("Check scripts {} (never auto-executed)", report["scripts"]);
        for e in report["errors"].as_array().unwrap() {
            eprintln!("{}", e.as_str().unwrap())
        }
        if cmd == "adopt" {
            println!(
                "{} {PROFILE} {}",
                if dry { "Would write" } else { "Wrote" },
                report["profile"]
            )
        }
    }
    if cmd == "doctor" && report["ok"] != true {
        return Err("check project manifest, dependency source and lockfile".into());
    }
    if report["apps"] == json!([]) {
        return Err("no Rune package found. Specify --manifest-path for the UI workspace".into());
    }
    Ok(())
}

pub fn gate(cmd: &str, args: &[&str], machine: bool) -> Result<()> {
    let mut args = args.to_vec();
    let manifest = value(&mut args, "--manifest-path")?;
    let bin = value(&mut args, "--bin")?;
    let script = value(&mut args, "--check-script")?;
    if cmd == "verify" && flag(&mut args, "--no-render") && script.is_some() {
        return Err(
            "a native script controls its own rendering. Use --no-render with Cargo tests".into(),
        );
    }
    finish(&args)?;
    if machine {
        return Err("use rf verify --tree FILE --json for an offline capture".into());
    }
    let mut command;
    if let Some(script) = script {
        if manifest.is_some() || bin.is_some() {
            return Err("choose either a native script or Cargo arguments".into());
        }
        command = Command::new("pwsh");
        command
            .args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(Path::new(script).canonicalize()?);
    } else {
        let profile = if manifest.is_none() {
            adopted(Path::new("."))?
        } else {
            None
        };
        let manifest=manifest.or_else(||profile.as_ref().and_then(|(path,_)|path.to_str())).ok_or(
            "existing app: use rf discover, then --manifest-path FILE or rf adopt. For saved evidence use rf verify --tree PATH"
        )?;
        let bin = bin.or_else(|| profile.as_ref().and_then(|(_, b)| b.as_deref()));
        let report = discover(Path::new("."), Some(manifest), bin)?;
        let app = single(&report)?;
        command = Command::new("cargo");
        command.args([
            if cmd == "check" { "check" } else { "test" },
            "--locked",
            "--manifest-path",
            app["manifest"].as_str().unwrap(),
        ]);
        if let Some(b) = bin {
            command.args(["--bin", b]);
        }
        if cmd == "verify" {
            eprintln!(
                "Existing app: running locked tests. No scene capture. Audit saved trees with rf verify --tree PATH."
            )
        }
    }
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{cmd} failed ({status})").into());
    }
    Ok(())
}
