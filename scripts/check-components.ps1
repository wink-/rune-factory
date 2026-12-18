#requires -Version 7.3
[CmdletBinding()]
param([switch]$NoRender, [string]$FactoryCli)

$repo = Split-Path -Parent $PSScriptRoot
. "$repo/templates/desktop-app/scripts/common.ps1"
. "$repo/templates/desktop-app/scripts/scenes.ps1"
$root = $repo
$originalTarget = $env:CARGO_TARGET_DIR
# Rust tools print UTF-8. Decode their output as UTF-8 under any console code page, or a
# label with a "·" in it compares unequal and is reported as stale.
$originalEncoding = [Console]::OutputEncoding
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { }
Push-Location -LiteralPath $repo
try {
    $null = [IO.Directory]::CreateDirectory("$root/build")
    if (!$FactoryCli) {
        cargo fmt --all --check
        cargo clippy --workspace --all-targets --locked -- -D warnings
        cargo test --locked --workspace
        cargo build --locked -p factory-cli
        $FactoryCli = Join-Path (Get-WorkspaceInfo $root).target_directory "debug/rf$suffix"
    }
    $FactoryCli = (Resolve-Path -LiteralPath $FactoryCli).Path
    $catalog = & $FactoryCli extras --json | ConvertFrom-Json -AsHashtable
    $pin = Get-Content "$studio/.rune-pin.json" -Raw | ConvertFrom-Json
    if ($catalog.rev -cne $pin.rev) { throw 'Rune Extras and the starter have different Rune pins' }
    foreach ($item in @($catalog.design, $catalog.shortcuts) + $catalog.components) {
        $entry = & $FactoryCli extras $item.id --json | ConvertFrom-Json
        if ($item.ContainsKey('modules')) {
            foreach ($module in $item.modules) {
                $contents = Get-Content "components/rune-extras/src/$module" -Raw
                if ($entry.sources.$module.ReplaceLineEndings() -cne $contents.ReplaceLineEndings()) { throw "Stale $module" }
            }
        }
        $file = Get-Content "components/rune-extras/src/$($item.source)" -Raw
        if ($entry.code.ReplaceLineEndings() -cne $file.ReplaceLineEndings()) {
            throw "Rebuild rf. Source mismatch for $($item.id)"
        }
    }
    cargo run --locked --release -p rune-extras-core --example extras_measure |
        Set-Content build/components-performance.csv
    Get-Content build/components-performance.csv | Out-Host

    # Share dependencies without joining the user interface workspaces.
    $env:CARGO_TARGET_DIR = (Get-WorkspaceInfo $studio).target_directory
    Push-Location -LiteralPath components
    try {
        rune pins check
        $info = Get-WorkspaceInfo $PWD
        $showcase = $info.packages | Where-Object name -eq 'rune-showcase'
        $runner = @($showcase.dependencies | Where-Object name -eq 'rune')
        if ($runner.features -cnotcontains 'tooling' -or
            @($runner | Where-Object source -NotLike "*$($pin.rev)*").Count) {
            throw 'Check Rune tooling and revision'
        }
        cargo fmt --all --check
        # Build in isolation so features enabled only by the showcase cannot hide missing dependencies.
        cargo check --locked -p rune-extras --lib
        cargo check --locked -p rune-grid --no-default-features --lib
        cargo clippy --locked --workspace --all-targets -- -D warnings
        cargo test --locked --workspace -- --nocapture
        if (!$NoRender) { cargo build --locked -p rune-showcase }
    } finally { Pop-Location }

    $report = [ordered]@{ rev = $pin.rev; scenes = @(); reuse = @(); rendered = !$NoRender }
    if (!$NoRender) {
        $byScene = @{}
        foreach ($name in $catalog.controls.Keys) {
            $byScene[$name] = $catalog.controls[$name]
            $byScene["$name-light"] = $catalog.controls[$name]
        }
        foreach ($name in $catalog.cases.Keys) { $byScene[$name] = $catalog.cases[$name] }
        $contract = @{ scenes = @($byScene.Keys); controls = @{theme='button';'open-keys'='button'}; byScene = $byScene }
        $exe = Join-Path $env:CARGO_TARGET_DIR "debug/rune-showcase$suffix"
        $report.scenes = @(Test-Scenes $exe $contract)
    }

    # Install just the consumer adapter in a pristine starter. No showcase sources.
    $scratch = [IO.Directory]::CreateDirectory("$root/build/reuse/$([guid]::NewGuid().ToString('N'))").FullName
    Push-Location -LiteralPath $scratch
    try {
        & $FactoryCli new print-desk
        $ui = Join-Path $scratch 'print-desk/crates/print-desk-studio'
        $manifest = Join-Path $ui 'Cargo.toml'
        $dependency = [IO.Path]::GetRelativePath($ui, "$root/components/rune-extras").Replace('\','/')
        $line = 'rune-extras = { path = "' + $dependency + '" }'
        $source = (Get-Content -LiteralPath $manifest -Raw).ReplaceLineEndings([Environment]::NewLine)
        $source = $source.Replace('[dev-dependencies]', "[dev-dependencies]" + [Environment]::NewLine + $line)
        $source += @'

[[example]]
name = "press"
test = true
'@
        Set-Content -LiteralPath $manifest -Value $source -Encoding utf8NoBOM
        Copy-Item -LiteralPath "$root/components/evaluation/press" -Destination "$ui/examples/press" -Recurse
        Set-Location -LiteralPath $ui
        rune pins check
        cargo fmt --all --check
        # Resolve the new local dependency once. All upstream packages are already cached.
        cargo check --offline --example press
        cargo clippy --locked --example press -- -D warnings
        cargo test --locked --example press
        $report.consumer = [IO.Path]::GetRelativePath($root, $ui)
        if (!$NoRender) {
            cargo build --locked --example press
            $exe = Join-Path $env:CARGO_TARGET_DIR "debug/examples/press$suffix"
            $checks = @{
                orders = @{orders='grid'}; filters = @{'apply-rules'='button'}
                ticket = @{'ticket-submit'='button'}; press = @{'press-submit'='button'}
                floor = @{floor='tree-grid'}; desk = @{'dock-maximize-Paper'='button'}
                stock = @{'stock-apply'='button'}; schedule = @{run='group'}
                steps = @{steps='group'}; commands = @{'actions-orders'='button'}
                board = @{'jobs-board'='group'; 'jobs-add'='button'}
                finishes = @{'finishes-picker'='scroll-view'; 'finishes-add'='button'}
                setup = @{'setup-wizard'='group'; 'setup-next'='button'}
                crew = @{'crew-transfer'='scroll-view'; 'crew-assign-all'='button'}
                night = @{orders='grid'}; empty = @{'orders-clear'='button'}; matched = @{orders='grid'}
            }
            $reuseScenes = $catalog.components | ForEach-Object {
                if ($_.ContainsKey('reuse')) { $_.reuse }
            }
            $contract = @{ scenes = @($reuseScenes) + @('night','empty','matched')
                controls = @{theme='button'}; byScene = $checks }
            $report.reuse = @(Test-Scenes $exe $contract)
        }
    } finally { Pop-Location }
    if ($NoRender) {
        $report | ConvertTo-Json -Depth 25 | Set-Content build/components-offline.json
    } else {
        $report | ConvertTo-Json -Depth 25 | Set-Content build/components.json
        python scripts/components-guide.py
        & "$repo/scripts/check-apps.ps1"
    }
    Write-Host "Rune Extras and Print Desk passed in $scratch"
} finally {
    $env:CARGO_TARGET_DIR = $originalTarget
    try { [Console]::OutputEncoding = $originalEncoding } catch { }
    Pop-Location
}
