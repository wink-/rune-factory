. "$PSScriptRoot/layout.ps1"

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
        $temp = [IO.Path]::GetTempFileName()
        try {
            $null = Invoke-OfflineBinary $Exe @('--tree', $temp, '--scene', $scene)
            $tree = Get-Content -LiteralPath $temp -Raw | ConvertFrom-Json -AsHashtable -Depth 100
            $controls = Test-SceneLayout $tree $Contract $scene
        } finally { Remove-Item -LiteralPath $temp -Force }
        $png = Join-Path $output "$scene.png"
        $null = Invoke-OfflineBinary $Exe @('--snap', $png, '--scene', $scene)
        $bytes = [IO.File]::ReadAllBytes($png)
        if ($bytes.Length -lt 45 -or [Convert]::ToHexString($bytes,0,8) -ne '89504E470D0A1A0A' -or
            [Convert]::ToHexString($bytes,$bytes.Length-8,8) -ne '49454E44AE426082') {
            throw "$scene did not produce a complete PNG"
        }
        [ordered]@{ scene = $scene; viewport = $tree.viewport; controls = $controls; png = "$run/$scene.png"; sha256 = (Get-FileHash -LiteralPath $png).Hash }
    }
}
