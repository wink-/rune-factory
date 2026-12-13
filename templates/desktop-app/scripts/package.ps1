#requires -Version 7.3
[CmdletBinding()]
param()

. "$PSScriptRoot/common.ps1"
if (-not $IsWindows) { throw 'This packager targets Windows.' }

. "$PSScriptRoot/archive.ps1"
Push-Location -LiteralPath $root
try {
    & "$PSScriptRoot/check.ps1"
    $fastInfo = Get-WorkspaceInfo $root
    $uiInfo = Get-WorkspaceInfo $studio
    $version = Test-AppVersion $fastInfo $uiInfo
    cargo build --release --locked -p "$app-cli"
    cargo build --release --locked --manifest-path (Join-Path $studio 'Cargo.toml')

    $outDir = Join-Path $root "build/packages/$app-$version"
    $cliName = "$app-cli.exe"
    $uiName = "$app-studio.exe"
    $files = [ordered]@{
        $cliName = Join-Path $fastInfo.target_directory "release/$cliName"
        $uiName = Join-Path $uiInfo.target_directory "release/$uiName"
        'LICENSE' = Join-Path $root 'LICENSE'
    }
    New-VerifiedArchive -OutDir $outDir -BaseName "$app-$version" -Files $files -Workspaces @($root, $studio) -Check {
        param($extracted)
        $cli = Join-Path $extracted $cliName
        if ((Invoke-OfflineBinary $cli @('--version')) -cne "$app-cli $version") { throw 'Extracted CLI version mismatch' }
        $null = Invoke-OfflineBinary $cli @('replay')
        if ((Invoke-OfflineBinary (Join-Path $extracted $uiName) @('--version')) -cne "$app-studio $version") {
            throw 'Extracted Studio version mismatch'
        }
    } | Format-List
} finally { Pop-Location }
