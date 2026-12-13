#requires -Version 7.3
[CmdletBinding()]
param([switch]$SkillOnly, [switch]$Update)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
$codex = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $HOME '.codex' }
$codex = [IO.Path]::GetFullPath($codex, $PWD.Path)
$skills = Join-Path $codex 'skills'
$source = Join-Path $root '.agents/skills/rune-builder'
$dest = Join-Path $skills 'rune-builder'

$exists = Test-Path -LiteralPath $dest
if ($exists -and -not $Update) {
    throw "Existing skill left intact at $dest. Use -Update to back up and replace it."
}
if ($exists -and ((Get-Item -LiteralPath $dest).LinkType -or
    -not (Test-Path -LiteralPath "$dest/SKILL.md" -PathType Leaf))) {
    throw "Expected an ordinary Rune Builder skill directory at $dest"
}
if (-not $SkillOnly) {
    if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
    Push-Location -LiteralPath $root
    try {
        if (-not (Get-Command rune -CommandType Application -ErrorAction SilentlyContinue)) {
            $pin = Get-Content 'templates/desktop-app/crates/pulse-studio/.rune-pin.json' -Raw | ConvertFrom-Json
            cargo install --locked --git $pin.repo --rev $pin.rev rune-cli
        }
        cargo install --locked --path crates/factory-cli
    } finally { Pop-Location }
}
$null = [IO.Directory]::CreateDirectory($skills)
if ($exists) {
    $backupRoot = Join-Path $codex 'skill-backups'
    $null = [IO.Directory]::CreateDirectory($backupRoot)
    $backup = Join-Path $backupRoot "rune-builder-$([guid]::NewGuid().ToString('N'))"
    if ((Resolve-Path -LiteralPath $dest).Path -ne (Join-Path $codex 'skills/rune-builder') -or
        (Resolve-Path -LiteralPath $backupRoot).Path -ne $backupRoot -or
        (Get-Item -LiteralPath $backupRoot).LinkType -or (Get-Item -LiteralPath $skills).LinkType -or
        (Test-Path -LiteralPath $backup)) {
        throw "Unexpected skill or backup path under $codex"
    }
    Move-Item -LiteralPath $dest -Destination $backup
    Write-Host "Saved the previous skill at $backup"
}
try {
    Copy-Item -LiteralPath $source -Destination $dest -Recurse
} catch {
    if ($exists) {
        if (Test-Path -LiteralPath $dest) {
            Move-Item -LiteralPath $dest -Destination "$backup-partial"
        }
        Move-Item -LiteralPath $backup -Destination $dest
    }
    throw
}
Write-Host "Installed Rune Builder at $dest. Start a new Codex session to discover it."
