function Write-Notices([string]$Path, [string[]]$Workspaces, [string]$Target) {
    if (!$Target) {
        $hostLine = rustc -vV | Where-Object { $_ -like 'host: *' }
        $Target = $hostLine.Substring(6)
    }
    $packages = foreach ($folder in $Workspaces) {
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


function New-VerifiedArchive {
    param([string]$OutDir, [string]$BaseName, [Collections.IDictionary]$Files,
        [string[]]$Workspaces, [scriptblock]$Check, [string]$Target)
    if ($BaseName -cnotmatch '^[a-zA-Z0-9_.-]+$') { throw 'Invalid package name' }
    $stage = $null
    try {
        $null = [IO.Directory]::CreateDirectory($outDir)
        $stage = [IO.Directory]::CreateDirectory((Join-Path $outDir ([guid]::NewGuid().ToString('N')))).FullName
        $files['THIRD-PARTY-NOTICES.txt'] = Join-Path $stage 'THIRD-PARTY-NOTICES.txt'
        Write-Notices $files['THIRD-PARTY-NOTICES.txt'] $Workspaces $Target
        foreach ($name in $files.Keys) {
            if ($name -cnotmatch '^[a-zA-Z0-9_.-]+(/[a-zA-Z0-9_.-]+)*$' -or $name.Split('/') -contains '..') {
                throw "Unsafe archive entry $name"
            }
        }
        $hashes = @{}
        $manifest = foreach ($name in $files.Keys) {
            $hashes[$name] = (Get-FileHash -LiteralPath $files[$name]).Hash
            "$($hashes[$name])  $name"
        }
        $files['SHA256SUMS.txt'] = Join-Path $stage 'SHA256SUMS.txt'
        [IO.File]::WriteAllText($files['SHA256SUMS.txt'], ($manifest -join "`n") + "`n")
        $zip = Join-Path $stage "$BaseName.zip"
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
        & $Check $extracted | Out-Host
        $final = Join-Path $outDir "$BaseName.zip"
        [IO.File]::Move($zip, $final, $true)
        Get-FileHash -LiteralPath $final
    } finally {
        if ($stage) {
            $resolved = (Resolve-Path -LiteralPath $stage).Path
            if ((Split-Path -Parent $resolved) -eq (Resolve-Path -LiteralPath $outDir).Path -and
                (Split-Path -Leaf $resolved) -cmatch '^[0-9a-f]{32}$') {
                Remove-Item -LiteralPath $resolved -Recurse -Force
            }
        }
    }
}
