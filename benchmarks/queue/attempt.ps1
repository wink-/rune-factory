#requires -Version 7.3
param([ValidateSet('start','build','test','finish')][string]$Step)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
$run=Get-Content "$PSScriptRoot/run.json" -Raw | ConvertFrom-Json
$env:CARGO_TARGET_DIR=$run.target
$log="$PSScriptRoot/events.jsonl"
function Write-Event($event,$success) {
    [ordered]@{step=$event;utc=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds();ok=$success} |
        ConvertTo-Json -Compress | Add-Content -LiteralPath $log
}
Push-Location -LiteralPath $run.studio
try {
    if ($Step -eq 'start') {
        if(Test-Path -LiteralPath $log){throw 'This trial already started'}
        Write-Event $Step $true
        return
    }
    if (!(Test-Path -LiteralPath $log)){throw 'Start the timer first'}
    $ok=$false
    try {
        Write-Event "$Step-begin" $true
        if($Step -eq 'build'){cargo build --locked --example $run.id --message-format short}
        else {
            cargo test --locked --example $run.id
            if ($Step -eq 'finish') {
                cargo fmt --check
                cargo clippy --locked --example $run.id -- -D warnings
                cargo build --locked --example $run.id
                $exe=Join-Path $run.target "debug/examples/$($run.id)$(if ($IsWindows){'.exe'})"
                foreach($scene in 'light','dark'){
                    & $exe --snap "$PSScriptRoot/$scene.png" --size 960x600 --scene $scene
                }
                & $exe --snap "$PSScriptRoot/narrow.png" --size 480x600 --scene light
            }
        }
        $ok=$true
    } finally {Write-Event $Step $ok}
} finally {Pop-Location}
