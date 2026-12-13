#requires -Version 7.3
# Run after installation. All generated source stays under build/installed.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$repo = Split-Path -Parent $PSScriptRoot
$installed = (Get-Command rf -CommandType Application | Select-Object -First 1).Source
$codex = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $HOME '.codex' }
$skills = Join-Path ([IO.Path]::GetFullPath($codex, $PWD.Path)) 'skills/rune-builder'
$local = Join-Path $repo '.agents/skills/rune-builder'
$originalTarget = $env:CARGO_TARGET_DIR
Push-Location -LiteralPath $repo
try {
    foreach ($file in Get-ChildItem -LiteralPath $local -Recurse -File) {
        $target = Join-Path $skills ([IO.Path]::GetRelativePath($local, $file.FullName))
        if ((Get-FileHash -LiteralPath $file.FullName).Hash -cne (Get-FileHash -LiteralPath $target).Hash) {
            throw "Installed skill mismatch at $target"
        }
    }
    $doc = Get-Content 'components/README.md' -Raw
    $rust = [regex]::Match($doc, '(?s)```rust\r?\n(.*?)\r?\n```').Groups[1].Value
    if ($rust -notmatch 'fn stock') { throw 'Missing documented grid example' }

    $env:CARGO_TARGET_DIR = (cargo metadata --format-version 1 --locked --no-deps --manifest-path 'templates/desktop-app/crates/pulse-studio/Cargo.toml' |
        ConvertFrom-Json).target_directory
    $scratch = [IO.Directory]::CreateDirectory("$repo/build/installed/$([guid]::NewGuid().ToString('N'))").FullName
    Set-Location -LiteralPath $scratch
    $catalog = & $installed extras --json | ConvertFrom-Json
    $expected = Get-Content "$repo/components/catalog.json" -Raw | ConvertFrom-Json
    if (Compare-Object $catalog.components.id $expected.components.id -CaseSensitive) { throw 'Installed catalog mismatch' }
    foreach ($c in @($expected.design, $expected.shortcuts) + $expected.components) {
        $e = & $installed extras $c.id --json | ConvertFrom-Json
        if ($e.id -eq 'shortcuts') {
            foreach ($module in $expected.shortcuts.modules) {
                $contents = Get-Content "$repo/components/rune-extras/src/$module" -Raw
                if ($e.sources.$module.ReplaceLineEndings() -cne $contents.ReplaceLineEndings()) { throw "Stale $module" }
            }
        }
        $source = Get-Content "$repo/components/rune-extras/src/$($c.source)" -Raw
        if ($source.ReplaceLineEndings() -cne $e.code.ReplaceLineEndings()) { throw "Stale module $($c.id)" }
    }

    $doctor = & $installed doctor --json | ConvertFrom-Json
    $meta = cargo metadata --locked --no-deps --format-version 1 --manifest-path "$repo/Cargo.toml" | ConvertFrom-Json
    $version = ($meta.packages | Where-Object name -eq 'factory-cli').version
    if (!$doctor.ok -or $doctor.rf -cne $version) { throw "Expected an installed rf $version and its prerequisites" }
    & $installed demo parts-log --no-render
    Set-Location -LiteralPath parts-log
    $api = & $installed api Table --json | ConvertFrom-Json
    if ($api.rev -cne $catalog.rev) { throw 'Catalog and generated UI pins differ' }
    $sample = & $installed sample datatable --json | ConvertFrom-Json
    $portable = Get-Content 'crates/parts-log-studio/examples/gallery/datatable.rs' -Raw
    $expectedSample = Get-Content "$repo/templates/desktop-app/crates/pulse-studio/examples/gallery/datatable.rs" -Raw
    if ($sample.code.ReplaceLineEndings() -cne $portable.ReplaceLineEndings() -or
        $portable.ReplaceLineEndings() -cne $expectedSample.ReplaceLineEndings()) { throw 'Stale data table sample' }
    if ((Get-Content build/evidence.json -Raw | ConvertFrom-Json).status -cne 'passed') { throw 'Demo failed' }

    Set-Location -LiteralPath 'crates/parts-log-studio'
    $dependency = [IO.Path]::GetRelativePath($PWD.Path, "$repo/components/rune-extras").Replace('\','/')
    $manifest = Get-Content Cargo.toml -Raw
    $line = 'rune-extras = { path = "' + $dependency + '" }'
    Set-Content -LiteralPath Cargo.toml -Value $manifest.Replace('[dev-dependencies]', "[dev-dependencies]" + [Environment]::NewLine + $line)
    $test = @'

#[test]
fn parts_grid_works_in_a_consumer() {
    use rune::{Cx, Env, Runtime};
    fn view(s: &State, _: &mut Cx<State>) -> El {
        rune_extras::kit::root(inventory(s, &Kit::neutral(true), false), vec![])
    }
    let rows = vec![
        Part { sku: "cable".into(), count: 7 },
        Part { sku: "hub".into(), count: 21 },
    ];
    let mut ui = Runtime::new(State { stock: stock(rows).unwrap() }, view, (720., 410.), Env::new(true, 1.));
    ui.frame(0.);
    assert!(ui.find("stock-edit-cable-count").is_some());
    ui.update(|s, _| {
        s.stock.sort("count", true).unwrap();
        assert!(s.stock.begin_edit("cable", "count"));
        assert!(s.stock.submit_edit("-8").is_err());
        s.stock.submit_edit("24").unwrap();
    });
    ui.frame(0.);
    assert_eq!(ui.state.stock.data().id(0), "cable");
    assert_eq!(ui.state.stock.data().row(0).count, 24);
}
'@
    Set-Content tests/parts.rs -Value ('#![forbid(unsafe_code)]' + [Environment]::NewLine + $rust + $test)
    $designDoc = Get-Content "$repo/components/DESIGN.md" -Raw
    $frame = [regex]::Match($designDoc, '(?s)```rust\r?\n(.*?)\r?\n```').Groups[1].Value
    $frameTest = @'
#[test]
fn frame_controls_update_host_appearance() {
    use rune::{Env, Runtime};
    use rune_extras::design::Density;
    let mut ui = Runtime::new(State::default(), view, (480., 600.), Env::new(false, 1.));
    ui.frame(0.);
    for key in ["theme", "density"] {
        let (x, y) = ui.find(key).unwrap();
        ui.pointer_down(x, y);
        ui.pointer_up(x, y);
        ui.frame(0.);
    }
    assert!(ui.state.look.dark);
    assert_eq!(ui.state.look.density, Density::Compact);
}
'@
    Set-Content tests/design.rs -Value ('#![forbid(unsafe_code)]' + [Environment]::NewLine + $frame + [Environment]::NewLine + $frameTest)
    $keyDoc = Get-Content "$repo/components/SHORTCUTS.md" -Raw
    $keys = [regex]::Match($keyDoc, '(?s)```rust\r?\n(.*?)\r?\n```').Groups[1].Value
    $keyTest = @'
#[test]
fn keyboard_grid_in_generated_studio() {
    use rune::{Env, Key, KeyEvent, Runtime, Shortcut};
    let mut ui = Runtime::new(init().unwrap(), view, (720., 480.), Env::new(true, 1.));
    ui.frame(0.);
    ui.settle_all();
    let sc = "mod+f".parse::<Shortcut>().unwrap();
    ui.key(KeyEvent {key:Key::Command('f'),mods:sc.modifiers()});
    ui.frame(0.);
    ui.settle_all();
    ui.paste("Hub");
    ui.frame(0.);
    ui.settle_all();
    assert_eq!(ui.state.items.data().len(),1);
    assert_eq!(ui.state.items.data().id(0),"Hub");
}
'@
    Set-Content tests/keys.rs -Value ('#![forbid(unsafe_code)]' + [Environment]::NewLine + $keys + [Environment]::NewLine + $keyTest)
    rustfmt --edition 2024 tests/parts.rs tests/design.rs tests/keys.rs
    cargo check --offline --test parts --test design --test keys
    cargo clippy --locked --test parts --test design --test keys -- -D warnings
    cargo test --locked --test parts --test design --test keys
    Write-Host "Installed skill, CLI, documented grid, shortcuts and design system passed in $scratch/parts-log"
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    Pop-Location
}
