#requires -Version 7.3
[CmdletBinding()]
param([switch]$Setup)
$repo = Split-Path -Parent $PSScriptRoot
. "$repo/templates/desktop-app/scripts/common.ps1"
. "$repo/templates/desktop-app/scripts/archive.ps1"
Push-Location -LiteralPath $repo
try {
    & "$repo/scripts/check-web.ps1" -Setup:$Setup
    & "$root/scripts/gallery.ps1"
    python scripts/validate-gallery.py $root
    $info = Get-WorkspaceInfo $repo
    $version = ($info.packages | Where-Object name -eq 'factory-cli').version
    if ((Get-Content CHANGELOG.md) -cnotcontains "## $version") { throw "No release entry for $version" }
    $out = [IO.Directory]::CreateDirectory("$repo/build/packages/rune-factory-$version").FullName
    $name = "rune-factory-$version-gallery"
    $guide = Get-Content "$root/build/gallery.html" -Raw
    $index = Join-Path $out 'index.html'
    [IO.File]::WriteAllText($index, $guide.Replace('<html lang="en">','<html lang="en" data-demo="dispatch">'))
    $files = [ordered]@{ 'index.html' = $index; 'LICENSE' = "$repo/LICENSE" }
    $web = "$repo/build/web-grid"
    foreach ($path in 'index.html','start.js','app.js','app_bg.wasm','app-webgl.js','app-webgl_bg.wasm',
        'Inter-Regular.ttf','Inter-Medium.ttf','Inter-SemiBold.ttf','Inter-LICENSE.txt','IBMPlexMono-LICENSE.txt') {
        $files["dispatch/$path"] = Join-Path $web $path
    }
    # Only include generated JS imported by the two standalone Dispatch modules.
    foreach ($module in 'app.js','app-webgl.js') {
        $js = Get-Content -Raw -LiteralPath (Join-Path $web $module)
        foreach ($match in [regex]::Matches($js, '["'']\./(snippets/[a-zA-Z0-9_./-]+\.js)["'']')) {
            $path = $match.Groups[1].Value
            $files["dispatch/$path"] = Join-Path $web $path
        }
    }
    $result = New-VerifiedArchive -OutDir $out -BaseName $name -Files $files -Workspaces @("$repo/components") -Target wasm32-unknown-unknown -Check {
        param($extracted)
        node scripts/browser/gallery.mjs $extracted
    }
    [IO.File]::WriteAllText("$out/$name.zip.sha256", "$($result.Hash)  $name.zip`n")
    $result | Format-List
} finally { Pop-Location }
