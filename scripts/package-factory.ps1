#requires -Version 7.3
[CmdletBinding()]
param()

$repo = Split-Path -Parent $PSScriptRoot
. "$repo/templates/desktop-app/scripts/common.ps1"
. "$repo/templates/desktop-app/scripts/archive.ps1"
if (!$IsWindows -or (rustc -vV) -cnotcontains 'host: x86_64-pc-windows-msvc') {
    throw 'This package targets Windows x64 MSVC.'
}

Push-Location -LiteralPath $repo
try {
    & "$PSScriptRoot/check.ps1"
    $info = Get-WorkspaceInfo $repo
    $version = ($info.packages | Where-Object name -eq 'factory-cli').version
    if (!$version -or (Get-Content CHANGELOG.md) -cnotcontains "## $version") {
        throw "No release entry for $version"
    }
    if ((Get-FileHash LICENSE).Hash -cne (Get-FileHash templates/desktop-app/LICENSE).Hash) {
        throw 'Starter license differs from the Factory license.'
    }
    cargo build --locked --release -p factory-cli
    $files = [ordered]@{
        'rf.exe' = Join-Path $info.target_directory 'release/rf.exe'
        'LICENSE' = Join-Path $repo 'LICENSE'
        'QUICKSTART.md' = Join-Path $repo 'docs/quickstart.md'
    }
    $skill = Join-Path $repo '.agents/skills/rune-builder'
    foreach ($file in Get-ChildItem -LiteralPath $skill -File -Recurse | Sort-Object FullName) {
        $key = [IO.Path]::GetRelativePath($skill, $file.FullName).Replace('\','/')
        if ($key -cnotmatch '^(SKILL\.md|agents/openai\.yaml|references/[a-z-]+\.md)$') { throw "Unexpected skill file $key" }
        $files["rune-builder/$key"] = $file.FullName
    }
    $out = Join-Path $repo "build/packages/rune-factory-$version"
    $name = "rune-factory-$version-windows-x64"
    $result = New-VerifiedArchive -OutDir $out -BaseName $name -Files $files -Workspaces @($repo, "$repo/components", $root, $studio) -Check {
        param($extracted)
        $rf = Join-Path $extracted 'rf.exe'
        if ((Invoke-OfflineBinary $rf @('--version')) -cne "rf $version") { throw 'Extracted CLI version mismatch' }
        $doctor = Invoke-OfflineBinary $rf @('doctor','--json') | ConvertFrom-Json
        if (!$doctor.ok -or $doctor.rf -cne $version) { throw 'Extracted doctor failed' }
        if (!(Test-Path -LiteralPath "$extracted/rune-builder/SKILL.md")) { throw 'Missing skill' }
        $original = $env:CARGO_TARGET_DIR
        $env:CARGO_TARGET_DIR = (Get-WorkspaceInfo $studio).target_directory
        Push-Location -LiteralPath $extracted
        try {
            & $rf demo smoke-test
            Push-Location -LiteralPath smoke-test
            try {
                $item = & $rf inspect --scene overview --key theme --json | ConvertFrom-Json
                if ($item.scenes.overview.theme.states -cnotcontains 'checked') { throw 'Generated controls failed' }
            } finally { Pop-Location }
        } finally {
            Pop-Location
            $env:CARGO_TARGET_DIR = $original
        }
    }
    [IO.File]::WriteAllText("$out/$name.zip.sha256", "$($result.Hash)  $name.zip`n")
    $result | Format-List
} finally { Pop-Location }
