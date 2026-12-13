# Check declared, visible accessibility nodes only. Scrolled children can be offscreen.
function Find-AccessibleControl($Node, [string]$Key) {
    if ($Node['key'] -ceq $Key) { $Node }
    foreach ($child in $Node['children']) { Find-AccessibleControl $child $Key }
}

function Test-Geometry($Values, [int]$Size, [string]$Context) {
    if ($Values -isnot [array] -or $Values.Count -ne $Size) { throw "$Context requires $Size coordinates" }
    foreach ($v in $Values) {
        if ($v -isnot [ValueType] -or $v -is [bool] -or -not [double]::IsFinite($v)) {
            throw "$Context has a non-numeric or infinite coordinate"
        }
    }
    if ($Values[-1] -le 0 -or $Values[-2] -le 0) { throw "$Context has no visible area [$Values]" }
}

function Test-SceneLayout($Tree, $Contract, [string]$Scene) {
    if (-not $Tree['accessibility'] -or -not $Tree['elements']) { throw "$Scene has an empty tree" }
    $vp = $Tree['viewport']
    Test-Geometry $vp 2 "$Scene viewport"
    if ($Tree['warnings']) { throw "$Scene Rune warning — $($Tree['warnings'] | ConvertTo-Json -Compress -Depth 5)" }
    $expected = [Collections.Hashtable]::new([StringComparer]::Ordinal)
    foreach ($group in $Contract['controls'], $Contract['byScene']?[$Scene]) {
        if ($null -ne $group) { foreach ($key in $group.Keys) { $expected[$key] = $group[$key] } }
    }
    $required = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($key in $expected.Keys) { $null = $required.Add($key) }
    foreach ($pair in $Contract['separate']) {
        if ($pair -isnot [array] -or $pair.Count -ne 2) { throw "$Scene requires two keys per separation rule" }
        foreach ($key in $pair) { $null = $required.Add($key) }
    }
    $seen = [Collections.Specialized.OrderedDictionary]::new([StringComparer]::Ordinal)
    foreach ($key in ($required | Sort-Object -CaseSensitive)) {
        $context = "$Scene > $key"
        $nodes = @(Find-AccessibleControl $Tree.accessibility $key)
        if ($nodes.Count -ne 1) { throw "$context expected one visible accessibility key, found $($nodes.Count). Give the control a stable unique key." }
        $node = $nodes[0]
        $role = $node['role']
        if ($expected.ContainsKey($key)) {
            if ($role -cne $expected[$key]) { throw "$context expected role $($expected[$key]), got '$role'" }
            if ([string]::IsNullOrWhiteSpace($node['name'])) { throw "$context $role needs an accessible name. Set a label." }
            $actions = switch -CaseSensitive ($role) {
                { $_ -cin 'button','switch','radio-button','check-box','combo-box' } { 'click'; 'focus' }
                'text-input' { 'focus'; 'set-value' }
                'grid' { 'focus' }
            }
            foreach ($action in $actions) {
                if ($node['actions'] -cnotcontains $action) { throw "$context $role lacks '$action'. Check focus, disabled state and handlers." }
            }
            if ($role -ceq 'switch') {
                $checked = @($node['states'] | Where-Object { $_ -cin 'checked', 'unchecked' })
                if ($checked.Count -ne 1) { throw "$context switch needs one checked or unchecked state" }
            }
        }
        $b = $node['bounds']
        Test-Geometry $b 4 $context
        if ($b[0] -lt -0.5 -or $b[1] -lt -0.5 -or
            $b[0]+$b[2] -gt $vp[0]+0.5 -or $b[1]+$b[3] -gt $vp[1]+0.5) {
            throw "$context bounds [$b] outside viewport [$vp]. Check padding, shrinking and scroll constraints."
        }
        $seen[$key] = [ordered]@{ role = $role; name = $node['name']; bounds = $b; actions = $node['actions']
            states = @($node['states'] | Where-Object { $_ -is [string] }) }
    }
    foreach ($pair in $Contract['separate']) {
        $a = $seen[$pair[0]].bounds
        $b = $seen[$pair[1]].bounds
        $w = [Math]::Min([double]($a[0]+$a[2]),[double]($b[0]+$b[2])) - [Math]::Max([double]$a[0],[double]$b[0])
        $h = [Math]::Min([double]($a[1]+$a[3]),[double]($b[1]+$b[3])) - [Math]::Max([double]$a[1],[double]$b[1])
        if ($w -gt 0.5 -and $h -gt 0.5) { throw "$Scene > $pair overlap by $w x $h points. Check gap, minimum sizes and wrapping." }
    }
    return $seen
}
