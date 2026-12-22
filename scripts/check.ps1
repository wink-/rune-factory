#requires -Version 7.3
[CmdletBinding()]
param([switch]$NoRender, [switch]$CompareImages)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($NoRender -and $CompareImages) { throw 'Comparing images requires rendering.' }
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
$originalTarget = $env:CARGO_TARGET_DIR
# Rust tools print UTF-8. Decode their output as UTF-8 under any console code page, or a
# label with a "·" in it compares unequal and is reported as stale.
$originalEncoding = [Console]::OutputEncoding
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { }
Push-Location -LiteralPath $root
try {
    foreach ($file in Get-ChildItem -LiteralPath $PSScriptRoot -File -Filter '*.ps1') {
        $errors = $null
        $null = [Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$null, [ref]$errors)
        if ($errors) { throw "$file parse failed $errors" }
    }
    python scripts/validate.py
    python -B scripts/test-capture.py
    python -B scripts/test_rune_pins.py
    python -B scripts/test_pin_drift_issue.py
    python scripts/check-rune-pins.py --offline
    & "$root/scripts/test-layout.ps1"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo build --locked -p factory-cli
    $target = (cargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json).target_directory
    $rf = Join-Path $target $(if ($IsWindows) { 'debug/rf.exe' } else { 'debug/rf' })
    $tools = & $rf doctor --json | ConvertFrom-Json
    if (!$tools.ok -or (& $rf --version) -cne "rf $($tools.rf)") { throw 'Factory tool check failed' }
    $app = Join-Path $root 'templates/desktop-app'
    & "$app/scripts/check.ps1" -NoRender:$NoRender
    & "$root/scripts/check-components.ps1" -NoRender:$NoRender -FactoryCli $rf
    # Re-run the filtered keyboard tests so the closed case list can account for every
    # keyboard_ test, including root-level and doc-test entries.
    & "$root/scripts/check-keyboard.ps1"
    # At the pinned revision Cx and El are defined in the rune-el crate; a member lookup names that crate.
    $layout = & $rf api Cx::layout_with --crate rune-el --rev $tools.rune --json | ConvertFrom-Json
    if ($layout.matches[0].docs -notmatch 'first frame already has the right value\.' -or
        $layout.matches[0].docs -match 'keep it cheap and pure' -or !$layout.matches[0].url -or !$layout.next) {
        throw 'Expected the complete first paragraph, source link and next lookup for Cx::layout_with'
    }
    $search = & $rf samples on_sort table --json | ConvertFrom-Json
    if ($search.samples.Count -ne 1 -or $search.samples[0].id -cne 'activity') { throw 'Sample search failed' }
    $snippet = & $rf sample activity --json | ConvertFrom-Json
    if ($snippet.code -cnotmatch 'DataTable::grid') { throw 'Missing import history grid' }
    $grid = & $rf sample datatable --json | ConvertFrom-Json
    if ($grid.code -cnotmatch '\bTable::new') { throw 'Missing embedded table source' }
    if (-not $NoRender) {
        & $rf gallery
        python scripts/validate-gallery.py $app
    }
    if ($CompareImages) {
        $report = Get-Content "$app/build/evidence.json" -Raw | ConvertFrom-Json
        $current = Split-Path -Parent (Join-Path $app $report.scenes[0].png)
        & $rf diff docs/images $current
    }

    # Reuse compiled Rune dependencies but build the generated packages from scratch.
    $ui = Join-Path $app 'crates/pulse-studio/Cargo.toml'
    $env:CARGO_TARGET_DIR = (cargo metadata --format-version 1 --locked --no-deps --manifest-path $ui |
        ConvertFrom-Json).target_directory
    $scratch = Join-Path $root "build/scaffold/$([guid]::NewGuid().ToString('N'))"
    $null = [IO.Directory]::CreateDirectory($scratch)
    Push-Location -LiteralPath $scratch
    try {
        # Renamed crate imports must sort correctly before and after crate, rune and std.
        foreach ($name in 'atlas', ('z' * 40)) {
            & $rf new $name
            cargo fmt --manifest-path "$name/Cargo.toml" --all --check
            cargo fmt --manifest-path "$name/crates/$name-studio/Cargo.toml" --all --check
        }
        & $rf new demo-app
        Set-Location -LiteralPath demo-app
        & $rf check
        # At the pinned revision the first plain hit for TextInput is a type alias in rune-el; the Kit widget is the struct.
        $api = & $rf api TextInput --crate rune-kit-core --json | ConvertFrom-Json
        $pin = Get-Content crates/demo-app-studio/.rune-pin.json -Raw | ConvertFrom-Json
        if ($api.rev -cne $pin.rev -or $api.matches[0].code -cnotmatch 'struct TextInput') {
            throw 'Failed to resolve a Rune Kit API from the generated project'
        }
        $preview = & $rf adopt --bin demo-app-studio --dry-run --json | ConvertFrom-Json
        if (!$preview.dry_run -or $preview.apps[0].rev -cne $pin.rev -or (Test-Path .rune-factory.json)) {
            throw 'UI discovery or profile preview failed'
        }
        $method = & $rf api El::focusable --crate rune-el --json | ConvertFrom-Json
        if ($method.rev -cne $pin.rev -or $method.matches[0].code -cnotmatch 'fn focusable') {
            throw 'Failed to index a method on the generated app pin'
        }
        if ($NoRender) {
            & $rf verify --no-render
        } else {
            & $rf verify
            $inspection = & $rf inspect --scene overview --key theme --json | ConvertFrom-Json
            if ($inspection.app -cne 'demo-app' -or $inspection.scenes.overview.theme.states -cnotcontains 'checked') {
                throw 'Generated scene inspection failed'
            }
            & $rf gallery
            python "$root/scripts/validate-gallery.py" .
        }
    } finally { Pop-Location }
    Write-Host "Generated application passed in $scratch/demo-app"
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    try { [Console]::OutputEncoding = $originalEncoding } catch { }
    Pop-Location
}
