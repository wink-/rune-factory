#requires -Version 7.3
[CmdletBinding()]
param([switch]$Fast, [switch]$NoRender, [string]$Scene)

. "$PSScriptRoot/common.ps1"
. "$PSScriptRoot/scenes.ps1"

function Test-Workspace([string]$Directory) {
    Push-Location -LiteralPath $Directory
    try {
        cargo fmt --all --check
        cargo clippy --locked --workspace --all-targets -- -D warnings
        cargo test --locked --workspace
    } finally { Pop-Location }
}

Push-Location -LiteralPath $root
try {
    $report = [ordered]@{
        app = $app
        mode = if ($Fast) { 'fast' } elseif ($NoRender) { 'offline' } elseif ($Scene) { 'scene' } else { 'full' }
        status = 'failed'
        checks = @()
        scenes = @()
    }
    $null = [IO.Directory]::CreateDirectory((Join-Path $root 'build'))
    foreach ($file in Get-ChildItem -LiteralPath $PSScriptRoot -File -Filter '*.ps1') {
        $errors = $null
        $null = [Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$null, [ref]$errors)
        if ($errors) { throw "$file parse failed $errors" }
    }
    Test-Workspace $root
    $fastInfo = Get-WorkspaceInfo $root
    cargo build --locked -p "$app-cli"
    $cli = Join-Path $fastInfo.target_directory "debug/$app-cli$suffix"
    $report.replay = Invoke-OfflineBinary $cli @('replay')
    $report.checks += 'core and CLI formatting, Clippy, tests and replay'
    if (-not $Fast) {
        $uiInfo = Get-WorkspaceInfo $studio
        $report.version = Test-AppVersion $fastInfo $uiInfo
        Push-Location -LiteralPath $studio
        try {
            rune pins check
            $report.rune = (Get-Content .rune-pin.json -Raw | ConvertFrom-Json).rev
        } finally { Pop-Location }
        Test-Workspace $studio
        $report.checks += 'versions, Rune pins, Studio formatting, Clippy and tests'
        if (-not $NoRender) {
            cargo build --locked --manifest-path (Join-Path $studio 'Cargo.toml')
            $exe = Join-Path $uiInfo.target_directory "debug/$app-studio$suffix"
            $report.scenes = @(Test-Scenes $exe -Only $Scene)
            $report.checks += 'headless scenes, accessibility controls and PNGs'
        }
    }
    $report.status = 'passed'
} catch {
    $report.error = $_.Exception.Message
    throw
} finally {
    try {
        $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath 'build/evidence.json' -Encoding utf8
        Write-Host "$($report.mode) $($report.status) - $root/build/evidence.json"
    } finally { Pop-Location }
}
