#requires -Version 7.3
[CmdletBinding()]
param()

$repo = Split-Path -Parent $PSScriptRoot
. "$repo/templates/desktop-app/scripts/common.ps1"
. "$repo/templates/desktop-app/scripts/scenes.ps1"
$root = $repo
$originalTarget = $env:CARGO_TARGET_DIR
Push-Location -LiteralPath $repo
try {
    $env:CARGO_TARGET_DIR = (Get-WorkspaceInfo $studio).target_directory
    $info = Get-WorkspaceInfo "$root/components"
    $pkg = $info.packages | Where-Object name -eq 'rune-workbench'
    $pin = Get-Content "$studio/.rune-pin.json" -Raw | ConvertFrom-Json
    $runeDep = @($pkg.dependencies | Where-Object name -eq 'rune')
    if ($runeDep.Count -ne 1 -or $runeDep[0].features -cnotcontains 'tooling' -or
        $runeDep[0].source -notlike "*$($pin.rev)*") { throw 'Check workbench Rune tooling and revision' }
    cargo build --manifest-path components/Cargo.toml --locked -p rune-workbench --bins
    $apps = [ordered]@{
        explorer = [ordered]@{
            orders = @{results='grid';run='button'}; summary = @{results='grid';connect='button'}
            error = @{recover='button'}; empty = @{recover='button'}
        }
        portfolio = [ordered]@{
            portfolio = @{holdings='grid';play='button'}; light = @{holdings='grid';period='button'}
            shortcuts = @{'keys-reset-all'='button';'record-app.commands'='button'}
            commands = @{'action-menu-app.keys'='button'}
            recent = @{holdings='grid';tick='button'}
        }
        folders = [ordered]@{
            files = @{folders='tree-grid';open='button'}; nested = @{up='button';paste='button'}
            collision = @{paste='button';go='button'}
        }
        projects = [ordered]@{
            board = @{new='button';save='button'}; editing = @{'task-submit'='button';cancel='button'}
            blocked = @{'step-5'='button';load='button'}
        }
        automate = [ordered]@{
            workflow = @{flow='group';run='button'}; disconnected = @{'flow-undo'='button';run='button'}
            pending = @{insert='button';op='button'}
        }
    }
    $catalog = Get-Content components/catalog.json -Raw | ConvertFrom-Json
    if (Compare-Object $catalog.design.consumers @($apps.Keys) -CaseSensitive) { throw 'Workbench catalog drift' }
    $results = [ordered]@{}
    foreach ($name in $apps.Keys) {
        $byScene = $apps[$name]
        $contract = @{ scenes=@($byScene.Keys); controls=@{theme='button';density='button';'open-keys'='button'}
            byScene=$byScene; separate=,@('theme','density') }
        $exe = Join-Path $env:CARGO_TARGET_DIR "debug/$name$suffix"
        $items = if ($name -eq 'portfolio') {
            # The two full-window panels replace the app header.
            foreach ($scene in $byScene.Keys) {
                $active = $contract.Clone()
                if ($scene -in 'shortcuts','commands') {
                    $active.controls = @{'keys-switch'='button';'keys-done'='button'}
                    $active.separate = ,@('keys-switch','keys-done')
                }
                Test-Scenes $exe $active $scene
            }
        } else { Test-Scenes $exe $contract }
        $scene = $items[0].scene
        $small = (Split-Path $items[0].png -Parent) + '/compact.png'
        $null = Invoke-OfflineBinary $exe @('--snap', (Join-Path $root $small), '--scene', $scene, '--size', '480x600', '--settle')
        $results[$name] = @{ scenes=$items; narrow=$small.Replace('\','/'); sha256=(Get-FileHash $small).Hash }
    }
    $results | ConvertTo-Json -Depth 25 | Set-Content build/apps.json
    python scripts/apps-guide.py
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    Pop-Location
}
