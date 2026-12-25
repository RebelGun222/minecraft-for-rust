# Native opt-in v12 witness; dot-source from live.ps1 in disposable Windows CI only.
# Prepared stock represents the output independently witnessed by the fresh Rust replay.
function Test-NormalStoneBricks264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-shared-v12.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
    if (!$integration -or $profileDir -ne 'AtomicIntegration26.4' -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($dir) -ne [IO.Path]::GetFullPath((Join-Path $root 'data/AtomicIntegration26.4/standalone/worlds')) -or
        $guardFiles.Count -lt 6 -or $env:GITHUB_ACTIONS -ne 'true') {throw 'Stone bricks witness requires isolated integration CI'}
    if (@(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v12*.json').Count) {throw 'Unexpected previous v12 migration fixture'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $hadLock=Test-Path -LiteralPath $lock
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $originalHash=if ($existed){(Get-FileHash -LiteralPath $save).Hash} else {$null}
    $originalStamp=if ($existed){[IO.File]::GetLastWriteTimeUtc($save)} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'),(Join-Path (Split-Path $dir) 'client-options.json')) + @($guardFiles.Keys) + @(Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.FullName -ne $save } | ForEach-Object {$_.FullName})) {
        $protected[$p]=if (Test-Path -LiteralPath $p) {@{Hash=(Get-FileHash -LiteralPath $p).Hash;Stamp=[IO.File]::GetLastWriteTimeUtc($p)}} else {$null}
    }
    foreach ($p in $guardFiles.Keys) {if ($protected[$p].Hash -ne $guardFiles[$p]) {throw "Stable canary already changed: $p"}}
    $game=$null
    try {
        # Existing default camera, plain four-brick craft result, no preplaced
        # shared cube. This fixture is never the production starter template.
        $fixture='{"version":10,"world":{"version":1,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]},"slots":[{"item":"minecraft:stone_bricks","count":4,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash -LiteralPath $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening existing v10 changed bytes'}
        $prior=Save-And-Read $w $save
        Assert-Count $prior 'minecraft:stone_bricks' 4
        if ($prior.version -ne 10 -or $prior.world.shared_cubes.Count -ne 0 -or (Test-Path -LiteralPath $backup)) {throw 'v12 migrated before first physical place'}
        $priorHash=(Get-FileHash -LiteralPath $save).Hash
        Choose-Item $w $prior 'minecraft:stone_bricks'
        Slab-Click $w -Right
        $placed=Save-And-Read $w $save
        Assert-Count $placed 'minecraft:stone_bricks' 3
        if ($placed.version -ne 12 -or $placed.world.version -ne 9 -or
            $placed.world.survival_format -cne 'atomic-survival-shared-v12' -or
            $placed.world.shared_cubes.Count -ne 1 -or
            ($placed.world.shared_cubes[0][0] -join ',') -ne '0,1,2' -or
            $placed.world.shared_cubes[0][1] -cne 'atomic:stone_bricks' -or
            $placed.drops.Count -ne 0 -or (Get-ItemStack $placed 'atomic:wooden_pickaxe').wear -ne 5 -or
            !(Test-Path -LiteralPath $backup) -or (Get-FileHash -LiteralPath $backup).Hash -ne $priorHash -or
            @(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v12*.json').Count -ne 1) {throw 'Shared brick placement/sole exact v12 rollback failed'}
        $digest=(Get-FileHash -LiteralPath $save).Hash
        $backupStamp=[IO.File]::GetLastWriteTimeUtc($backup)
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-ordinary-stone-bricks'}
        # Export writer bytes (not hand-authored v12) for the actual #5 guard.
        $export=Join-Path $env:RUNNER_TEMP ('preview5-survival-guard-input-'+[guid]::NewGuid().ToString('N'))
        [IO.Directory]::CreateDirectory($export) | Out-Null
        Copy-Item -LiteralPath $save -Destination (Join-Path $export 'survival.json')
        Copy-Item -LiteralPath $backup -Destination (Join-Path $export 'survival.pre-v12.json')
        if ((Get-FileHash -LiteralPath (Join-Path $export 'survival.json')).Hash -ne $digest -or
            (Get-FileHash -LiteralPath (Join-Path $export 'survival.pre-v12.json')).Hash -ne $priorHash) {throw 'Historical v12 witness export changed bytes'}
        $env:ATOMIC_V12_GUARD_DIR=$export

        # Reopen with the physical brick still present, then mine by default
        # camera. Wood pick takes 23 nominal dry ticks; hold 1.45 seconds,
        # shorter than brick + subsequent 18-tick grass floor destruction.
        Close-Game $w $game; $game=$null
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'First v12 reopen changed bytes'}
        $placed=Save-And-Read $w $save
        if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Loaded physical v12 brick changed on F5'}
        Choose-Item $w $placed 'atomic:wooden_pickaxe'
        $lootReceipt='Atomic loot264 program: minecraft:stone_bricks state=9901 sha256=6f940fea9d4a8dccac20fb35dbca0e32e0ff293bc5447e0b2df11c54c3dc6e39 drop=minecraft:stone_bricks count=1'
        if ($env:ATOMIC_VERIFY_LOOT264 -eq '1') {$receiptsBefore=Get-MarkerCount $lootReceipt}
        Hold-Mine $w 1450
        if ($env:ATOMIC_VERIFY_LOOT264 -eq '1') {
            Wait-UpdateLog "$root/start.log" $lootReceipt ($receiptsBefore+1)
            if ((Get-MarkerCount $lootReceipt) -ne $receiptsBefore+1) {throw 'Expected exactly one accepted masonry loot table outcome'}
        }
        Start-Sleep -Milliseconds 750
        function Assert-StoneBricksRecovered264($doc) {
            if ($doc.version -ne 12 -or $doc.world.version -ne 9 -or
                $doc.world.survival_format -cne 'atomic-survival-shared-v12' -or
                $doc.world.shared_cubes.Count -ne 0 -or $doc.drops.Count -ne 0 -or
                (($doc.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5' -or
                (Get-ItemStack $doc 'atomic:wooden_pickaxe').wear -ne 6 -or
                (Get-FileHash -LiteralPath $backup).Hash -ne $priorHash -or
                [IO.File]::GetLastWriteTimeUtc($backup) -ne $backupStamp -or
                @(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v12*.json').Count -ne 1) {throw 'Reclaimed brick lost/duplicated; wrong wear, geometry or rollback'}
            Assert-Count $doc 'minecraft:stone_bricks' 4
            Assert-Count $doc 'atomic:wooden_pickaxe' 1
            if (($doc.slots | Where-Object {$_} | Measure-Object -Property count -Sum).Sum -ne 5 -or @($doc.storage | Where-Object {$_}).Count -ne 0) {throw 'Unexpected inventory after reclaim'}
        }
        $done=Save-And-Read $w $save
        Assert-StoneBricksRecovered264 $done
        $digest=(Get-FileHash -LiteralPath $save).Hash
        for ($i=0;$i -lt 2;$i++) {
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Completed v12 reopen changed bytes'}
            $done=Save-And-Read $w $save
            Assert-StoneBricksRecovered264 $done
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Completed v12 F5 changed bytes'}
        }
        Close-Game $w $game; $game=$null
        Write-Host 'Native 26.4 ordinary stone bricks: Prepared craft stock, Play/RMB physical placement, v12 exact single backup, persisted visible cube, real LMB pick break and pickup, exact four bricks and +1 wear, two further F5/reopens, authentic v12 writer export for historical guard.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $game.WaitForExit(8000) | Out-Null}
        if ($existed) {
            [IO.File]::WriteAllBytes($save,$original);[IO.File]::SetLastWriteTimeUtc($save,$originalStamp)
            if ((Get-FileHash -LiteralPath $save).Hash -ne $originalHash -or [IO.File]::GetLastWriteTimeUtc($save) -ne $originalStamp) {throw 'Original synthetic ordinary save not restored'}
        } elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)) {Remove-Item -LiteralPath $lock}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path -LiteralPath $p) {@{Hash=(Get-FileHash -LiteralPath $p).Hash;Stamp=[IO.File]::GetLastWriteTimeUtc($p)}} else {$null}
            if (($null -eq $new) -ne ($null -eq $protected[$p]) -or
                ($new -and ($new.Hash -ne $protected[$p].Hash -or $new.Stamp -ne $protected[$p].Stamp))) {throw "Stone bricks witness touched unrelated file $p"}
        }
        foreach ($file in @(Get-ChildItem -LiteralPath $dir -File)) {
            if ($file.FullName -ne $save -and !$protected.ContainsKey($file.FullName)) {throw "Unexpected file in test world directory: $($file.Name)"}
        }
    }
}
