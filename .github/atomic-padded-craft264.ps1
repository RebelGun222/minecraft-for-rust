# Dot-source from live.ps1 inside the disposable native test profile only.
# Prepared stock -> actual ordinary workbench GUI (not fresh resource acquisition).
function Test-NormalPaddedCraft264($Launcher) {
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:ATOMIC_PREVIEW_TEST -ne '1' -or
        !([IO.Path]::GetFullPath($root).StartsWith([IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)) -or
        [IO.Path]::GetFullPath($world) -ne [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/worlds/default.json')) -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data'))) {
        throw 'Shifted shaped-recipe test requires the UUID-scoped synthetic live.ps1 Preview profile'
    }
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $oldStamp=if ($existed){[IO.File]::GetLastWriteTimeUtc($save)} else {$null}
    $protected=@{}
    if ($guardFiles.Count -lt 6) {throw 'Expected stable and Java-file canaries in the disposable profile'}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'))+@($guardFiles.Keys)) {
        $protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
    }
    $game=$null
    try {
        # Same default-camera corridor/workbench as proven Test-NormalFurnace264.
        $fixture='{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"minecraft:amethyst_shard","count":2,"wear":0},{"item":"minecraft:copper_ingot","count":4,"wear":0},null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $before) {throw 'Opening padded-craft fixture changed bytes'}
        $marker='Atomic survival inventory: Workbench'; $n=Get-MarkerCount $marker
        Slab-Click $w -Right; Wait-UpdateLog "$root/start.log" $marker ($n+1)
        $craft='Atomic survival craft: spyglass x1';$initial=Get-MarkerCount $craft
        # Place one ingredient only, click invalid result, then complete shifted pattern.
        Normal-InventoryClick $w 41 216
        Normal-InventoryClick $w 105 42 -Right
        Normal-InventoryClick $w 41 216
        Normal-InventoryClick $w 222 67
        if ((Get-MarkerCount $craft) -ne $initial) {throw 'Incomplete padded recipe produced output'}
        Normal-InventoryClick $w 70 216
        Normal-InventoryClick $w 105 68 -Right
        # Wrong lower position: column must be contiguous, not just same item multiset.
        Normal-InventoryClick $w 131 94 -Right
        Normal-InventoryClick $w 70 216
        Normal-InventoryClick $w 222 67
        if ((Get-MarkerCount $craft) -ne $initial) {throw 'Wrong padded recipe produced output'}
        Normal-InventoryClick $w 131 94
        Normal-InventoryClick $w 105 94
        Normal-InventoryClick $w 222 67
        Wait-UpdateLog "$root/start.log" $craft ($initial+1)
        Normal-InventoryClick $w 99 216
        # Successful left-shifted result; next identical stack in center column.
        Normal-InventoryClick $w 41 216
        Normal-InventoryClick $w 131 42
        Normal-InventoryClick $w 70 216
        Normal-InventoryClick $w 131 68 -Right
        Normal-InventoryClick $w 131 94
        Normal-InventoryClick $w 222 67
        Wait-UpdateLog "$root/start.log" $craft ($initial+2)
        Normal-InventoryClick $w 128 216
        Normal-InventoryClick $w 222 67 # empty output must not duplicate
        Send-Key $w 69 0x12
        $result=Save-And-Read $w $save
        Assert-Count $result 'minecraft:amethyst_shard' 0
        Assert-Count $result 'minecraft:copper_ingot' 0
        Assert-Count $result 'minecraft:spyglass' 2
        if (@($result.storage | Where-Object { $_ -and $_.item -in @('minecraft:spyglass','minecraft:amethyst_shard','minecraft:copper_ingot') }).Count -ne 0) {throw 'Unexpected recipe items returned to bag'}
        if ($result.version -ne 10) {throw 'Padded recipe unexpectedly migrated unchanged v10 format'}
        $saved=(Get-FileHash $save).Hash
        Close-Game $w $game; $game=$null
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle; Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $saved) {throw 'Reopen changed padded-craft save bytes before input'}
        $result=Save-And-Read $w $save
        Assert-Count $result 'minecraft:spyglass' 2
        Assert-Count $result 'minecraft:amethyst_shard' 0
        Assert-Count $result 'minecraft:copper_ingot' 0
        if (@($result.storage | Where-Object { $_ -and $_.item -in @('minecraft:spyglass','minecraft:amethyst_shard','minecraft:copper_ingot') }).Count -ne 0) {throw 'Reopened duplicate or residual recipe items in bag'}
        Close-Game $w $game; $game=$null
        foreach ($p in $protected.Keys) {
            $actual=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($actual -ne $protected[$p]) {throw 'Other profile file changed during padded-craft test'}
        }
        Write-Host 'Native 26.4 padded spyglass: invalid layout refused, shifted/center output x2, no duplicate, v10 persisted and reopened.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force}
        if ($existed){[IO.File]::WriteAllBytes($save,$original);[IO.File]::SetLastWriteTimeUtc($save,$oldStamp)} elseif (Test-Path -LiteralPath $save){Remove-Item -LiteralPath $save}
    }
}
