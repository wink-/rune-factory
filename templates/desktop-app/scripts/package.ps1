#requires -Version 7.3
[CmdletBinding()]
param()

. "$PSScriptRoot/common.ps1"
if (-not $IsWindows) { throw 'This packager targets Windows.' }

function Write-Notices([string]$Path) {
    $hostLine = rustc -vV | Where-Object { $_ -like 'host: *' }
    $target = $hostLine.Substring(6)
    $packages = foreach ($folder in $root, $studio) {
        $json = cargo metadata --locked --format-version 1 --filter-platform $target --manifest-path (Join-Path $folder 'Cargo.toml')
        ($json | ConvertFrom-Json -AsHashtable -Depth 100).packages | Where-Object { $_.source }
    }
    $out = [Text.StringBuilder]::new()
    $seen = @{}
    foreach ($pkg in ($packages | Sort-Object -Property { $_.id } -Unique)) {
        $null = $out.AppendLine("$($pkg.name) $($pkg.version)  $($pkg.license)  $($pkg.repository)")
        $dir = Split-Path -Parent $pkg.manifest_path
        $files = @(Get-ChildItem -LiteralPath $dir -File | Where-Object {
            $_.Name -match '^(LICENSE|LICENCE|COPYING|COPYRIGHT|NOTICE|UNLICENSE)([._-].*)?$'
        })
        if ($pkg.license_file) { $files += Get-Item -LiteralPath (Join-Path $dir $pkg.license_file) }
        if ($pkg.source -like 'git+*') {
            $checkout = git -C $dir rev-parse --show-toplevel
            foreach ($file in 'LICENSE','THIRD_PARTY_NOTICES.md') {
                $candidate = Join-Path $checkout $file
                if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                    $files += Get-Item -LiteralPath $candidate
                }
            }
        }
        foreach ($file in ($files | Sort-Object Name)) {
            $hash = (Get-FileHash -LiteralPath $file.FullName).Hash
            if ($seen.ContainsKey($hash)) {
                $null = $out.AppendLine("  $($file.Name) text under $($seen[$hash])")
            } else {
                $seen[$hash] = "$($pkg.name) $($pkg.version)"
                $null = $out.AppendLine($file.Name).AppendLine([IO.File]::ReadAllText($file.FullName))
            }
        }
        $null = $out.AppendLine()
    }
    if ($seen.Count -eq 0) { throw 'No third-party notices collected' }
    [IO.File]::WriteAllText($Path, $out.ToString())
}

$stage = $null
Push-Location -LiteralPath $root
try {
    & "$PSScriptRoot/check.ps1"
    $fastInfo = Get-WorkspaceInfo $root
    $uiInfo = Get-WorkspaceInfo $studio
    $version = Test-AppVersion $fastInfo $uiInfo
    cargo build --release --locked -p "$app-cli"
    cargo build --release --locked --manifest-path (Join-Path $studio 'Cargo.toml')

    $outDir = Join-Path $root "build/packages/$app-$version"
    $null = [IO.Directory]::CreateDirectory($outDir)
    $stage = [IO.Directory]::CreateDirectory((Join-Path $outDir ([guid]::NewGuid().ToString('N')))).FullName
    $cliName = "$app-cli.exe"
    $uiName = "$app-studio.exe"
    $files = [ordered]@{
        $cliName = Join-Path $fastInfo.target_directory "release/$cliName"
        $uiName = Join-Path $uiInfo.target_directory "release/$uiName"
        'THIRD-PARTY-NOTICES.txt' = Join-Path $stage 'THIRD-PARTY-NOTICES.txt'
    }
    Write-Notices $files['THIRD-PARTY-NOTICES.txt']
    $hashes = @{}
    $manifest = foreach ($name in $files.Keys) {
        $hashes[$name] = (Get-FileHash -LiteralPath $files[$name]).Hash
        "$($hashes[$name])  $name"
    }
    $files['SHA256SUMS.txt'] = Join-Path $stage 'SHA256SUMS.txt'
    $manifest | Set-Content -LiteralPath $files['SHA256SUMS.txt'] -Encoding utf8
    $zip = Join-Path $stage "$app-$version.zip"
    $archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
    try {
        foreach ($name in $files.Keys) {
            $entry = $archive.CreateEntry($name)
            $entry.LastWriteTime = [DateTimeOffset]::new(2000,1,1,0,0,0,[TimeSpan]::Zero)
            $source = [IO.File]::OpenRead($files[$name])
            try {
                $stream = $entry.Open()
                try { $source.CopyTo($stream) } finally { $stream.Dispose() }
            } finally { $source.Dispose() }
        }
    } finally { $archive.Dispose() }
    $extracted = Join-Path $stage 'extracted'
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $extracted)
    foreach ($name in $hashes.Keys) {
        if ((Get-FileHash -LiteralPath (Join-Path $extracted $name)).Hash -ne $hashes[$name]) {
            throw "SHA-256 mismatch for $name"
        }
    }
    $cli = Join-Path $extracted $cliName
    if ((Invoke-OfflineBinary $cli @('--version')) -cne "$app-cli $version") { throw 'Extracted CLI version mismatch' }
    $null = Invoke-OfflineBinary $cli @('replay')
    if ((Invoke-OfflineBinary (Join-Path $extracted $uiName) @('--version')) -cne "$app-studio $version") {
        throw 'Extracted Studio version mismatch'
    }
    $final = Join-Path $outDir "$app-$version.zip"
    [IO.File]::Move($zip, $final, $true)
    Get-FileHash -LiteralPath $final | Format-List
} finally {
    Pop-Location
    if ($stage) {
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ((Split-Path -Parent $resolved) -eq (Resolve-Path -LiteralPath $outDir).Path -and
            (Split-Path -Leaf $resolved) -cmatch '^[0-9a-f]{32}$') {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
