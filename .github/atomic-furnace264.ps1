. "$PSScriptRoot/atomic-observed-mine264.ps1"
# Ordinary survival GUI test, imported by live.ps1 in its disposable profile.
function Test-NormalFurnace264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-thermal-v9.json'
    if (Test-Path -LiteralPath $backup) {throw 'Expected isolated ordinary furnace test profile'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'))) {
        $protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
    }
    $game=$null
    try {
        # Controlled legacy corridor used by the proven native slab/crafting tests,
        # with legal items a player could have collected beforehand. No pre-built furnace.
        $fixture='{"version":1,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":8,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":0},{"item":"atomic:wood","count":1,"wear":0},{"item":"atomic:planks","count":1,"wear":0},null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $before) {throw 'Old ordinary world mutated simply by opening'}
        $marker='Atomic survival inventory: Workbench'; $n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Normal-InventoryClick $w 41 216
        foreach ($y in @(42,68,94)) {
            foreach ($x in @(105,131,157)) {
                if ($x -eq 131 -and $y -eq 68) {continue}
                Normal-InventoryClick $w $x $y -Right
            }
        }
        $marker='Atomic survival craft: Furnace x1';$n=Get-MarkerCount $marker
        Normal-InventoryClick $w 222 67
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Normal-InventoryClick $w 157 216 # hotbar slot 4; 0..3 were fixture items
        Send-Key $w 69 0x12
        $crafted=Save-And-Read $w $save
        Assert-Count $crafted 'atomic:cobblestone' 0
        Assert-Count $crafted 'atomic:furnace' 1
        if ($crafted.version -ne 9 -or !(Test-Path $backup) -or (Get-FileHash $backup).Hash -ne $before) {
            throw 'Ordinary furnace inventory migration lost old bytes'
        }
        # The existing native test already uses the same held mining fixture, camera
        # and coordinates to clear its workbench then place on [0,0,2].
        Choose-Item $w $crafted 'atomic:wooden_pickaxe'
        Hold-ObservedMine264 $w 'atomic:crafting_table' '[0, 1, 3]' 1
        $state=Save-And-Read $w $save
        Assert-Count $state 'atomic:crafting_table' 1
        if (@($state.world.materials | Where-Object { $_ -and $_[1] -eq 'crafting_table' }).Count -ne 0 -or
            (Get-ItemStack $state 'atomic:wooden_pickaxe').wear -ne 0 -or
            (($state.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5') {throw 'Workbench did not break exactly once without harming the next ray block'}
        Choose-Item $w $state 'atomic:furnace'
        Slab-Click $w -Right
        $placed=Save-And-Read $w $save
        Assert-Count $placed 'atomic:furnace' 0
        if ($placed.thermal.Count -ne 1 -or ($placed.thermal[0][0] -join ',') -ne '0,1,2' -or
            @($placed.world.materials | Where-Object { $_ -and $_[1] -eq 'furnace' }).Count -ne 1) {
            throw 'Ordinary furnace did not legally place its actual companion'
        }
        $marker='Atomic normal furnace: opened';$n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        # Input and fuel are selected from actual inventory slots (not buttons).
        Normal-InventoryClick $w 128 216 # fixture slot 3: plank
        Normal-InventoryClick $w 105 93 -Right
        Normal-InventoryClick $w 105 93 # return plank from idle fuel slot
        Normal-InventoryClick $w 128 216
        Normal-InventoryClick $w 99 216 # fixture slot 2: log
        Normal-InventoryClick $w 215 67 # output must reject deposit
        Normal-InventoryClick $w 105 41
        Normal-InventoryClick $w 128 216
        Normal-InventoryClick $w 105 93 -Right
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-ordinary-furnace'}
        Send-Key $w 69 0x12 # close normal cursor transaction; F5 then persists it
        $burning=Save-And-Read $w $save
        $f=$burning.thermal[0][1]
        if ($f.version -ne '26.4' -or $f.station -ne 'furnace' -or $f.input.item -ne 'minecraft:oak_log' -or $f.input.count -ne 1 -or
            $f.output -or $f.fuel -or $f.cook -le 0 -or $f.cook -ge 200 -or $f.lit -le 0 -or $f.lit_total -ne 300) {
            throw ('Expected a burning, partial ordinary log smelt: '+($f|ConvertTo-Json -Compress))
        }
        Assert-Count $burning 'atomic:wood' 0
        Assert-Count $burning 'atomic:planks' 0
        $burningHash=(Get-FileHash $save).Hash
        $m='Atomic normal furnace: produced 1'
        Close-Game $w $game; $game=$null
        $produced=Get-MarkerCount $m
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $burningHash) {throw 'Ordinary reopen wrote save before input'}
        $n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Wait-UpdateLog "$root/start.log" $m ($produced+1)
        Normal-InventoryClick $w 215 67
        Normal-InventoryClick $w 157 216 # now-empty furnace hotbar slot
        Normal-InventoryClick $w 215 67 # a second extraction silently yields nothing
        Send-Key $w 69 0x12
        $done=Save-And-Read $w $save
        Assert-Count $done 'minecraft:charcoal' 1
        if ($done.thermal[0][1].output -or $done.thermal[0][1].used.Count -ne 0 -or
            [long]$done.experience_total -gt 1 -or (Get-FileHash $backup).Hash -ne $before) {
            throw 'Ordinary output extraction or XP duplicated / rollback changed'
        }
        $xp=[long]$done.experience_total
        Close-Game $w $game; $game=$null
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        $n=Get-MarkerCount $marker; Slab-Click $w -Right; Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Normal-InventoryClick $w 215 67 # output stays empty after second restart
        Send-Key $w 69 0x12
        $done=Save-And-Read $w $save
        Assert-Count $done 'minecraft:charcoal' 1
        if ($done.version -ne 9 -or $done.thermal[0][1].output -or [long]$done.experience_total -ne $xp -or (Get-FileHash $backup).Hash -ne $before) {throw 'Second reopen duplicated result / XP or changed backup'}
        Close-Game $w $game; $game=$null
        Write-Host 'Native 26.4 ordinary furnace: real 3x3 outer ring, held item placement, ordinary RMB inventory slot transfers, partial save and two Play restarts, exactly one charcoal and real XP accounting.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        if ($existed){[IO.File]::WriteAllBytes($save,$original)} elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "Normal furnace test touched unrelated file $p"}
        }
    }
}
