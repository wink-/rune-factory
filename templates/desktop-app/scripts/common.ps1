#requires -Version 7.3
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
}

$root = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath (Join-Path $root 'factory.json') -Raw | ConvertFrom-Json -AsHashtable
$app = $config.name
if ($app -cnotmatch '^[a-z][a-z0-9-]*$') { throw 'Invalid app name in factory.json' }
$studio = Join-Path $root "crates/$app-studio"
$suffix = if ($IsWindows) { '.exe' } else { '' }

function Get-WorkspaceInfo([string]$Directory) {
    $manifest = Join-Path $Directory 'Cargo.toml'
    $metadata = cargo metadata --locked --no-deps --format-version 1 --manifest-path $manifest
    return $metadata | ConvertFrom-Json -AsHashtable -Depth 100
}

function Test-AppVersion($FastWorkspace, $UiWorkspace) {
    $packages = @($FastWorkspace.packages) + @($UiWorkspace.packages)
    $versions = @($packages | Where-Object { $_.name -in "$app-core", "$app-cli", "$app-studio" } |
        Select-Object -ExpandProperty version)
    if ($versions.Count -ne 3 -or @($versions | Select-Object -Unique).Count -ne 1) {
        throw "Expected matching core, CLI and Studio versions. Found $versions"
    }
    $version = $versions[0]
    if ((Get-Content -LiteralPath (Join-Path $root 'CHANGELOG.md')) -cnotcontains "## $version") {
        throw "Missing changelog heading for $version"
    }
    $rune = @($UiWorkspace.packages.dependencies | Where-Object name -eq 'rune')
    if ($rune.Count -ne 1 -or $rune[0].features -cnotcontains 'tooling') {
        throw 'Refusing Studio execution without an explicit Rune tooling feature'
    }
    return $version
}

function Invoke-OfflineBinary([string]$Exe, [string[]]$Arguments) {
    $info = [Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    foreach ($item in $Arguments) { $info.ArgumentList.Add($item) }
    $process = [Diagnostics.Process]::Start($info)
    try {
        $out = $process.StandardOutput.ReadToEndAsync()
        $err = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit(60000)) {
            $process.Kill($true)
            throw "$Exe $Arguments timed out"
        }
        if ($process.ExitCode -ne 0) {
            throw "$Exe $Arguments exited $($process.ExitCode) $($err.Result)"
        }
        return $out.Result.Trim()
    } finally { $process.Dispose() }
}
