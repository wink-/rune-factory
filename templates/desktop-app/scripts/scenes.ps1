. "$PSScriptRoot/layout.ps1"

# How many offscreen runs to keep in flight. Four by default so the machine stays responsive.
function Get-SceneJobs {
    if ($env:RF_SCENE_JOBS) {
        $jobs = 0
        if (-not [int]::TryParse($env:RF_SCENE_JOBS, [ref]$jobs)) {
            throw 'RF_SCENE_JOBS must be a whole number (1 or more)'
        }
        return $jobs
    }
    return [int][Math]::Max(1, [Math]::Min(4, [Math]::Floor([Environment]::ProcessorCount / 2)))
}

# Each scene is captured by one run of the executable. A run is deterministic and writes the tree
# and the PNG of the same frame, so the runs are independent processes that can overlap.
# Returns each run's temporary tree file and PNG path, in scene order.
function Invoke-SceneRuns([string]$Exe, [string]$Directory, [string[]]$Scenes) {
    $limit = Get-SceneJobs
    if ($limit -lt 1) { throw "RF_SCENE_JOBS must be 1 or more" }
    $created = [Collections.Generic.List[string]]::new()
    $results = [Collections.Generic.List[object]]::new()
    try {
        for ($start = 0; $start -lt $Scenes.Count; $start += $limit) {
            $batch = [Collections.Generic.List[object]]::new()
            try {
                foreach ($scene in $Scenes[$start..([Math]::Min($start + $limit, $Scenes.Count) - 1)]) {
                    $temp = [IO.Path]::GetTempFileName()
                    $created.Add($temp)
                    $info = [Diagnostics.ProcessStartInfo]::new($Exe)
                    $info.UseShellExecute = $false
                    $info.CreateNoWindow = $true
                    $info.RedirectStandardOutput = $true
                    $info.RedirectStandardError = $true
                    foreach ($argument in @('--snap', (Join-Path $Directory "$scene.png"), '--tree', $temp, '--scene', $scene)) {
                        $info.ArgumentList.Add($argument)
                    }
                    $process = [Diagnostics.Process]::Start($info)
                    $batch.Add([pscustomobject]@{
                        Scene = $scene; Temp = $temp; Png = Join-Path $Directory "$scene.png"; Process = $process
                        # Drain both pipes while the run is alive, or a full pipe would stall it.
                        Out = $process.StandardOutput.ReadToEndAsync()
                        Err = $process.StandardError.ReadToEndAsync()
                    })
                }
                # One budget for the whole batch, as each run had when it started on its own.
                $deadline = [DateTime]::UtcNow.AddSeconds(60)
                foreach ($item in $batch) {
                    $remaining = [int][Math]::Max(0, ($deadline - [DateTime]::UtcNow).TotalMilliseconds)
                    if (-not $item.Process.WaitForExit($remaining)) {
                        throw "$Exe --snap $($item.Png) --scene $($item.Scene) timed out"
                    }
                    if ($item.Process.ExitCode -ne 0) {
                        throw "$Exe --snap $($item.Png) --tree $($item.Temp) --scene $($item.Scene) exited $($item.Process.ExitCode) $($item.Err.Result)"
                    }
                }
            } finally {
                foreach ($item in $batch) {
                    if (-not $item.Process.HasExited) {
                        try { $item.Process.Kill($true) } catch { }
                    }
                    $item.Process.Dispose()
                }
            }
            foreach ($item in $batch) {
                $null = $results.Add([pscustomobject]@{
                    Scene = $item.Scene; Temp = $item.Temp; Png = $item.Png
                })
            }
        }
        return $results.ToArray()
    } catch {
        foreach ($path in $created) {
            Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        }
        throw
    }
}

function Test-Scenes([string]$Exe, $Contract = $config, [string]$Only = '') {
    $names = @((Invoke-OfflineBinary $Exe @('--list-scenes')) -split '\r?\n')
    if ($Contract.scenes.Count -eq 0 -or (Compare-Object $Contract.scenes $names -CaseSensitive) -or
        @($names | Sort-Object -Unique).Count -ne $names.Count) {
        throw "Scene contract mismatch. Expected $($Contract.scenes), received $names"
    }
    if ($Contract['byScene']) {
        foreach ($sceneKey in $Contract.byScene.Keys) {
            if ($names -cnotcontains $sceneKey) { throw "Unknown byScene key $sceneKey" }
        }
    }
    if ($Only) {
        if ($names -cnotcontains $Only) { throw "Unknown scene $Only. Choose from $names" }
        $names = @($Only)
    }
    $run = "build/runs/$([guid]::NewGuid().ToString('N'))"
    $output = [IO.Directory]::CreateDirectory((Join-Path $root $run)).FullName
    Write-Host "Snapshots in $output"
    foreach ($scene in $names) {
        if ($scene -cnotmatch '^[a-z][a-z0-9-]*$') { throw "Invalid scene name $scene" }
    }
    $items = @()
    try {
        $items = @(Invoke-SceneRuns $Exe $output $names)
        foreach ($item in $items) {
            $scene = $item.Scene
            try {
                $tree = Get-Content -LiteralPath $item.Temp -Raw | ConvertFrom-Json -AsHashtable -Depth 100
                $controls = Test-SceneLayout $tree $Contract $scene
            } finally { Remove-Item -LiteralPath $item.Temp -Force -ErrorAction SilentlyContinue }
            $bytes = [IO.File]::ReadAllBytes($item.Png)
            if ($bytes.Length -lt 45 -or [Convert]::ToHexString($bytes,0,8) -ne '89504E470D0A1A0A' -or
                [Convert]::ToHexString($bytes,$bytes.Length-8,8) -ne '49454E44AE426082') {
                throw "$scene did not produce a complete PNG"
            }
            [ordered]@{ scene = $scene; viewport = $tree.viewport; controls = $controls; png = "$run/$scene.png"; sha256 = (Get-FileHash -LiteralPath $item.Png).Hash }
        }
    } finally {
        foreach ($item in $items) {
            Remove-Item -LiteralPath $item.Temp -Force -ErrorAction SilentlyContinue
        }
    }
}
