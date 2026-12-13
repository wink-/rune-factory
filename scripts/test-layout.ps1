#requires -Version 7.3
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../templates/desktop-app/scripts/layout.ps1"

function New-SceneFixture {
    @{
        viewport = @(400, 200)
        warnings = @()
        elements = @(@{ path = '#0' })
        accessibility = @{
            children = @(
                @{ key = 'apply'; role = 'button'; name = 'Apply'; bounds = @(10, 10, 90, 25); actions = @('focus', 'click') }
                @{ key = 'mode'; role = 'switch'; name = 'Mode'; bounds = @(100, 10, 70, 25); actions = @('focus', 'click'); states = @('checked') }
                @{ key = 'row'; role = 'label'; bounds = @(10, 500, 100, 18) }
            )
        }
    }
}

$contract = @{
    controls = @{ apply = 'button' }
    byScene = @{ edit = @{ mode = 'switch' } }
    separate = @(@('apply', 'mode'), @('mode', 'apply'))
}
$good = Test-SceneLayout (New-SceneFixture) $contract edit
if ($good.Count -ne 2 -or $good['apply'].name -cne 'Apply') { throw 'Lost verified controls' }
if ($good['mode'].states[0] -cne 'checked') { throw 'Lost switch state' }
function Assert-Diagnostic([string]$Pattern, [scriptblock]$Break) {
    $tree = New-SceneFixture
    & $Break $tree $tree.accessibility.children[0]
    try {
        $null = Test-SceneLayout $tree $contract edit
    } catch {
        if ($_.Exception.Message -cnotmatch $Pattern) { throw }
        return
    }
    throw "Did not detect $Pattern"
}
Assert-Diagnostic 'edit > apply.*found 0' { param($t,$c) $c.key = 'Apply' }
Assert-Diagnostic 'edit > apply.*found 2' { param($t,$c) $t.accessibility.children += $c }
Assert-Diagnostic 'expected role button' { param($t,$c) $c.role = 'label' }
Assert-Diagnostic 'accessible name' { param($t,$c) $c.name = '  ' }
Assert-Diagnostic "lacks 'focus'" { param($t,$c) $c.actions = @('click') }
Assert-Diagnostic 'outside viewport' { param($t,$c) $c.bounds[0] = -5 }
Assert-Diagnostic 'overlap' { param($t,$c) $c.bounds[0] = 25 }
Assert-Diagnostic 'no visible area' { param($t,$c) $c.bounds[2] = 0 }
Assert-Diagnostic 'infinite coordinate' { param($t) $t.viewport[0] = [double]::NaN }
Assert-Diagnostic 'Rune warning.*overflow' { param($t) $t.warnings = @('overflow') }
Assert-Diagnostic 'edit > mode.*expected role switch' { param($t) $t.accessibility.children[1].role = 'label' }
Assert-Diagnostic 'edit > mode.*checked' { param($t) $t.accessibility.children[1].states = @() }
Assert-Diagnostic 'edit > mode.*checked' { param($t) $t.accessibility.children[1].states = @('checked','unchecked') }
Write-Host 'Layout and accessibility diagnostics passed'
