#requires -Version 7.3
[CmdletBinding()]
param(
    [ValidateSet('Setup','Start','Release','Stop','Test','Keys','Database')][string]$Action='Start',
    [ValidateRange(1,65535)][int]$Port=8091,
    [switch]$Strict,
    [switch]$Fallbacks,
    [switch]$PrepareOnly
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
$private = "$root/build/dispatch-state"
$data = "$private/data"
$bin = "$root/build/pgtools/node_modules/@embedded-postgres/windows-x64/native/bin"
$server = "$root/templates/dispatch"
$exe = "$server/target/debug/dispatch-server.exe"
$pgport = 55489
function New-DispatchSecret {
    [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
}
Push-Location -LiteralPath $root
try {
    if ($Action -eq 'Setup' -and !(Test-Path "$bin/pg_ctl.exe")) {
        npm install --prefix build/pgtools --no-save --no-package-lock --no-fund --no-audit '@embedded-postgres/windows-x64@17.12.0-beta.19'
    }
    if ($Action -eq 'Stop') {
        & "$bin/pg_ctl.exe" -D $data -m fast -w stop
        return
    }
    if (!(Test-Path "$bin/pg_ctl.exe")) { throw 'Run dispatch-local.ps1 Setup first.' }
    $null=[IO.Directory]::CreateDirectory($private)
    if (!(Test-Path "$private/pg.pass")) {
        New-DispatchSecret | Set-Content "$private/pg.pass" -Encoding ascii
        New-DispatchSecret | Set-Content "$private/editor.key" -Encoding ascii
        New-DispatchSecret | Set-Content "$private/reader.key" -Encoding ascii
    }
    foreach ($name in 'studio','admin') {
        if (!(Test-Path "$private/$name.key")) { New-DispatchSecret | Set-Content "$private/$name.key" -Encoding ascii }
    }
    $env:GRID_SECOND_KEY = Get-Content "$private/studio.key"
    $env:GRID_ADMIN_KEY = Get-Content "$private/admin.key"
    if ($Action -eq 'Keys') {
        Write-Host "Studio tenant" $env:GRID_SECOND_KEY
        Write-Host "Administrator" $env:GRID_ADMIN_KEY
        Write-Host "Editor" (Get-Content "$private/editor.key")
        Write-Host "Reader" (Get-Content "$private/reader.key")
        return
    }
    if (!(Test-Path "$data/PG_VERSION")) {
        & "$bin/initdb.exe" -D $data -U dispatch -A scram-sha-256 --encoding=UTF8 --locale=C "--pwfile=$private/pg.pass"
    }
    if (!(Test-Path "$data/postmaster.pid") -or !(Get-Process -Id ([int](Get-Content "$data/postmaster.pid" -TotalCount 1)) -ErrorAction SilentlyContinue | Where-Object ProcessName -eq postgres)) {
        & "$bin/pg_ctl.exe" -D $data -l "$private/postgres.log" -o "-p $pgport -h 127.0.0.1" -w start
    }
    $env:DATABASE_URL = "postgres://dispatch:$(Get-Content "$private/pg.pass")@127.0.0.1:$pgport/postgres"
    $env:DISPATCH_EDITOR_KEY = Get-Content "$private/editor.key"
    $env:DISPATCH_READER_KEY = Get-Content "$private/reader.key"
    $env:APP_ENV = 'local'
    $env:APP_KEY = 'base64:' + [Convert]::ToBase64String([Convert]::FromHexString((New-DispatchSecret)))
    $env:APP_URL = "http://127.0.0.1:$Port"
    $env:SERVER_PORT = $Port
    $env:SERVER_HOST = '127.0.0.1'
    if ($Action -eq 'Database') {return}
    if ($Action -eq 'Test') {
        node --test scripts/browser/cells.test.mjs
        $options = @()
        if ($Strict) { $options += '--strict' }
        if ($Fallbacks) { $options += '--fallbacks' }
        node scripts/browser/live-check.mjs @options
        python scripts/browser/check-exports.py
        node scripts/browser/suite-check.mjs @options
        node scripts/browser/chart-check.mjs
        return
    }
    if ($Action -eq 'Release') {
        Set-Location -LiteralPath "$root/build/dispatch-cloud"
        $target = "$root/build/cloud-target"
        cargo build --release --locked --target-dir $target
        $exe = "$target/release/dispatch-server.exe"
        & $exe provision
        & $exe sample
        & $exe serve
        return
    }
    if ($Action -eq 'Setup') {
        & "$root/scripts/check-web.ps1" -Setup
        & "$root/scripts/prepare-dispatch.ps1" -SkipBuild -Delivery:$PrepareOnly
        if ($PrepareOnly) { return }
    }
    Set-Location -LiteralPath $server
    cargo build --locked
    & $exe provision
    & $exe sample
    & $exe serve
} finally {
    Pop-Location
}
