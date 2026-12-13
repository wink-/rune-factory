#requires -Version 7.3
[CmdletBinding()]
param()

. "$PSScriptRoot/common.ps1"
. "$PSScriptRoot/scenes.ps1"

Push-Location -LiteralPath $root
try {
    $report = [ordered]@{ app = $app; status = 'failed'; scenes = @() }
    $null = [IO.Directory]::CreateDirectory((Join-Path $root 'build'))
    $catalog = Get-Content -LiteralPath 'gallery.json' -Raw | ConvertFrom-Json -AsHashtable
    $info = Get-WorkspaceInfo $studio
    $report.version = Test-AppVersion (Get-WorkspaceInfo $root) $info
    Push-Location -LiteralPath $studio
    try {
        rune pins check
        $report.rune = (Get-Content .rune-pin.json -Raw | ConvertFrom-Json).rev
        cargo test --locked --example gallery --example minimal
        cargo build --locked --example gallery --example minimal
    } finally { Pop-Location }

    $bin = Join-Path $info.target_directory 'debug/examples'
    $report.scenes = @(Test-Scenes (Join-Path $bin "gallery$suffix") $catalog)
    $report.scenes += @(Test-Scenes (Join-Path $bin "minimal$suffix") $catalog.minimal)
    $images = @{}
    foreach ($render in $report.scenes) {
        $images[$render.scene] = [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $root $render.png)))
    }
    foreach ($sample in $catalog.samples) {
        if ($sample.source -cnotmatch '^examples/(gallery/)?[a-z]+\.rs$') { throw "Invalid example path $($sample.source)" }
        $sample.code = Get-Content -LiteralPath (Join-Path $studio $sample.source) -Raw
        foreach ($scene in $sample.scenes) {
            if ($images.Keys -cnotcontains $scene) { throw "Missing example scene $scene" }
        }
    }
    $data = @{ rev = $report.rune; samples = $catalog.samples; images = $images; renders = $report.scenes }
    $json = $data | ConvertTo-Json -Depth 12 -Compress -EscapeHandling EscapeHtml
    $template = Get-Content -LiteralPath "$PSScriptRoot/gallery.html" -Raw
    $template.Replace('@@CATALOG@@', $json) | Set-Content -LiteralPath 'build/gallery.html' -Encoding utf8
    $report.status = 'passed'
    Write-Host "Offline component gallery in $root/build/gallery.html"
} catch {
    $report.error = $_.Exception.Message
    throw
} finally {
    try { $report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath 'build/gallery.json' -Encoding utf8 }
    finally { Pop-Location }
}
