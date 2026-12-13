#requires -Version 7.3
[CmdletBinding()]
param([string]$Bindgen)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
$manifest = "$root/components/Cargo.toml"
$target = 'wasm32-unknown-unknown'
$packages = cargo metadata --manifest-path $manifest --locked --format-version 1 --filter-platform $target |
    ConvertFrom-Json -Depth 100
$version = ($packages.packages | Where-Object name -eq 'wasm-bindgen').version
$rune = ($packages.packages | Where-Object name -eq 'rune').manifest_path
$assets = Join-Path (Split-Path -Parent $rune) 'assets'
if (!$Bindgen) {
    $exe = if ($IsWindows) { 'wasm-bindgen.exe' } else { 'wasm-bindgen' }
    $Bindgen = "$root/build/web-tools/bin/$exe"
    if (!(Test-Path -LiteralPath $Bindgen)) { $Bindgen = $exe }
}
if ((& $Bindgen --version) -ne "wasm-bindgen $version") {
    throw "Provide wasm-bindgen $version with -Bindgen."
}

cargo build --manifest-path $manifest --locked --target $target --profile browser -p rune-showcase --lib
$out = [IO.Directory]::CreateDirectory("$root/build/trade-log").FullName
& $Bindgen --target web --out-name trade_log --out-dir $out --no-typescript `
    "$($packages.target_directory)/$target/browser/rune_showcase_demo.wasm"
Copy-Item -LiteralPath "$root/components/showcase/trade-web.html" -Destination "$out/index.html"
foreach ($face in 'Regular','Medium','SemiBold') {
    Copy-Item -LiteralPath "$assets/web/Inter-$face.ttf" -Destination $out
}
Copy-Item -LiteralPath "$assets/Inter-LICENSE.txt","$assets/IBMPlexMono-LICENSE.txt" -Destination $out
Write-Host "Built the WASM trade log in $out"
