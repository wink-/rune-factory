#requires -Version 7.3
[CmdletBinding()]
param()

# A fixed list catches renamed or missing cases even when cargo exits successfully. The
# list is also closed: a keyboard test that runs but is not listed fails the gate, so a new
# case cannot run uncounted.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($IsWindows) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$root = Split-Path -Parent $PSScriptRoot
$originalTarget = $env:CARGO_TARGET_DIR
# Rust tools print UTF-8. Decode their output as UTF-8 under any console code page, or a
# label with a "·" in it compares unequal and is reported as stale.
$originalEncoding = [Console]::OutputEncoding
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { }
$cases = [ordered]@{
    profiles = @('conflicts_only_across_simultaneous_actions','round_trip_clear_reset_and_bad_preferences','failed_write_preserves_active_keys')
    settings = @('recorder_conflict_then_change_and_palette','clear_cancel_reset_and_return_to_field','navigation_labels_and_text_aliases')
    grid = @('grid_and_field_clipboards_are_independent','edit_selected_visible_row','replaced_native_grid_chord','palette_selects_rows_after_the_grid_remounts')
    other_components = @('component_contexts','sheet_and_timeline','dock_and_graph')
    workflows = @('kanban_moves_reorders_and_removes_without_a_pointer','tag_picker_adds_removes_and_undoes_without_a_pointer','wizard_rail_and_shortcuts_work_from_the_field_and_the_rail','transfer_list_assigns_and_reorders_without_losing_focus')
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
    $ran = @(foreach ($line in $lines) {
        if ($line -cmatch '^test (.+) \.\.\. (ok|FAILED|ignored)$') {
            $name = $Matches[1]
            $outcome = $Matches[2]
            # Accept root-level tests as well as module paths. Any other test line that the
            # filter ran (a doc-test or an unprefixed name) stays uncounted and fails.
            if ($name -cmatch '^(?:[a-z0-9_:]+::)?keyboard_([a-z0-9_]+)$') {
                [pscustomobject]@{ case = $Matches[1]; outcome = $outcome }
            } else {
                [pscustomobject]@{ case = $name; outcome = $outcome }
            }
        }
    })
    $listed = @($cases.Values | ForEach-Object { $_ })
    $uncounted = @($ran | Where-Object { $listed -cnotcontains $_.case } | Select-Object -ExpandProperty case -Unique)
    $results = @(foreach ($area in $cases.Keys) {
        foreach ($case in $cases[$area]) {
            $passed = @($ran | Where-Object { $_.case -ceq $case -and $_.outcome -eq 'ok' }).Count -eq 1
            [ordered]@{ area = $area; case = $case; passed = $passed }
        }
    })
    $score = @($results | Where-Object passed).Count
    $pin = Get-Content -LiteralPath components/.rune-pin.json -Raw | ConvertFrom-Json
    [ordered]@{ version = 1; rev = $pin.rev; passed = $score; total = $results.Count; exitCode = $code; uncounted = $uncounted; cases = $results } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath build/keyboard.json
    Write-Host "Keyboard checks $score/$($results.Count) in build/keyboard.json"
    if ($uncounted.Count) {
        $lines | Out-Host
        throw "Keyboard tests ran outside the case list: $($uncounted -join ', '). Add them to `$cases."
    }
    if ($code -or $score -ne $results.Count) {
        $lines | Out-Host
        throw 'Keyboard checks failed or did not run exactly once'
    }
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    try { [Console]::OutputEncoding = $originalEncoding } catch { }
    Pop-Location
}
