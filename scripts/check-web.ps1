#requires -Version 7.3
[CmdletBinding()]
param(
    [switch]$Setup,
    [switch]$SkipBuild,
    [ValidateSet('chromium','chrome','msedge')][string]$Browser = 'chromium',
    [ValidateRange(1,10)][int]$Runs = 1,
    [switch]$Million
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    if (!$SkipBuild) {
        & "$PSScriptRoot/build-web.ps1" -Setup:$Setup
        cargo clippy --manifest-path components/Cargo.toml --locked --target wasm32-unknown-unknown -p web-grid -p grid-apps -p rune-grid -p rune-charts -p rune-dashboard --all-features -- -D warnings
    }
    $tools = "$root/build/web-tools"
    $version = '1.61.1'
    if ($Setup) {
        npm install --prefix $tools --no-save --no-audit --no-fund --no-package-lock "playwright@$version"
        if ($Browser -eq 'chromium') {
            node "$tools/node_modules/playwright/cli.js" install chromium --only-shell
        }
    }
    $package = "$tools/node_modules/playwright/package.json"
    if (!(Test-Path -LiteralPath $package) -or (Get-Content -LiteralPath $package -Raw | ConvertFrom-Json).version -ne $version) {
        throw 'Run scripts/check-web.ps1 -Setup to install the local browser harness.'
    }
    node scripts/browser/check.mjs $Browser $Runs $Million
    node scripts/browser/inspection.mjs $Browser
} finally {
    Pop-Location
}
