# Native ordinary table-driven loot witness. Only imported by live.ps1.
# Prepared v10 stock is a geometry/cursor fixture, not a fresh-world claim.
function Assert-LootProgramFixtureProfile264 {
    if (!$integration -or $profileDir -ne 'AtomicIntegration26.4' -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath((Split-Path $world)) -ne [IO.Path]::GetFullPath((Join-Path $root 'data/AtomicIntegration26.4/standalone/worlds')) -or
        $guardFiles.Count -lt 6 -or $env:GITHUB_ACTIONS -ne 'true' -or $env:ATOMIC_GUI_PROBE -ne '1') {
        throw 'Loot program witness requires disposable integration CI and read-only receipt opt-in'
    }
}
function Test-NormalLootProgram264($Launcher,[ValidateSet('stone','planks','wood')][string]$Material,[Collections.Generic.List[object]]$ObservedClients) {
    function Record-LootClient264($Client) {
        if ($null -eq $ObservedClients) {return}
        $Client.Refresh()
        if ($Client.HasExited -or $Client.Id -eq $Launcher.Id -or $Client.Path -ne $active -or
            !$Client.MainWindowHandle -or $Client.MainWindowTitle -cne 'Atomic Client · Main menu') {throw 'Cannot prove actual fixture client identity'}
        $started=$Client.StartTime.ToUniversalTime().Ticks
        $os=@(Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $($Client.Id)" -ErrorAction Stop)
        if ($os.Count -ne 1 -or $os[0].ParentProcessId -ne $Launcher.Id -or $os[0].ExecutablePath -ne $active -or
            $started -lt $Launcher.StartTime.ToUniversalTime().Ticks) {throw 'Returned client is not an actual child of the verified launcher'}
        if (@($ObservedClients | Where-Object {$_.Id -eq $Client.Id}).Count) {throw 'Fixture client PID reused within scenario'}
        $ObservedClients.Add(@{Id=$Client.Id;StartTicks=$started})
    }
    Assert-LootProgramFixtureProfile264
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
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
        $cases=@(
            @{ material='stone'; result='atomic:cobblestone'; tool='atomic:stone_pickaxe'; wear=37; hold=1250; receipt='Atomic loot264 program: minecraft:stone state=1 sha256=5debe1f9b49a5f95946cbbe21ac23200990ab68d7da010cbcf1d316cab8946f5 drop=minecraft:cobblestone count=1' },
            @{ material='planks'; result='atomic:planks'; tool=$null; wear=0; hold=3550; receipt='Atomic loot264 program: minecraft:oak_planks state=15 sha256=5248f2280976d57d3ed753ac9478bb8c39548a309cddc86f8abcb741dd560dd4 drop=minecraft:oak_planks count=1' },
            @{ material='wood'; result='atomic:wood'; tool='minecraft:wooden_axe'; wear=37; hold=0; receipt='Atomic loot264 program: minecraft:oak_log state=140 sha256=f9d5edf2c000c3d93a865c8bb112487ed1d1319ed4417f9d127d14084b39a505 drop=minecraft:oak_log count=1' }
        )
        if ($Material) {$cases=@($cases | Where-Object {$_.material -eq $Material})}
        foreach ($case in $cases) {
            # No floor at 0,0,2: actual default ray reaches 0,0,1. The
            # 4-block Euclidean gap is beyond ordinary pickup radius 3.25.
            # W later walks along intact grass at z=5,4,3 to collect it.
            $item=if ($case.tool) {'{"item":"'+$case.tool+'","count":1,"wear":'+$case.wear+'}'} else {'null'}
            $fixture='{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,3],[0,0,4],[0,0,5]],"materials":[[[0,0,1],"'+$case.material+'"]]},"slots":['+$item+',null,null,null,null,null,null,null,null],"drops":[]}'
            [IO.File]::WriteAllText($save,$fixture)
            $before=(Get-FileHash -LiteralPath $save).Hash
            $game=Start-Client $Launcher; Record-LootClient264 $game; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening prepared loot save changed bytes'}
            $initial=Get-Content -LiteralPath $save -Raw | ConvertFrom-Json
            Assert-Count $initial $case.result 0
            if ($case.tool) {Choose-Item $w $initial $case.tool} else {Send-Key $w 57 0x0a} # empty slot 9
            $n=Get-MarkerCount $case.receipt
            if ($case.material -eq 'wood') {
                # Actual distant oak target, exact axis=y receipt, named tool.
                # 800ms must be shorter than its 30t dry plan; no drop or wear.
                $all='Atomic GUI ordinary broken:'
                $breakBefore=Get-MarkerCount $all
                Hold-Mine $w 800
                $short=Save-And-Read $w $save
                if ((Get-MarkerCount $all) -ne $breakBefore -or (Get-MarkerCount $case.receipt) -ne $n -or
                    $short.world.materials.Count -ne 1 -or $short.world.materials[0][1] -cne 'wood' -or
                    ($short.world.materials[0][0] -join ',') -ne '0,0,1' -or $short.drops.Count -ne 0 -or
                    (Get-ItemStack $short $case.tool).wear -ne $case.wear) {
                    throw 'Short wooden-axe press changed oak, inventory or tool'
                }
                # Release on observed break, not an arbitrary wall-clock hold.
                # The distant fixture deliberately leaves loot loose until W.
                $event='Atomic GUI ordinary broken: atomic:wood at [0, 0, 1]'
                $eventBefore=Get-MarkerCount $event
                $planMarker='Atomic GUI ordinary harvest: minecraft:oak_log ticks=30 wear=1 tool=minecraft:wooden_axe'
                $planBefore=Get-MarkerCount $planMarker
                $clock=[Diagnostics.Stopwatch]::StartNew();$seen=$false
                Post-Input $w 0x201 1 0
                try {
                    while ($clock.ElapsedMilliseconds -lt 10000) {
                        if ((Get-MarkerCount $all) -gt $breakBefore) {
                            $seen=(Get-MarkerCount $event) -eq ($eventBefore+1);break
                        }
                        Start-Sleep -Milliseconds 10
                    }
                } finally {Post-Input $w 0x202 0 0}
                if (!$seen -or (Get-MarkerCount $all) -ne ($breakBefore+1)) {
                    throw 'Axe did not break exactly the real oak cell'
                }
                Wait-UpdateLog "$root/start.log" $planMarker ($planBefore+1)
                if ((Get-MarkerCount $planMarker) -ne ($planBefore+1)) {
                    throw 'Expected exactly one authoritative 30t/+1 wooden axe plan'
                }
                Write-Host "Native wooden axe: short press kept oak and wear; authoritative 30t/+1 actual break in $($clock.ElapsedMilliseconds)ms (host timing, not Java comparison)."
            } else {Hold-Mine $w $case.hold}
            Wait-UpdateLog "$root/start.log" $case.receipt ($n+1)
            Start-Sleep -Milliseconds 750
            $loose=Save-And-Read $w $save
            function Assert-LootState264($doc,[switch]$Collected) {
                if ($doc.version -ne 10 -or
                    (($doc.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,3;0,0,4;0,0,5' -or
                    $doc.world.materials.Count -ne 0 -or @($doc.storage | Where-Object {$_}).Count -ne 0) {throw "Wrong geometry or storage after $($case.material) break"}
                if ($case.tool) {
                    Assert-Count $doc $case.tool 1
                    if ((Get-ItemStack $doc $case.tool).wear -ne ($case.wear+1)) {throw 'Selected ordinary tool wear not exactly +1'}
                }
                if ($Collected) {
                    Assert-Count $doc $case.result 1
                    if ($doc.drops.Count -ne 0) {throw 'Picked item still exists as world drop'}
                } else {
                    Assert-Count $doc $case.result 0
                    if ($doc.drops.Count -ne 1 -or $doc.drops[0].item -cne $case.result -or
                        ($doc.drops[0].cell -join ',') -ne '0,0,1' -or
                        ($null -ne $doc.drops[0].PSObject.Properties['count'] -and $doc.drops[0].count -ne 1)) {throw 'Expected one loose stack x1 at the actual broken cell'}
                }
                $total=($doc.slots | Where-Object {$_} | Measure-Object -Property count -Sum).Sum
                $expected=[int][bool]$case.tool+[int][bool]$Collected
                if ([int]$total -ne $expected) {throw 'Unexpected inventory or duplicated result'}
            }
            Assert-LootState264 $loose
            if ((Get-MarkerCount $case.receipt) -ne ($n+1)) {throw 'More than one program plan on one break'}
            $digest=(Get-FileHash -LiteralPath $save).Hash
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; Record-LootClient264 $game; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Loose-drop reopen changed bytes'}
            $loose=Save-And-Read $w $save
            Assert-LootState264 $loose
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Loose-drop F5 changed bytes'}
            Hold-Key $w 87 0x11 410
            $done=Save-And-Read $w $save
            Assert-LootState264 $done -Collected
            $digest=(Get-FileHash -LiteralPath $save).Hash
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; Record-LootClient264 $game; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Collected-drop reopen changed bytes'}
            $done=Save-And-Read $w $save
            Assert-LootState264 $done -Collected
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest -or (Get-MarkerCount $case.receipt) -ne ($n+1)) {throw 'Reentry repeated a roll or changed completed save'}
            Close-Game $w $game; $game=$null
            Write-Host "Native ordinary 26.4 table program: $($case.material) source receipt, actual mouse break, exact loose stack before pickup, first reopen loose, real W pickup, second reopen collected and bytes unchanged."
        }
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $game.WaitForExit(8000)|Out-Null}
        if ($existed) {
            [IO.File]::WriteAllBytes($save,$original);[IO.File]::SetLastWriteTimeUtc($save,$originalStamp)
            if ((Get-FileHash -LiteralPath $save).Hash -ne $originalHash -or [IO.File]::GetLastWriteTimeUtc($save) -ne $originalStamp) {throw 'Original synthetic ordinary save not restored'}
        } elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)) {Remove-Item -LiteralPath $lock}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path -LiteralPath $p) {@{Hash=(Get-FileHash -LiteralPath $p).Hash;Stamp=[IO.File]::GetLastWriteTimeUtc($p)}} else {$null}
            if (($null -eq $new) -ne ($null -eq $protected[$p]) -or
                ($new -and ($new.Hash -ne $protected[$p].Hash -or $new.Stamp -ne $protected[$p].Stamp))) {throw "Loot program witness touched unrelated file $p"}
        }
        foreach ($file in @(Get-ChildItem -LiteralPath $dir -File)) {
            if ($file.FullName -ne $save -and !$protected.ContainsKey($file.FullName)) {throw "Unexpected file in test world directory: $($file.Name)"}
        }
    }
}
