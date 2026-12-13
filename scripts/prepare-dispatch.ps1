#requires -Version 7.3
[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Delivery,[switch]$Quick,[string]$Out)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    if (!$SkipBuild) { & "$root/scripts/build-web.ps1" }
    if (!$Out) { $Out = "$root/build/dispatch-cloud" }
    $null = [IO.Directory]::CreateDirectory($Out)
    $outDir = (Resolve-Path -LiteralPath $Out).Path
    $server = "$root/templates/dispatch"
    if ($outDir -eq (Resolve-Path -LiteralPath $server).Path) { throw 'Choose a separate deployment folder.' }
    if ((Get-ChildItem -Force -LiteralPath $outDir) -and !(Test-Path "$outDir/.dispatch-template")) {
        throw 'Choose an empty folder for a new template.'
    }
    Set-Content "$outDir/.dispatch-template" 'Dispatch template 1'
    foreach ($path in 'Cargo.toml','Cargo.lock','src','sql','rune-laravel') {
        Copy-Item -Recurse -Force -LiteralPath "$server/$path" -Destination $outDir
    }
    $protocol = [IO.Directory]::CreateDirectory("$outDir/crates/rune-grid-protocol").FullName
    foreach ($path in 'Cargo.toml','src') {
        Copy-Item -Recurse -Force -LiteralPath "$root/crates/rune-grid-protocol/$path" -Destination $protocol
    }
    $manifest = (Get-Content -Raw "$server/Cargo.toml").Replace('../../crates/rune-grid-protocol','crates/rune-grid-protocol')
    Set-Content "$outDir/Cargo.toml" $manifest -NoNewline
    Set-Content "$outDir/.gitignore" @('/target/','/.env','/storage/')
    $public = [IO.Directory]::CreateDirectory("$outDir/public").FullName
    foreach ($path in 'snippets','suite.js','suite-webgl.js','suite_bg.wasm','suite-webgl_bg.wasm','app.js','app-webgl.js','app_bg.wasm','app-webgl_bg.wasm','Inter-Regular.ttf','Inter-Medium.ttf','Inter-SemiBold.ttf','Inter-LICENSE.txt','IBMPlexMono-LICENSE.txt') {
        Copy-Item -Recurse -Force -LiteralPath "$root/build/web-grid/$path" -Destination $public
    }
    Get-ChildItem -File "$server/web" | Copy-Item -Destination $public -Force
    if ($Delivery) {
        $target = "$root/build/size-target"
        foreach ($bundle in 'app','app-webgl') {
            $features = if ($bundle -eq 'app-webgl') { @('--features','web-grid/webgl,grid-apps/webgl') } else { @() }
            cargo build --manifest-path components/Cargo.toml --locked --target-dir $target --profile delivery -p web-grid -p grid-apps --target wasm32-unknown-unknown --jobs 5 @features
            foreach ($package in 'web_grid','grid_apps') {
                $outName = if ($package -eq 'web_grid') { $bundle } else { $bundle.Replace('app','suite') }
                & "$root/build/web-tools/bin/wasm-bindgen" --target web --out-name $outName --out-dir $public --remove-name-section --no-typescript "$target/wasm32-unknown-unknown/delivery/$package.wasm"
            }
        }
    }
    foreach ($file in Get-ChildItem $public -File -Recurse) {
        if ($file.Extension -notin '.wasm','.js','.css','.ttf','.html') {continue}
        if (!$Quick -and $file.Extension -eq '.wasm') {
            $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
            $cache = "$root/build/$hash.wasm.br"
            if (Test-Path -LiteralPath $cache) {
                Copy-Item -LiteralPath $cache -Destination "$($file.FullName).br" -Force
                Write-Host $file.Name (Get-Item -LiteralPath $cache).Length 'cached Brotli bytes'
                continue
            }
        }
        $inputBytes = [IO.File]::ReadAllBytes($file.FullName)
        $buffer = [IO.MemoryStream]::new()
        $level = if ($Quick) {[IO.Compression.CompressionLevel]::Fastest} else {[IO.Compression.CompressionLevel]::SmallestSize}
        $compress = [IO.Compression.BrotliStream]::new($buffer,$level,$true)
        try { $compress.Write($inputBytes,0,$inputBytes.Length) } finally { $compress.Dispose() }
        [IO.File]::WriteAllBytes("$($file.FullName).br",$buffer.ToArray())
        if ($file.Extension -eq '.wasm') {
            Write-Host $file.Name $buffer.Length 'Brotli bytes'
            if (!$Quick) { Copy-Item -LiteralPath "$($file.FullName).br" -Destination $cache -Force }
        }
        $buffer.Dispose()
    }
    if (!$PSBoundParameters.ContainsKey('Out')) {
        $null = [IO.Directory]::CreateDirectory("$server/public")
        Get-ChildItem -LiteralPath $public | Copy-Item -Destination "$server/public" -Recurse -Force
    }
    Write-Host "Prepared standalone Laravel application in $outDir"
} finally {
    Pop-Location
}
