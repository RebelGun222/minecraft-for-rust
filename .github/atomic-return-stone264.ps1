. "$PSScriptRoot/atomic-observed-mine264.ps1"
# Native gameplay witness for ordinary smelted stone. Not a fresh-world UI run:
# only the headless controller replay obtains the original ores, logs and furnace.
function Test-NormalReturnStone264($Launcher) {
    Assert-LootProgramFixtureProfile264
    $dir=Split-Path $world -Parent;$save=Join-Path $dir 'survival.json';$lock=[IO.Path]::ChangeExtension($save,'.lock')
    $before=Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)
    $was=Test-Path -LiteralPath $save -PathType Leaf;$hadLock=Test-Path -LiteralPath $lock
    if ($was) {$orig=[IO.File]::ReadAllBytes($save);$stamp=[IO.File]::GetLastWriteTimeUtc($save)}
    $game=$null
    try {
        # Zero stone in the inventory, one genuine empty furnace and single input/fuel.
        $fixture=Get-Content -LiteralPath "$PSScriptRoot/fixtures/return-stone264.json" -Raw
        [IO.File]::WriteAllText($save,$fixture)
        $seed=(Get-FileHash -LiteralPath $save).Hash;$game=Start-Client $Launcher;$w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $seed) {throw 'Native stone fixture changed on open'}
        $marker='Atomic normal furnace: opened';$n=Get-MarkerCount $marker
        Slab-Click $w -Right;Wait-UpdateLog "$root/start.log" $marker ($n+1)
        $produce='Atomic normal furnace: produced 1';$p=Get-MarkerCount $produce
        Normal-InventoryClick $w 70 216;Normal-InventoryClick $w 105 41
        Normal-InventoryClick $w 99 216;Normal-InventoryClick $w 105 93
        Wait-UpdateLog "$root/start.log" $produce ($p+1)
        Normal-InventoryClick $w 215 67;Normal-InventoryClick $w 70 216;Send-Key $w 69 0x12
        $smelt=Save-And-Read $w $save;Assert-Count $smelt 'minecraft:stone' 1;Assert-Count $smelt 'atomic:cobblestone' 0
        Assert-Count $smelt 'atomic:planks' 0
        $f=$smelt.thermal[0][1]
        if ($smelt.version -ne 10 -or $f.input -or $f.fuel -or $f.output -or $f.used.Count -ne 0) {throw 'Stone was not exclusively obtained from the real furnace result'}
        Choose-Item $w $smelt 'atomic:stone_pickaxe'
        Hold-ObservedMine264 $w 'atomic:furnace' '[0, 1, 2]' 1
        $recovered=Save-And-Read $w $save;Assert-Count $recovered 'atomic:furnace' 1
        if ($recovered.thermal.Count -or (Get-ItemStack $recovered 'atomic:stone_pickaxe').wear -ne 6) {throw 'Furnace removal broke a neighbor or retained a companion'}
        Choose-Item $w $recovered 'minecraft:stone'
        Slab-Click $w -Right
        $placed=Save-And-Read $w $save;Assert-Count $placed 'minecraft:stone' 0
        if ($placed.version -ne 10 -or $placed.world.version -ne 2 -or $placed.world.shared_cubes.Count -or
            $placed.world.materials.Count -ne 1 -or ($placed.world.materials[0][0] -join ',') -ne '0,1,2' -or
            $placed.world.materials[0][1] -cne 'stone') {throw 'Smelted item did not place the genuine existing Material::Stone'}
        $placedHash=(Get-FileHash -LiteralPath $save).Hash
        Close-Game $w $game;$game=Start-Client $Launcher;$w=$game.MainWindowHandle;Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $placedHash) {throw 'Old v10 placed stone changed on reopen'}
        Choose-Item $w $placed 'atomic:stone_pickaxe'
        $receipt='Atomic loot264 program: minecraft:stone state=1 sha256=5debe1f9b49a5f95946cbbe21ac23200990ab68d7da010cbcf1d316cab8946f5 drop=minecraft:cobblestone count=1'
        $nr=Get-MarkerCount $receipt
        Hold-ObservedMine264 $w 'atomic:stone' '[0, 1, 2]' 1
        if ((Get-MarkerCount $receipt) -ne ($nr+1)) {throw 'Smelted stone did not run exactly one original loot-table transaction'}
        function Assert-ReturnStone264($d) {
            if ($d.version -ne 10 -or $d.thermal.Count -or $d.drops.Count -or $d.world.materials.Count -or
                (($d.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -cne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5' -or
                (Get-ItemStack $d 'atomic:stone_pickaxe').wear -ne 7 -or
                ($d.slots | Where-Object {$_} | Measure-Object -Property count -Sum).Sum -ne 3) {throw 'Stone cycle lost inventory or changed adjacent geometry/format/wear'}
            Assert-Count $d 'atomic:furnace' 1;Assert-Count $d 'atomic:cobblestone' 1;Assert-Count $d 'minecraft:stone' 0
        }
        $done=Save-And-Read $w $save;Assert-ReturnStone264 $done
        $last=(Get-FileHash -LiteralPath $save).Hash
        for($i=0;$i -lt 2;$i++){
            Close-Game $w $game;$game=Start-Client $Launcher;$w=$game.MainWindowHandle;Select-World $w 2
            Assert-ReturnStone264 (Save-And-Read $w $save)
            if ((Get-FileHash -LiteralPath $save).Hash -ne $last) {throw 'Repeated reopen changed v10 stone cycle'}
        }
        Close-Game $w $game;$game=$null
        Write-Host 'Native 26.4 recoverable smelted stone: real furnace input/fuel, one real output, place as legacy stone, break with exact table receipt, one cobblestone pickup, two subsequent reopens; prepared initial tools only, no game asset or save migration.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue;$null=$game.WaitForExit(8000)}
        if ($was){[IO.File]::WriteAllBytes($save,$orig);[IO.File]::SetLastWriteTimeUtc($save,$stamp)} elseif (Test-Path -LiteralPath $save){Remove-Item -LiteralPath $save}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)){Remove-Item -LiteralPath $lock}
        if ((Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)) -cne $before) {throw 'Native stone fixture failed complete profile/canary restoration'}
    }
}
