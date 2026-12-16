#requires -Version 7.3
[CmdletBinding()]
param([switch]$Setup)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$repo = Split-Path -Parent $PSScriptRoot
$target = 'wasm32-unknown-unknown'
$tools = "$repo/build/web-tools"
$exe = if ($IsWindows) { 'wasm-bindgen.exe' } else { 'wasm-bindgen' }
Push-Location -LiteralPath "$repo/components"
try {
    if ($Setup) { rustup target add $target }
    $packages = cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json -Depth 100
    $binding = ($packages.packages | Where-Object name -eq 'wasm-bindgen').version
    $rune = ($packages.packages | Where-Object name -eq 'rune').manifest_path
    $assets = Join-Path (Split-Path -Parent $rune) 'assets'
    $bindgen = "$tools/bin/$exe"
    $bindgenVersion = if (Test-Path -LiteralPath $bindgen) { (& $bindgen --version | Select-Object -First 1) } else { '' }
    if ($Setup -and $bindgenVersion -ne "wasm-bindgen $binding") {
        cargo install wasm-bindgen-cli --version $binding --locked --root $tools --bin wasm-bindgen
        $bindgenVersion = (& $bindgen --version | Select-Object -First 1)
    }
    if ($bindgenVersion -ne "wasm-bindgen $binding") {
        throw 'Run scripts/build-web.ps1 -Setup to install the WASM target and matching local CLI.'
    }
    $out = [IO.Directory]::CreateDirectory("$repo/build/web-grid").FullName
    foreach ($name in 'app','app-webgl') {
        $features = if ($name -eq 'app-webgl') { @('--features','web-grid/webgl,grid-apps/webgl') } else { @() }
        cargo build --locked --target $target --profile browser -p web-grid -p grid-apps @features
        foreach ($package in 'web_grid','grid_apps') {
            $module = Join-Path $packages.target_directory "$target/browser/$package.wasm"
            $bundle = if ($package -eq 'web_grid') { $name } else { $name.Replace('app','suite') }
            & $bindgen --target web --out-name $bundle --out-dir $out --remove-name-section --no-typescript $module
        }
    }
    Copy-Item -LiteralPath web-grid/index.html,web-grid/start.js -Destination $out
    foreach ($face in 'Regular','Medium','SemiBold') {
        Copy-Item -LiteralPath "$assets/web/Inter-$face.ttf" -Destination $out
    }
    Copy-Item -LiteralPath "$assets/Inter-LICENSE.txt","$assets/IBMPlexMono-LICENSE.txt" -Destination $out
    Write-Host "Built Dispatch in $out with wasm-bindgen $binding"
} finally {
    Pop-Location
}
