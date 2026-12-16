#requires -Version 7.3
[CmdletBinding()]
param(
    [switch]$Setup,
    [switch]$SkipBuild,
    [switch]$Fallbacks,
    [switch]$Strict,
    [ValidateRange(1,65535)][int]$Port=8093
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows) { throw 'The local PostgreSQL fixture requires Windows x64.' }
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$root = Split-Path -Parent $PSScriptRoot
$application = "$root/build/dispatch-cloud"
$target = "$root/build/cloud-target"
$child = $null
Push-Location -LiteralPath $root
try {
    if ($Setup -and $SkipBuild) { throw 'Setup requires a build.' }
    if ($Setup) {
        & "$root/scripts/dispatch-local.ps1" Setup -PrepareOnly
    } elseif (!$SkipBuild) {
        & "$root/scripts/prepare-dispatch.ps1" -Delivery
    }
    & "$root/scripts/dispatch-local.ps1" Database -Port $Port
    foreach ($path in 'Cargo.toml','Cargo.lock','src','sql','public') {
        if (!(Test-Path -LiteralPath "$application/$path")) { throw "Missing application file $path" }
    }
    foreach ($file in Get-ChildItem -LiteralPath $application -File -Recurse -Force) {
        if ($file.Name -match '^\.env|\.(key|pass)$') { throw 'Private file in the prepared application.' }
        if ($file.Extension -notin '.wasm','.js','.css','.ttf','.html') { continue }
        $source = [IO.File]::OpenRead("$($file.FullName).br")
        try {
            $stream = [IO.Compression.BrotliStream]::new($source,[IO.Compression.CompressionMode]::Decompress)
            try { $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
            finally { $stream.Dispose() }
        } finally { $source.Dispose() }
        if ($hash -ne (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash) {
            throw "Compressed content is stale for $($file.Name)"
        }
    }
    Write-Host 'Verified compressed application files'
    cargo run --locked --release -p rune-charts-core --example charts_measure | Set-Content -LiteralPath build/chart-reduction.json
    cargo fmt --manifest-path templates/dispatch/Cargo.toml --all --check
    cargo clippy --manifest-path templates/dispatch/Cargo.toml --workspace --all-targets --locked -- -D warnings
    cargo test --manifest-path templates/dispatch/Cargo.toml --workspace --locked
    cargo build --release --locked --manifest-path "$application/Cargo.toml" --target-dir $target
    $exe = "$target/release/dispatch-server.exe"
    & $exe provision
    & $exe sample
    $child = Start-Process -FilePath $exe -ArgumentList 'serve' -WorkingDirectory $application -PassThru -WindowStyle Hidden
    $ready = $false
    for ($attempt=0; $attempt -lt 60; $attempt++) {
        Start-Sleep -Milliseconds 250
        if ($child.HasExited) { throw "Dispatch stopped on startup. Check port $Port." }
        try {
            $ready = (Invoke-WebRequest "$env:APP_URL/up" -TimeoutSec 2).StatusCode -eq 200
        } catch { continue }
        if ($ready) { break }
    }
    if (!$ready) { throw 'Dispatch health check failed.' }
    node scripts/browser/account-check.mjs $exe
    & "$root/scripts/dispatch-local.ps1" Test -Port $Port -Strict:$Strict -Fallbacks:$Fallbacks
} finally {
    if ($null -ne $child -and !$child.HasExited) { Stop-Process -InputObject $child }
    Pop-Location
}
