#requires -Version 7.3
[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }

$repo = (Resolve-Path "$PSScriptRoot/../..").Path
$previous = $env:CARGO_TARGET_DIR
Push-Location -LiteralPath $repo
try {
    cargo build --locked -p factory-cli
    $factory = (cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json).target_directory
    $rf = Join-Path $factory $(if ($IsWindows) {'debug/rf.exe'} else {'debug/rf'})
    $env:CARGO_TARGET_DIR = (cargo metadata --format-version 1 --no-deps --locked --manifest-path templates/desktop-app/crates/pulse-studio/Cargo.toml | ConvertFrom-Json).target_directory
    $scratch = [IO.Directory]::CreateDirectory("$repo/build/room-replay/$([guid]::NewGuid().ToString('N'))")
    Set-Location -LiteralPath $scratch.FullName
    & $rf new willow
    Set-Location -LiteralPath willow/crates/willow-studio
    $path = [IO.Path]::GetRelativePath($PWD.Path,"$repo/components/rune-extras").Replace('\','/')
    $manifest = (Get-Content Cargo.toml -Raw).Replace('[dev-dependencies]', "[dev-dependencies]`nrune-extras = { path = `"$path`" }")
    Set-Content -LiteralPath Cargo.toml -Value ($manifest + "`n[[example]]`nname = `"willow`"`ntest = true")
    Copy-Item -LiteralPath "$PSScriptRoot/submission" -Destination examples/willow -Recurse
    cargo test --example willow
    cargo clippy --locked --example willow -- -D warnings
    Copy-Item -LiteralPath "$PSScriptRoot/acceptance.rs" -Destination examples/willow/acceptance.rs
    Add-Content -LiteralPath examples/willow/main.rs -Value "`n#[cfg(test)] mod acceptance;"
    $cases = @(cargo test --locked --example willow -- --list | Select-String '^acceptance::.*: test$')
    if ($cases.Count -ne 8) { throw "Expected eight cases, found $($cases.Count)" }
    cargo test --locked --example willow -- acceptance:: --test-threads=1
} finally {
    $env:CARGO_TARGET_DIR = $previous
    Pop-Location
}
