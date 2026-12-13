#requires -Version 7.3
param([Parameter(Mandatory)][string]$Id,[Parameter(Mandatory)][string]$Skill)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
if($Id -cnotmatch '^[a-z]{3,16}$'){throw 'Use a new short lowercase trial name'}
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
$skillDir=(Resolve-Path -LiteralPath $Skill).Path
$dest=Join-Path $repo "build/benchmark/$Id"
if(Test-Path -LiteralPath $dest){throw "Refusing to overwrite $dest"}
$null=[IO.Directory]::CreateDirectory($dest)
Copy-Item -LiteralPath $skillDir -Destination "$dest/skill" -Recurse
Copy-Item -LiteralPath "$PSScriptRoot/attempt.ps1","$PSScriptRoot/brief.md" -Destination $dest
$env:CARGO_TARGET_DIR=(cargo metadata --format-version 1 --locked --no-deps --manifest-path "$repo/templates/desktop-app/crates/pulse-studio/Cargo.toml"|ConvertFrom-Json).target_directory
Push-Location -LiteralPath $dest
try{
    rf new $Id
    $studio=Join-Path $dest "$Id/crates/$Id-studio"
    Set-Location -LiteralPath $studio
    $path=[IO.Path]::GetRelativePath($studio,"$repo/components/rune-extras").Replace('\','/')
    $manifest=Get-Content Cargo.toml -Raw
    $manifest=$manifest.Replace('[dev-dependencies]',('[dev-dependencies]'+[Environment]::NewLine+'rune-extras = { path = "'+$path+'" }'))
    Set-Content Cargo.toml ($manifest+[Environment]::NewLine+'[[example]]'+[Environment]::NewLine+'name = "'+$Id+'"'+[Environment]::NewLine+'test = true')
    $null=[IO.Directory]::CreateDirectory("$studio/examples/$Id")
    Set-Content "examples/$Id/main.rs" "#![forbid(unsafe_code)]`nfn main() {}"
    cargo build --offline --example $Id
    $hashes=@(Get-ChildItem "$dest/skill" -Recurse -File|Sort-Object FullName|Get-FileHash|ForEach-Object Hash)
    @{id=$Id;studio=$studio;target=$env:CARGO_TARGET_DIR;skill=$hashes;brief=(Get-FileHash "$dest/brief.md").Hash} |
        ConvertTo-Json | Set-Content "$dest/run.json"
    Write-Host "Prepared $dest"
}finally{Pop-Location}
