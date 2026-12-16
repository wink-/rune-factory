#requires -Version 7.3
[CmdletBinding()]
param([switch]$Setup,[switch]$Quick)

$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root=Split-Path -Parent $PSScriptRoot
$before=$env:GRID_DIR
Push-Location -LiteralPath $root
try {
    & "$PSScriptRoot/build-grid-element.ps1" -Quick:$Quick -Setup:$Setup
    cargo clippy --manifest-path components/Cargo.toml --locked --target wasm32-unknown-unknown -p grid-element -- -D warnings
    $bench='benchmarks/standalone'
    if ($Setup) {
        npm ci --prefix $bench --no-audit --no-fund
        node "$bench/node_modules/playwright/cli.js" install chromium --only-shell
    }

    # Exercise exactly what the consumer receives, including the nested JS imports.
    $dest=if ($Quick) { 'build/quick' } else { 'build' }
    $out=[IO.Directory]::CreateDirectory("$root/$dest").FullName
    $package=npm pack ./build/grid-element --ignore-scripts --pack-destination $out --json | ConvertFrom-Json
    $tarball=Join-Path $out $package.filename
    $app=[IO.Directory]::CreateDirectory("$out/grid-consumer").FullName
    npm install --offline --prefix $app --no-audit --no-fund --ignore-scripts --no-save --no-package-lock $tarball
    $env:GRID_DIR="$app/node_modules/@rune-factory/grid"
    foreach ($file in 'LICENSE','THIRD-PARTY-NOTICES.txt','Inter-LICENSE.txt','IBMPlexMono-LICENSE.txt','grid.js','bindings_bg.wasm','grid.d.ts') {
        if ((Get-FileHash -LiteralPath "$env:GRID_DIR/$file").Hash -ne (Get-FileHash -LiteralPath "$root/build/grid-element/$file").Hash) {
            throw "Installed $file differs from the build"
        }
    }
    Copy-Item -LiteralPath "$bench/consumer.ts" -Destination $app
    node "$bench/node_modules/typescript/bin/tsc" --strict --noEmit --target es2022 --module esnext --moduleResolution bundler "$app/consumer.ts"
    node "$bench/check.mjs"
    Write-Host "Verified $tarball"
} finally {
    $env:GRID_DIR=$before
    Pop-Location
}
