# Native opt-in v13 witness. Prepared birch/axe stock is a disposable CI
# fixture, not a claim that the current ordinary starter produces birch.
# No dependence on, or replacement of, the historical #5/v12 export.
function Test-NormalSharedV13264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-shared-v13.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
    if (!$IsWindows -or !$integration -or $profileDir -ne 'AtomicIntegration26.4' -or
        $env:GITHUB_ACTIONS -ne 'true' -or $env:ATOMIC_GUI_PROBE -ne '1' -or !$env:RUNNER_TEMP -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne [IO.Path]::GetFullPath((Join-Path $root 'data')) -or
        [IO.Path]::GetFullPath($dir) -ne [IO.Path]::GetFullPath((Join-Path $root 'data/AtomicIntegration26.4/standalone/worlds')) -or
        $guardFiles.Count -lt 6) {throw 'v13 birch witness requires disposable Windows integration CI'}
    $rootFull=[IO.Path]::GetFullPath($root)
    $runnerFull=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $rootEntry=Get-Item -LiteralPath $rootFull -Force
    if ($rootEntry.Parent.FullName -ne $runnerFull -or $rootEntry.Name -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' -or
        ($rootEntry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        !([IO.Path]::GetFullPath($active).StartsWith($rootFull+'\',[StringComparison]::OrdinalIgnoreCase))) {
        throw 'Refusing v13 test outside unique redirected runner root'
    }
    # Reuse the current independent fixture snapshot, even when the earlier
    # loot group was not selected. Dot-sourcing defines functions only.
    if (!(Get-Command Get-NativeFixtureSnapshot264 -CommandType Function -ErrorAction SilentlyContinue)) {
        . "$PSScriptRoot/atomic-independent-fixture264.ps1"
    }
    $canaries=@($guardFiles.Keys)
    $baseline=Get-NativeFixtureSnapshot264 $rootFull $canaries
    foreach($p in $canaries) {if ((Get-FileHash -LiteralPath $p).Hash -cne $guardFiles[$p]) {throw "Stable canary already changed: $p"}}
    if (@(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v13*.json').Count) {throw 'Unexpected prior synthetic v13 rollback'}
    $historicalV12=[Environment]::GetEnvironmentVariable('ATOMIC_V12_GUARD_DIR','Process')
    if ([Environment]::GetEnvironmentVariable('ATOMIC_V13_GUARD_DIR','Process')) {throw 'Expected no historical v13 export pointer before this run'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $hadLock=Test-Path -LiteralPath $lock
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $originalHash=if ($existed){(Get-FileHash -LiteralPath $save).Hash} else {$null}
    $originalStamp=if ($existed){[IO.File]::GetLastWriteTimeUtc($save)} else {$null}
    $Launcher.Refresh()
    if ($Launcher.HasExited -or !$Launcher.MainWindowHandle -or $Launcher.Path -ne $active -or
        $Launcher.MainWindowTitle -cne $launcherTitle) {throw 'Verified preview launcher unavailable'}
    $launcherStarted=$Launcher.StartTime.ToUniversalTime().Ticks
    $clients=[Collections.Generic.HashSet[int]]::new()
    function Assert-SharedV13Client264($Client) {
        $Client.Refresh()
        if ($Client.HasExited -or $Client.Id -eq $Launcher.Id -or $Client.Path -ne $active -or
            !$Client.MainWindowHandle -or $Client.MainWindowTitle -cne 'Atomic Client · Main menu' -or
            !$clients.Add($Client.Id)) {throw 'Expected distinct actual client from preview Play'}
        $os=@(Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $($Client.Id)" -ErrorAction Stop)
        if ($os.Count -ne 1 -or $os[0].ParentProcessId -ne $Launcher.Id -or $os[0].ExecutablePath -ne $active -or
            $Client.StartTime.ToUniversalTime().Ticks -lt $launcherStarted) {throw 'Client is not a real child of the verified launcher'}
    }
    function Assert-SharedV13Geometry264($doc,[switch]$BirchPresent) {
        $expected='0,0,1;0,0,2;0,0,3;0,0,4;0,0,5'
        if ($BirchPresent) {$expected+=';0,1,2'}
        $expected+=';2,0,4;2,1,4'
        $count=if ($BirchPresent){2}else{1}
        if ($doc.world.shared_cubes.Count -ne $count -or
            (($doc.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -cne $expected -or
            $doc.world.materials.Count -ne 0 -or $doc.world.PSObject.Properties.Name -contains 'creative_format' -or
            $doc.drops.Count -ne 0 -or @($doc.storage | Where-Object {$_}).Count -ne 0) {throw 'Unexpected shared cube geometry, dropped item, or non-ordinary save metadata'}
        $seen=@{}
        foreach ($row in $doc.world.shared_cubes) {
            $cell=$row[0] -join ','
            if ($seen.ContainsKey($cell)) {throw 'Duplicate shared cell in fixture'}
            $seen[$cell]=$row[1]
        }
        if ($seen['2,1,4'] -cne 'atomic:stone_bricks' -or
            ($BirchPresent -and $seen['0,1,2'] -cne 'atomic:birch_planks') -or
            (!$BirchPresent -and $seen.ContainsKey('0,1,2'))) {throw 'Old v12 masonry sentinel or new actual birch identity changed'}
    }
    function Assert-SharedV13Inventory264($doc,[int]$Birch,[int]$Wear) {
        Assert-Count $doc 'minecraft:birch_planks' $Birch
        Assert-Count $doc 'minecraft:wooden_axe' 1
        if ((Get-ItemStack $doc 'minecraft:wooden_axe').wear -ne $Wear -or
            ($doc.slots | Where-Object {$_} | Measure-Object -Property count -Sum).Sum -ne ($Birch+1)) {
            throw 'Unexpected inventory or axe durability changed other than the exact break'
        }
    }
    $game=$null
    try {
        # Existing v12 masonry stays off the default camera ray. Exact old
        # marker and legitimate named inventory, without any new placed cube.
        $fixture='{"version":12,"world":{"version":9,"survival_format":"atomic-survival-shared-v12","blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[2,0,4],[2,1,4]],"shared_cubes":[[[2,1,4],"atomic:stone_bricks"]]},"slots":[{"item":"minecraft:birch_planks","count":2,"wear":0},{"item":"minecraft:wooden_axe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash -LiteralPath $save).Hash
        $game=Start-Client $Launcher; Assert-SharedV13Client264 $game; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $before) {throw 'Opening existing v12 changed bytes'}
        $prior=Save-And-Read $w $save
        Assert-SharedV13Geometry264 $prior
        Assert-SharedV13Inventory264 $prior 2 5
        if ($prior.version -ne 12 -or $prior.world.version -ne 9 -or
            $prior.world.survival_format -cne 'atomic-survival-shared-v12' -or
            (Get-FileHash -LiteralPath $save).Hash -ne $before -or
            (Test-Path -LiteralPath $backup)) {throw 'Pre-placement v12 bytes changed or v13 migrated from mere inventory'}
        Choose-Item $w $prior 'minecraft:birch_planks'
        Slab-Click $w -Right
        $placed=Save-And-Read $w $save
        Assert-SharedV13Geometry264 $placed -BirchPresent
        Assert-SharedV13Inventory264 $placed 1 5
        if ($placed.version -ne 13 -or $placed.world.version -ne 10 -or
            $placed.world.survival_format -cne 'atomic-survival-shared-v13' -or
            !(Test-Path -LiteralPath $backup -PathType Leaf) -or
            (Get-FileHash -LiteralPath $backup).Hash -ne $before -or
            @(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v13*.json').Count -ne 1) {throw 'Real birch placement did not create exactly one original v12 backup'}
        $backupStamp=[IO.File]::GetLastWriteTimeUtc($backup)
        $digest=(Get-FileHash -LiteralPath $save).Hash
        # Export *only* this native writer output and its validated rollback.
        # Separate from the prior #5/v12 fixture and from the game profile.
        $export=[IO.Path]::GetFullPath((Join-Path $runnerFull ('preview12-survival-guard-input-'+[guid]::NewGuid().ToString('N'))))
        if ([IO.Path]::GetDirectoryName($export) -ne $runnerFull -or (Test-Path -LiteralPath $export)) {
            throw 'Unexpected v13 witness export directory'
        }
        [IO.Directory]::CreateDirectory($export) | Out-Null
        $exportEntry=Get-Item -LiteralPath $export -Force
        if (!$exportEntry.PSIsContainer -or ($exportEntry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $exportEntry.Parent.FullName -ne $runnerFull -or @(Get-ChildItem -LiteralPath $export -Force).Count) {
            throw 'v13 export path is not a new empty runner directory'
        }
        $exportNew=Join-Path $export 'survival.json'
        $exportOld=Join-Path $export 'survival.pre-v13.json'
        # File.Copy overwrite=false fails if any target unexpectedly exists.
        [IO.File]::Copy($save,$exportNew,$false)
        [IO.File]::Copy($backup,$exportOld,$false)
        if ((Get-FileHash -LiteralPath $exportNew).Hash -ne $digest -or
            (Get-FileHash -LiteralPath $exportOld).Hash -ne $before -or
            @(Get-ChildItem -LiteralPath $export -Force).Count -ne 2) {throw 'Native v13 writer witness export mismatch'}
        $env:ATOMIC_V13_GUARD_DIR=$export
        Close-Game $w $game; $game=$null
        $game=Start-Client $Launcher; Assert-SharedV13Client264 $game; $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Reenter changed v13 before input'}
        $placed=Save-And-Read $w $save
        Assert-SharedV13Geometry264 $placed -BirchPresent
        Assert-SharedV13Inventory264 $placed 1 5
        if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Physical birch v13 reload changed bytes on F5'}
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-264-ordinary-birch-v13'}
        # The real default camera targets the saved new cube. Wood axe is
        # verified 30 nominal dry ticks; hold below subsequent grass break.
        Choose-Item $w $placed 'minecraft:wooden_axe'
        $receipt='Atomic loot264 program: minecraft:birch_planks state=17 sha256=183d1fb15f596e54b19140f152c09595b0d40869331c4d1f56c554fd3d0a41e7 drop=minecraft:birch_planks count=1'
        $rolls=Get-MarkerCount $receipt
        Hold-Mine $w 1750
        Wait-UpdateLog "$root/start.log" $receipt ($rolls+1)
        Start-Sleep -Milliseconds 750
        function Assert-SharedV13Recovered264($doc) {
            Assert-SharedV13Geometry264 $doc
            Assert-SharedV13Inventory264 $doc 2 6
            if ($doc.version -ne 13 -or $doc.world.version -ne 10 -or
                $doc.world.survival_format -cne 'atomic-survival-shared-v13' -or
                (Get-FileHash -LiteralPath $backup).Hash -ne $before -or
                [IO.File]::GetLastWriteTimeUtc($backup) -ne $backupStamp -or
                @(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-shared-v13*.json').Count -ne 1 -or
                (Get-MarkerCount $receipt) -ne ($rolls+1)) {
                throw 'Birch pickup, exact once-only receipt, sticky v13 or single original v12 rollback changed'
            }
        }
        $done=Save-And-Read $w $save
        Assert-SharedV13Recovered264 $done
        $digest=(Get-FileHash -LiteralPath $save).Hash
        for ($i=0;$i -lt 2;$i++) {
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; Assert-SharedV13Client264 $game; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Completed v13 reopen changed bytes'}
            $done=Save-And-Read $w $save
            Assert-SharedV13Recovered264 $done
            if ((Get-FileHash -LiteralPath $save).Hash -ne $digest) {throw 'Completed v13 F5 changed bytes'}
        }
        Close-Game $w $game; $game=$null
        if ($clients.Count -ne 4) {throw 'Expected initial client, placed reload, and two completed reloads'}
        Write-Host 'Native 26.4 prepared birch: actual Play/RMB v12->v13, old masonry preserved, one exact v12 copy, real new process persisted cube, LMB wooden axe +1 wear, state17/hash receipt x1 and pickup, sticky v13 after removal, two further F5/reopens.'
    } finally {
        if ($game -and !$game.HasExited) {
            if ($game.Id -eq $Launcher.Id -or $game.Path -ne $active) {throw 'Refusing to stop process outside disposable launcher'}
            Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue
            if (!$game.WaitForExit(8000)) {throw 'Could not stop the isolated fixture client'}
        }
        if ($existed) {
            [IO.File]::WriteAllBytes($save,$original);[IO.File]::SetLastWriteTimeUtc($save,$originalStamp)
            if ((Get-FileHash -LiteralPath $save).Hash -ne $originalHash -or [IO.File]::GetLastWriteTimeUtc($save) -ne $originalStamp) {throw 'Original synthetic ordinary save not restored'}
        } elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)) {Remove-Item -LiteralPath $lock}
        $after=Get-NativeFixtureSnapshot264 $rootFull $canaries
        if ($after -cne $baseline) {throw 'v13 fixture touched other profile/world/stable canary bytes or timestamps'}
        if ([Environment]::GetEnvironmentVariable('ATOMIC_V12_GUARD_DIR','Process') -cne $historicalV12) {
            throw 'Independent v13 witness modified historical v12 export pointer'
        }
    }
}
