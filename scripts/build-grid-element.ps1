#requires -Version 7.3
[CmdletBinding()]
param([switch]$Quick,[switch]$Setup)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$repo=Split-Path -Parent $PSScriptRoot
. "$repo/templates/desktop-app/scripts/archive.ps1"
$oldFlags=$env:CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS
Push-Location -LiteralPath $repo
try {
    $target='wasm32-unknown-unknown'
    $manifest='components/Cargo.toml'
    $profile=if($Quick){'browser'}else{'delivery'}
    $dir=if($Quick){'components/target'}else{'build/size-target'}
    $tools="$repo/build/web-tools"
    $bindgen=Join-Path $tools $(if($IsWindows){'bin/wasm-bindgen.exe'}else{'bin/wasm-bindgen'})
    if($Setup){ rustup target add $target }
    $meta=cargo metadata --manifest-path $manifest --locked --format-version 1 --filter-platform $target | ConvertFrom-Json -Depth 100
    $version=($meta.packages | Where-Object name -eq 'wasm-bindgen').version
    $bindgenVersion=if(Test-Path -LiteralPath $bindgen){((& $bindgen --version | Select-Object -First 1))}else{''}
    if($Setup -and $bindgenVersion -ne "wasm-bindgen $version"){
        cargo install wasm-bindgen-cli --locked --version $version --root $tools --bin wasm-bindgen
        $bindgenVersion=((& $bindgen --version | Select-Object -First 1))
    }
    if($bindgenVersion -ne "wasm-bindgen $version"){
        throw 'Run scripts/build-grid-element.ps1 -Setup'
    }
    $env:CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--remap-path-prefix=$HOME=/developer --remap-path-prefix=$repo=/factory"
    cargo build --locked --profile $profile --target-dir $dir --manifest-path $manifest --target $target -p grid-element --jobs 5
    $outPath=Join-Path $repo 'build/grid-element'
    if(Test-Path -LiteralPath $outPath){ Remove-Item -LiteralPath $outPath -Recurse -Force }
    $out=[IO.Directory]::CreateDirectory($outPath).FullName
    & $bindgen --target web --out-name bindings --out-dir $out --remove-name-section --no-typescript "$dir/$target/$profile/grid_element.wasm"
    Copy-Item components/grid-element/web/*,LICENSE,components/grid-element/README.md -Destination $out
    $rune=($meta.packages | Where-Object name -eq 'rune').manifest_path
    $assets=Join-Path (Split-Path -Parent $rune) 'assets'
    foreach ($face in 'Regular','Medium','SemiBold') {
        Copy-Item -LiteralPath "$assets/web/Inter-$face.ttf" -Destination $out
    }
    Copy-Item -LiteralPath "$assets/Inter-LICENSE.txt","$assets/IBMPlexMono-LICENSE.txt" -Destination $out
    Write-Notices "$out/THIRD-PARTY-NOTICES.txt" @("$repo/components") $target
    Write-Host "Built $profile profile in $out"
} finally {
    $env:CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS=$oldFlags
    Pop-Location
}
