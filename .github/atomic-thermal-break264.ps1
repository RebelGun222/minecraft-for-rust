. "$PSScriptRoot/atomic-observed-mine264.ps1"
# Native filled-station break smoke; dot-source from live.ps1 ONLY.
# Prepared v11 stock, not an ordinary starter grant or proof of acquiring it.
function Test-NormalThermalBreak264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    # Never overwrite a real player's profile, even if called outside the harness.
    if (!$integration -or $profileDir -ne 'AtomicIntegration26.4' -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($dir) -ne [IO.Path]::GetFullPath((Join-Path $root 'data/AtomicIntegration26.4/standalone/worlds')) -or
        $guardFiles.Count -lt 6) {throw 'Filled station smoke requires disposable integration profile and stable canaries'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $originalHash=if ($existed){(Get-FileHash -LiteralPath $save).Hash} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'),(Join-Path (Split-Path $dir) 'client-options.json')) + @($guardFiles.Keys) + @(Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.FullName -ne $save } | ForEach-Object {$_.FullName})) {
        $protected[$p]=if (Test-Path -LiteralPath $p) {(Get-FileHash -LiteralPath $p).Hash} else {$null}
    }
    foreach ($p in $guardFiles.Keys) {
        if ($protected[$p] -ne $guardFiles[$p]) {throw "Stable canary already changed: $p"}
    }
    $game=$null
    try {
        # Existing native corridor camera targets this station. There is NO
        # second block behind it: a long hold cannot accidentally dig that.
        # One diamond previously produced (exact 1 XP); incompatible raw
        # iron input prevents further cooking/fuel burn during variable CI
        # timings. Old XP=7 separately proves additive, once-only accounting.
        $fixture='{"version":11,"world":{"version":2,"blocks":[[0,0,3],[0,0,4],[0,0,5],[0,1,2]],"materials":[[[0,1,2],"blast_furnace"]]},"slots":[{"item":"atomic:stone_pickaxe","count":1,"wear":5},null,null,null,null,null,null,null,null],"drops":[],"thermal":[[[0,1,2],{"version":"26.4","station":"blast_furnace","input":{"item":"minecraft:raw_iron","count":2,"wear":0},"fuel":{"item":"minecraft:coal","count":3,"wear":0},"output":{"item":"minecraft:diamond","count":1,"wear":0},"lit":0,"lit_total":800,"speed":2,"cook":0,"cook_total":100,"used":[{"recipe":"minecraft:diamond_from_blasting_diamond_ore","count":1}]}]],"experience_total":7}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash -LiteralPath $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening prepared v11 changed its bytes'}
        $marker='Atomic normal station: BlastFurnace opened'; $n=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-filled-station-before-break'}
        Send-Key $w 69 0x12
        $filled=Save-And-Read $w $save
        $f=$filled.thermal[0][1]
        if ($filled.version -ne 11 -or $filled.thermal.Count -ne 1 -or
            ($filled.thermal[0][0] -join ',') -ne '0,1,2' -or $f.station -ne 'blast_furnace' -or
            $f.input.item -ne 'minecraft:raw_iron' -or $f.input.count -ne 2 -or
            $f.fuel.item -ne 'minecraft:coal' -or $f.fuel.count -ne 3 -or
            $f.output.item -ne 'minecraft:diamond' -or $f.output.count -ne 1 -or
            $f.used.Count -ne 1 -or $f.used[0].recipe -ne 'minecraft:diamond_from_blasting_diamond_ore' -or
            $f.used[0].count -ne 1 -or [long]$filled.experience_total -ne 7 -or
            (Get-ItemStack $filled 'atomic:stone_pickaxe').wear -ne 5) {throw 'Physical filled station did not open with exact prepared contents'}
        foreach ($id in @('minecraft:blast_furnace','atomic:raw_iron','atomic:coal','minecraft:diamond')) {Assert-Count $filled $id 0}
        Choose-Item $w $filled 'atomic:stone_pickaxe'
        $componentReceipt='Atomic loot264 component program: minecraft:blast_furnace state=state-independent sha256=982c34c1126a240bea490d08c3e5f7bf4e7dd72b1c1cfda8ea473d375a443b06 custom_name=known-absent drop=minecraft:blast_furnace count=1'
        $checkProgram=$env:ATOMIC_VERIFY_LOOT264 -eq '1'
        if ($checkProgram) {$previousReceipts=Get-MarkerCount $componentReceipt}
        Hold-ObservedMine264 $w 'atomic:blast_furnace' '[0, 1, 2]' 7
        if ($checkProgram) {
            Wait-UpdateLog "$root/start.log" $componentReceipt ($previousReceipts+1)
            if ((Get-MarkerCount $componentReceipt) -ne ($previousReceipts+1)) {throw 'Expected exactly one accepted component-table break for the filled blast furnace'}
        }
        function Assert-FilledBreakResult264($doc) {
            if ($doc.version -ne 11 -or $doc.thermal.Count -ne 0 -or $doc.furnaces.Count -ne 0 -or
                $doc.drops.Count -ne 0 -or [long]$doc.experience_total -ne 8 -or
                @($doc.world.materials | Where-Object { $_ -and $_[1] -eq 'blast_furnace' }).Count -ne 0 -or
                (($doc.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,3;0,0,4;0,0,5' -or
                (Get-ItemStack $doc 'atomic:stone_pickaxe').wear -ne 6) {throw 'Filled break: wrong station/companion, pickup, XP, wear or collateral geometry'}
            Assert-Count $doc 'atomic:stone_pickaxe' 1
            Assert-Count $doc 'minecraft:blast_furnace' 1
            Assert-Count $doc 'atomic:raw_iron' 2
            Assert-Count $doc 'atomic:coal' 3
            Assert-Count $doc 'minecraft:diamond' 1
            $total=($doc.slots | Where-Object {$_} | Measure-Object -Property count -Sum).Sum
            if ($total -ne 8 -or @($doc.storage | Where-Object {$_}).Count -ne 0) {throw 'Unexpected item or storage spill after break'}
        }
        $done=Save-And-Read $w $save
        Assert-FilledBreakResult264 $done
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-filled-station-after-break'}
        for ($i=0;$i -lt 2;$i++) {
            $digest=(Get-FileHash -LiteralPath $save).Hash
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Reenter changed completed station save before input'}
            # Repeat the very same hold on the now-empty ray: cannot receive
            # another station/slot/XP/wear or rescue a ghost companion.
            Hold-Mine $w 1600
            $done=Save-And-Read $w $save
            Assert-FilledBreakResult264 $done
            if ($checkProgram -and (Get-MarkerCount $componentReceipt) -ne ($previousReceipts+1)) {throw 'An empty ray must not evaluate another component table after reopen'}
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Repeated F5 changed completed station bytes'}
        }
        Close-Game $w $game; $game=$null
        Write-Host 'Native 26.4 filled blast furnace: Play/ordinary, reopened physical station, one compatible pick break, exact seven picked-up items and one wear, one additional XP, no companion/drops, two reopens with byte-identical F5 and empty-ray holds.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $game.WaitForExit(8000) | Out-Null}
        if ($existed){[IO.File]::WriteAllBytes($save,$original)} elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path -LiteralPath $p) {(Get-FileHash -LiteralPath $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "Filled station smoke touched unrelated file $p"}
        }
        foreach ($file in @(Get-ChildItem -LiteralPath $dir -File)) {
            if ($file.FullName -ne $save -and !$protected.ContainsKey($file.FullName)) {throw "Unexpected file in test world directory: $($file.Name)"}
        }
        if ($existed -and (Get-FileHash -LiteralPath $save).Hash -ne $originalHash) {throw 'Original ordinary file was not restored'}
        if (!$existed -and (Test-Path -LiteralPath $save)) {throw 'Temporary ordinary file was not removed'}
    }
}
