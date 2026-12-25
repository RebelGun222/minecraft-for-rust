# Dot-source beside live.ps1 ONLY for the isolated Preview Windows runner.
# Existing normal GUI input helpers are used; no recipe callback, practice
# shortcut, ingredient injection at runtime, or probe-specific game code.
function New-Honey264Fixture([switch]$Full) {
    $stick=@{item='atomic:stick';count=64;wear=0}
    $honey=@{item='minecraft:honey_bottle';count=2;wear=0}
    # A full hotbar forces the one GLASS remainder into the first free bag
    # cell (bag0, from which the two honey bottles are lifted into one grid cell).
    $hot=@($stick)*9
    $bag=if ($Full) {@($stick)*27} else {@($null)*27}
    $bag[0]=$honey
    $doc=[ordered]@{
        version=8
        world=[ordered]@{version=1;blocks=@(@(0,0,3),@(0,0,4),@(0,0,5))}
        slots=$hot
        storage=$bag
        drops=@()
    }
    return ($doc|ConvertTo-Json -Compress -Depth 10)
}
function Assert-Honey264Stack($Actual,[string]$Item,[int]$Count) {
    if (!$Item) {
        if ($null -ne $Actual) {throw 'Expected empty inventory slot'}
    } elseif ($null -eq $Actual -or $Actual.item -cne $Item -or $Actual.count -ne $Count -or $Actual.wear -ne 0) {
        throw "Expected $Item x$Count wear 0, got $($Actual|ConvertTo-Json -Compress)"
    }
}
function Assert-Honey264State($Doc,[switch]$Full) {
    if ($Doc.version -ne 8 -or $Doc.world.version -ne 1 -or $Doc.slots.Count -ne 9 -or $Doc.storage.Count -ne 27 -or
        $Doc.drops.Count -or $Doc.furnaces.Count -or $Doc.thermal.Count -or $Doc.slabs.Count -or $Doc.experience_total -or
        $Doc.world.materials.Count -or $Doc.world.wood_axes.Count -or $Doc.world.gates.Count -or $Doc.world.shared_cubes.Count -or
        (@($Doc.world.blocks|ForEach-Object {$_ -join ','}|Sort-Object)-join ';') -ne '0,0,3;0,0,4;0,0,5') {
        throw 'Unexpected world/inventory header, geometry or unrelated state'
    }
    for ($i=0;$i -lt 9;$i++) {Assert-Honey264Stack $Doc.slots[$i] 'atomic:stick' 64}
    if ($Full) {
        Assert-Honey264Stack $Doc.storage[0] 'minecraft:honey_bottle' 2
        for ($i=1;$i -lt 27;$i++) {Assert-Honey264Stack $Doc.storage[$i] 'atomic:stick' 64}
    } else {
        # No manual movement of glass: it must have auto-fitted into the bag.
        Assert-Honey264Stack $Doc.storage[0] 'minecraft:glass_bottle' 1
        # The real held craft output and real remaining grid stack were
        # independently taken to these slots by mouse.
        Assert-Honey264Stack $Doc.storage[1] 'minecraft:sugar' 3
        Assert-Honey264Stack $Doc.storage[2] 'minecraft:honey_bottle' 1
        for ($i=3;$i -lt 27;$i++) {Assert-Honey264Stack $Doc.storage[$i] '' 0}
    }
}
function Test-NormalHoney264($Launcher,[switch]$WithFullRejection) {
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:ATOMIC_PREVIEW_TEST -ne '1' -or
        !([IO.Path]::GetFullPath($root).StartsWith([IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)) -or
        [IO.Path]::GetFullPath($world) -ne [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/worlds/default.json')) -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data'))) {
        throw 'Honey test requires the UUID-scoped synthetic live.ps1 Preview profile'
    }
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
    $hadLock=Test-Path -LiteralPath $lock
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)}else{$null}
    $originalStamp=if ($existed){[IO.File]::GetLastWriteTimeUtc($save)}else{$null}
    $originalHash=if ($existed){(Get-FileHash -LiteralPath $save).Hash}else{$null}
    $protected=@{}
    foreach ($p in @($profile)+@(Get-ChildItem -LiteralPath $dir -File -Filter '*.json' |
        Where-Object {$_.FullName -ne $save}|ForEach-Object {$_.FullName})) {
        $protected[$p]=(Get-FileHash -LiteralPath $p).Hash
    }
    $otherFilesBefore=@(Get-ChildItem -LiteralPath $dir -File -Filter '*.json'|
        Where-Object {$_.FullName -ne $save}|ForEach-Object {$_.Name}|Sort-Object)-join ';'
    $game=$null
    $marker='Atomic survival craft: sugar x3'
    $openMarker='Atomic survival inventory: Hands'
    $closeMarker='Atomic survival inventory: closed'
    try {
        # Each output button gets its own fresh ordinary v8 fixture.
        foreach ($right in @($false,$true)) {
            [IO.File]::WriteAllText($save,(New-Honey264Fixture))
            $before=(Get-FileHash -LiteralPath $save).Hash
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening ordinary v8 changed the source fixture'}
            $opened=Get-MarkerCount $openMarker
            Send-Key $w 69 0x12
            Wait-UpdateLog "$root/start.log" $openMarker ($opened+1)

            Normal-InventoryClick $w 41 130             # bag0: pick up honey_bottle x2
            Normal-InventoryClick $w 157 68             # one Hands grid cell (index 4)
            $craftBefore=Get-MarkerCount $marker
            Normal-InventoryClick $w 222 67 -Right:$right  # genuine output LMB, then RMB in separate run
            Wait-UpdateLog "$root/start.log" $marker ($craftBefore+1)
            Normal-InventoryClick $w 70 130             # cursor sugar x3 -> bag1
            Normal-InventoryClick $w 157 68             # take remaining honey from the SAME grid cell
            Normal-InventoryClick $w 99 130             # -> bag2, must be exactly honey x1
            $closed=Get-MarkerCount $closeMarker
            Send-Key $w 69 0x12
            Wait-UpdateLog "$root/start.log" $closeMarker ($closed+1)
            $s=Save-And-Read $w $save                    # proves F5 performed a fresh write
            Assert-Honey264State $s
            if ((Get-MarkerCount $marker) -ne $craftBefore+1) {throw 'Unexpected additional sugar crafts'}
            $savedHash=(Get-FileHash -LiteralPath $save).Hash
            $oldPid=$game.Id
            Close-Game $w $game; $game=$null
            if ($right) {
                # Reopen the last successful case in a distinct real game process.
                $game=Start-Client $Launcher; $w=$game.MainWindowHandle
                if ($game.Id -eq $oldPid) {throw 'Expected separate Survival reopen'}
                Select-World $w 2
                if ((Get-FileHash -LiteralPath $save).Hash -ne $savedHash) {throw 'Reopen changed valid v8 bytes before input'}
                Assert-Honey264State (Save-And-Read $w $save)
                if ((Get-FileHash -LiteralPath $save).Hash -ne $savedHash) {throw 'Honey craft did not round-trip exact v8 bytes'}
                Close-Game $w $game; $game=$null
            }
        }
        Write-Host 'Native ordinary Survival honey: separate LMB and RMB output clicks, sugar×3 from the real cursor, honey×1 moved from the occupied grid, untouched glass×1 auto-fitted into bag0, F5 and new-process v8 reopen.'

        if ($WithFullRejection) {
            # No room to reserve glass + remaining honey + sugar. Try BOTH
            # output buttons against the same full fixture, then retrieve the
            # unchanged honey from the same grid and compare every slot.
            [IO.File]::WriteAllText($save,(New-Honey264Fixture -Full))
            $before=(Get-FileHash -LiteralPath $save).Hash
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening the filled v8 source changed bytes'}
            $opened=Get-MarkerCount $openMarker
            Send-Key $w 69 0x12
            Wait-UpdateLog "$root/start.log" $openMarker ($opened+1)
            Normal-InventoryClick $w 41 130
            Normal-InventoryClick $w 157 68
            $craftBefore=Get-MarkerCount $marker
            Normal-InventoryClick $w 222 67
            Normal-InventoryClick $w 222 67 -Right
            if ((Get-MarkerCount $marker) -ne $craftBefore) {throw 'Full inventory accepted a sugar craft'}
            Normal-InventoryClick $w 157 68
            Normal-InventoryClick $w 41 130
            $closed=Get-MarkerCount $closeMarker
            Send-Key $w 69 0x12
            Wait-UpdateLog "$root/start.log" $closeMarker ($closed+1)
            Assert-Honey264State (Save-And-Read $w $save) -Full
            Close-Game $w $game; $game=$null
            Write-Host 'Native ordinary Survival full-stock witness: LMB and RMB output attempts produced no success marker; exact honey×2 and all 35 full stick stacks recovered, no sugar/glass, geometry unchanged. Error text is not logged by production and was not independently OCR-verified.'
        }
        $otherFilesAfter=@(Get-ChildItem -LiteralPath $dir -File -Filter '*.json'|
            Where-Object {$_.FullName -ne $save}|ForEach-Object {$_.Name}|Sort-Object)-join ';'
        if ($otherFilesAfter -cne $otherFilesBefore) {throw 'Unexpected extra save or migration backup from an already-v8 test'}
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $null=$game.WaitForExit(8000)}
        if ($existed) {
            [IO.File]::WriteAllBytes($save,$original)
            [IO.File]::SetLastWriteTimeUtc($save,$originalStamp)
            if ((Get-FileHash -LiteralPath $save).Hash -ne $originalHash) {throw 'Synthetic ordinary save restoration failed'}
        } elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)) {Remove-Item -LiteralPath $lock}
        foreach ($p in $protected.Keys) {
            if (!(Test-Path -LiteralPath $p) -or (Get-FileHash -LiteralPath $p).Hash -ne $protected[$p]) {
                throw "Honey smoke altered unrelated synthetic profile/save: $p"
            }
        }
    }
}
