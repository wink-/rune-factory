#requires -Version 7.3
[CmdletBinding()]
param()

# A fixed list catches renamed or missing cases even when cargo exits successfully.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
$originalTarget = $env:CARGO_TARGET_DIR
$cases = [ordered]@{
    profiles = @('conflicts_only_across_simultaneous_actions','round_trip_clear_reset_and_bad_preferences','failed_write_preserves_active_keys')
    settings = @('recorder_conflict_then_change_and_palette','clear_cancel_reset_and_return_to_field','navigation_labels_and_text_aliases')
    grid = @('grid_and_field_clipboards_are_independent','edit_selected_visible_row','replaced_native_grid_chord','palette_selects_rows_after_the_grid_remounts')
    other_components = @('component_contexts','sheet_and_timeline','dock_and_graph')
    applications = @('explorer','portfolio','folders','projects','automate')
}
Push-Location -LiteralPath $root
try {
    $null = [IO.Directory]::CreateDirectory("$root/build")
    $info = cargo metadata --manifest-path templates/desktop-app/crates/pulse-studio/Cargo.toml --locked --no-deps --format-version 1
    if ($LASTEXITCODE) { throw 'Could not resolve the shared Studio target' }
    $env:CARGO_TARGET_DIR = ($info | ConvertFrom-Json).target_directory
    cargo test --offline --locked --manifest-path components/Cargo.toml --workspace --no-fail-fast -- ::keyboard_ --format pretty *> build/keyboard.log
    $code = $LASTEXITCODE
    $lines = Get-Content -LiteralPath build/keyboard.log
    $results = @(foreach ($area in $cases.Keys) {
        foreach ($case in $cases[$area]) {
            $passed = @($lines -cmatch "^test [a-z_:]+::keyboard_$case \.\.\. ok$").Count -eq 1
            [ordered]@{ area=$area; case=$case; passed=$passed }
        }
    })
    $score = @($results | Where-Object passed).Count
    $pin = Get-Content -LiteralPath components/.rune-pin.json -Raw | ConvertFrom-Json
    [ordered]@{ version=1; rev=$pin.rev; passed=$score; total=$results.Count; exitCode=$code; cases=$results } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath build/keyboard.json
    Write-Host "Keyboard checks $score/$($results.Count) in build/keyboard.json"
    if ($code -or $score -ne $results.Count) {
        $lines | Out-Host
        throw 'Keyboard checks failed or did not run exactly once'
    }
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    Pop-Location
}
