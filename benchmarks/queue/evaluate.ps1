#requires -Version 7.3
param([Parameter(Mandatory)][string]$Id)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
if($Id -cnotmatch '^[a-z]{3,16}$'){throw 'Invalid trial ID'}
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
$dest="$repo/build/benchmark/$Id"
$run=Get-Content "$dest/run.json" -Raw|ConvertFrom-Json
$events=@(Get-Content "$dest/events.jsonl"|ForEach-Object { $_|ConvertFrom-Json })
$builds=@($events|Where-Object step -eq build)
$first=@($builds|Where-Object ok|Select-Object -First 1)
$finish=@($events|Where-Object { $_.step -eq 'finish' -and $_.ok }|Select-Object -Last 1)
if(!$finish.Count -or !$first.Count){throw 'Missing successful build or finish event'}
if((Get-FileHash "$dest/brief.md").Hash -ne (Get-FileHash "$PSScriptRoot/brief.md").Hash){throw 'Brief drift'}
$source=Join-Path $run.studio "examples/$Id"
$env:CARGO_TARGET_DIR=$run.target
$copy=Join-Path $run.studio "examples/judge$Id"
if (Test-Path $copy){throw "Already evaluated $Id"}
Copy-Item -LiteralPath $source -Destination $copy -Recurse
Copy-Item -LiteralPath "$PSScriptRoot/acceptance.rs" -Destination "$copy/acceptance.rs"
Add-Content "$copy/main.rs" -Value "`n#[cfg(test)] mod acceptance;"
Push-Location -LiteralPath $run.studio
try{
    $PSNativeCommandUseErrorActionPreference=$false
    cargo test --locked --example "judge$Id" -- acceptance:: --test-threads=1 *> "$dest/acceptance.log"
    $code=$LASTEXITCODE
    $log=Get-Content "$dest/acceptance.log" -Raw
    $cases=[ordered]@{}
    foreach($m in [regex]::Matches($log,'test acceptance::(\w+) \.\.\. (ok|FAILED)')){ $cases[$m.Groups[1].Value]=$m.Groups[2].Value }
    if ($cases.Count -ne 8){Get-Content "$dest/acceptance.log" -Tail 25;throw 'Incomplete acceptance run'}
    $failed=@($events|Where-Object {!$_.ok})
    $files=Get-ChildItem $source -File -Recurse -Filter '*.rs'
    $result=[ordered]@{id=$Id;brief=$run.brief;skill=$run.skill;tests=(Get-FileHash "$PSScriptRoot/acceptance.rs").Hash
        firstBuild=$builds[0].ok;buildSeconds=($first[0].utc-$events[0].utc)/1000
        verifiedSeconds=($finish[0].utc-$events[0].utc)/1000;failedChecks=$failed.Count
        rustLines=($files|Get-Content|Measure-Object -Line).Lines;acceptance=$cases;exitCode=$code}
    $result|ConvertTo-Json -Depth 6|Set-Content "$dest/score.json"
    Get-Content "$dest/score.json"
}finally{Pop-Location}
