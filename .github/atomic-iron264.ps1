. "$PSScriptRoot/atomic-observed-mine264.ps1"
# Native ordinary v10 progression, imported by live.ps1 in a disposable profile.
function Test-NormalIron264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'))) {
        $protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
    }
    $game=$null
    try {
        # Genuine ordinary v10 ore blocks; no raw iron/ingot/pick granted.
        # The headless exact same fixture verifies each real ray and placement.
        $fixture='{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2],[0,1,3]],"materials":[[[0,0,1],"stone"],[[0,0,2],"iron_ore"],[[0,1,2],"iron_ore"],[[0,1,3],"iron_ore"]]},"slots":[{"item":"atomic:stone_pickaxe","count":1,"wear":0},{"item":"atomic:furnace","count":1,"wear":0},{"item":"atomic:crafting_table","count":1,"wear":0},{"item":"atomic:planks","count":2,"wear":0},{"item":"atomic:stick","count":2,"wear":0},null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $before) {throw 'v10 opening changed bytes'}
        $initial=Get-Content -Raw $save | ConvertFrom-Json
        Choose-Item $w $initial 'atomic:stone_pickaxe'
        $oreReceipt='Atomic loot264 program: minecraft:iron_ore state=134 sha256=5454d5a53f6ec0c1e21328454028c3ad55c5296008b1135f3e9054997c6c933c drop=minecraft:raw_iron count=1'
        if ($env:ATOMIC_VERIFY_LOOT264 -eq '1') {$priorOreReceipts=Get-MarkerCount $oreReceipt}
        for($i=1;$i -le 3;$i++) {
            Hold-Mine $w 1450
            Start-Sleep -Milliseconds 750
            $s=Save-And-Read $w $save
            Assert-Count $s 'atomic:raw_iron' $i
            if ($env:ATOMIC_VERIFY_LOOT264 -eq '1') {
                Wait-UpdateLog "$root/start.log" $oreReceipt ($priorOreReceipts+$i)
                if ((Get-MarkerCount $oreReceipt) -ne ($priorOreReceipts+$i)) {throw 'Expected exactly one accepted ordinary ore table result per actual break'}
            }
            if ((Get-ItemStack $s 'atomic:stone_pickaxe').wear -ne $i -or
                @($s.world.materials | Where-Object { $_ -and $_[1] -eq 'iron_ore' }).Count -ne (3-$i)) {
                throw "Ordinary iron ore $i was not harvested with exactly one pick use"
            }
        }
        Choose-Item $w $s 'atomic:furnace'
        Slab-Click $w -Right
        $placed=Save-And-Read $w $save
        Assert-Count $placed 'atomic:furnace' 0
        if ($placed.thermal.Count -ne 1 -or ($placed.thermal[0][0] -join ',') -ne '0,0,2') {throw 'Placed furnace ray did not hit intended hole'}
        $marker='Atomic normal furnace: opened';$n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        # Raw iron pickup goes to hotbar slot 5 (0..4 in fixture already occupied).
        Normal-InventoryClick $w 186 216
        Normal-InventoryClick $w 105 41
        Normal-InventoryClick $w 128 216
        Normal-InventoryClick $w 105 93
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-iron-smelting'}
        Send-Key $w 69 0x12
        $burning=Save-And-Read $w $save
        $f=$burning.thermal[0][1]
        if ($f.input.item -ne 'minecraft:raw_iron' -or $f.input.count -ne 3 -or $f.fuel.item -ne 'minecraft:oak_planks' -or
            $f.fuel.count -ne 1 -or $f.cook -le 0 -or $f.cook -ge 200 -or $f.lit -le 0) {throw 'Iron furnace did not consume actual input and one fuel'}
        Assert-Count $burning 'atomic:raw_iron' 0
        Assert-Count $burning 'atomic:planks' 0
        $digest=(Get-FileHash $save).Hash
        Close-Game $w $game; $game=$null
        $m='Atomic normal furnace: produced 1';$produced=Get-MarkerCount $m
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $save).Hash -ne $digest) {throw 'Iron smelting reopen changed bytes'}
        $n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        for ($i=1;$i -le 3;$i++){Wait-UpdateLog "$root/start.log" $m ($produced+$i)}
        Normal-InventoryClick $w 215 67
        Normal-InventoryClick $w 186 216
        Send-Key $w 69 0x12
        $s=Save-And-Read $w $save
        Assert-Count $s 'atomic:iron_ingot' 3
        if ($s.thermal[0][1].output -or $s.thermal[0][1].input -or $s.thermal[0][1].fuel -or [long]$s.experience_total -lt 2 -or [long]$s.experience_total -gt 3) {throw 'Iron furnace lost/duplicated output or XP'}
        # Reclaim the emptied furnace; its location provides the same known
        # placement ray for the workbench, avoiding synthetic camera input.
        Choose-Item $w $s 'atomic:stone_pickaxe'
        Hold-ObservedMine264 $w 'atomic:furnace' '[0, 0, 2]' 1
        $ray='Atomic GUI ordinary ray: atomic:stone target Some(([0, 0, 1], Some([0, 0, 2])))';$rayBefore=Get-MarkerCount $ray
        $s=Save-And-Read $w $save
        Wait-UpdateLog "$root/start.log" $ray ($rayBefore+1)
        Assert-Count $s 'atomic:furnace' 1
        Assert-Count $s 'atomic:cobblestone' 0
        if ($s.thermal.Count -ne 0 -or (Get-ItemStack $s 'atomic:stone_pickaxe').wear -ne 4 -or
            (($s.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,3;0,0,4;0,0,5' -or
            @($s.world.materials | Where-Object {$_ -and ($_[0] -join ',') -eq '0,0,1' -and $_[1] -eq 'stone'}).Count -ne 1) {
            throw 'Emptied furnace must break exactly once without spending its sole stone anchor'
        }
        Choose-Item $w $s 'atomic:crafting_table'
        Slab-Click $w -Right
        $s=Save-And-Read $w $save
        if (@($s.world.materials | Where-Object { $_ -and $_[1] -eq 'crafting_table' -and ($_[0] -join ',') -eq '0,0,2' }).Count -ne 1 -or
            (($s.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5') {throw 'Workbench placement failed at the intact known anchor'}
        $marker='Atomic survival inventory: Workbench'; $n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Normal-InventoryClick $w 186 216
        foreach ($x in @(105,131,157)){Normal-InventoryClick $w $x 42 -Right}
        Normal-InventoryClick $w 157 216 # fixture sticks slot 4
        Normal-InventoryClick $w 131 68 -Right
        Normal-InventoryClick $w 131 94 -Right
        $marker='Atomic survival craft: iron_pickaxe x1';$n=Get-MarkerCount $marker
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-iron-pick-recipe'}
        Normal-InventoryClick $w 222 67
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Normal-InventoryClick $w 186 216
        Send-Key $w 69 0x12
        $s=Save-And-Read $w $save
        Assert-Count $s 'atomic:iron_ingot' 0
        Assert-Count $s 'atomic:stick' 0
        Assert-Count $s 'minecraft:iron_pickaxe' 1
        if ((Get-ItemStack $s 'minecraft:iron_pickaxe').wear -ne 0) {throw 'Crafted pick did not start new'}
        Choose-Item $w $s 'minecraft:iron_pickaxe'
        # Wrong family on the workbench: it drops itself and spends one use
        # from the real iron pick, preserving the existing mining simulation.
        Hold-ObservedMine264 $w 'atomic:crafting_table' '[0, 0, 2]' 1
        $s=Save-And-Read $w $save
        Assert-Count $s 'atomic:crafting_table' 1
        Assert-Count $s 'atomic:cobblestone' 0
        if ((Get-ItemStack $s 'minecraft:iron_pickaxe').wear -ne 1 -or (Get-ItemStack $s 'atomic:stone_pickaxe').wear -ne 4 -or
            (($s.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,3;0,0,4;0,0,5') {throw 'Iron pick did not spend exactly one durability or damaged neighboring stone'}
        for ($i=0;$i -lt 2;$i++){
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            $s=Save-And-Read $w $save
            Assert-Count $s 'minecraft:iron_pickaxe' 1
            if ($s.version -ne 10 -or (Get-ItemStack $s 'minecraft:iron_pickaxe').wear -ne 1 -or [long]$s.experience_total -lt 2 -or [long]$s.experience_total -gt 3) {throw 'Iron pick wear or XP changed across restart'}
        }
        Close-Game $w $game; $game=$null
        Write-Host 'Native 26.4 ordinary iron: three actual ore breaks and pickup, real ordinary furnace and GUI ingredient/fuel slots, partial save and restart, 3 iron ingots, 3x3 iron pick recipe, one actual wear, two further restarts.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        if ($existed){[IO.File]::WriteAllBytes($save,$original)} elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "Normal iron test touched unrelated file $p"}
        }
    }
}
