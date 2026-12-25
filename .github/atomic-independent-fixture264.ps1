# Narrow dev/CI-only recovery contract. The generic runner's observer is
# injected solely for synthetic self-tests; live wrapper uses actual files,
# actual historical game processes and the launcher production ready marker.
function Invoke-VerifiedFixtureGroup264($Cases,[scriptblock]$Observe) {
    $ErrorActionPreference='Stop'
    $errors=[Collections.Generic.List[string]]::new()
    function Stop-FixtureGroup264([string]$Recovery) {
        if ($Recovery) {$errors.Add("Safety gate: $Recovery")}
        throw ("Independent native fixture group FAILED:`n"+($errors -join "`n"))
    }
    function Assert-FixtureProof264($p) {
        if (!$p -or !$p.Healthy -or $p.ChildCount -ne 0 -or !$p.Identity -or !$p.Snapshot -or
            $p.EntryCount -lt 1 -or $p.ReadyCount -lt 1 -or $p.LastReady -le $p.LastEntry) {throw 'No proof of live idle launcher and closed client'}
    }
    try {$baseline=& $Observe $null @();Assert-FixtureProof264 $baseline} catch {Stop-FixtureGroup264 $_.Exception.Message}
    $lastProof=$baseline
    foreach($case in $Cases) {
        $clients=[Collections.Generic.List[object]]::new()
        try {
            $before=& $Observe $null @();Assert-FixtureProof264 $before
            if ($before.Snapshot -cne $baseline.Snapshot -or $before.Identity -cne $baseline.Identity) {throw 'Pre-scenario baseline/launcher differs from the original verified state'}
            if (!$before.Log.StartsWith($lastProof.Log,[StringComparison]::Ordinal) -or $before.EntryCount -ne $lastProof.EntryCount -or $before.ReadyCount -ne $lastProof.ReadyCount) {throw 'Unexpected launcher/client activity between independent fixtures'}
        } catch {Stop-FixtureGroup264 ("$($case.Name) preflight: $($_.Exception.Message)")}
        $failure=$null
        try {& $case.Action $clients}
        catch {$failure=$_; $errors.Add("$($case.Name): $($_.Exception.Message) [$($_.InvocationInfo.PositionMessage)]")}
        try {
            $after=& $Observe $before $clients;Assert-FixtureProof264 $after
            if ($after.Snapshot -cne $baseline.Snapshot -or $after.Identity -cne $baseline.Identity) {throw 'Fixture data/launcher not restored exactly'}
            if (!$after.Log.StartsWith($before.Log,[StringComparison]::Ordinal)) {throw 'Launcher log was replaced/truncated during scenario'}
            $entry=$after.EntryCount-$before.EntryCount;$ready=$after.ReadyCount-$before.ReadyCount
            if ($entry -ne $ready -or $entry -ne $clients.Count -or $entry -lt 1 -or $entry -gt $case.ExpectedClients -or
                (!$failure -and $entry -ne $case.ExpectedClients) -or $after.LastReady -le $before.Log.Length) {
                throw "Client identity/entry/exit accounting failed: tracked=$($clients.Count), entry=$entry, ready=$ready"
            }
        } catch {Stop-FixtureGroup264 ("$($case.Name) recovery: $($_.Exception.Message)")}
        $lastProof=$after
        if ($failure) {Write-Warning "$($case.Name) failed; exact fixture and live idle launcher restored, trying next independent case only."}
        else {Write-Host "$($case.Name) passed; verified isolated fixture cleanup."}
    }
    if ($errors.Count) {Stop-FixtureGroup264 ''}
}

# Snapshot only a validated disposable CI root. Directory timestamps are not
# witnesses: creating/deleting a scratch save changes them legally. Directory
# existence/type and every file's path, length, SHA-256 and UTC mtime ARE.
function Get-NativeFixtureSnapshot264([string]$Root,[string[]]$Canaries) {
    $rootFull=[IO.Path]::GetFullPath($Root)
    $data=Join-Path $rootFull 'data'
    $paths=[Collections.Generic.List[object]]::new()
    $queue=[Collections.Generic.Stack[string]]::new();$queue.Push($data)
    function Add-FixtureEntry264($entry) {
        if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Reparse point in fixture: $($entry.Name)"}
        $relative=[IO.Path]::GetRelativePath($rootFull,$entry.FullName)
        if ($relative -eq '..' -or $relative.StartsWith('..'+[IO.Path]::DirectorySeparatorChar)) {throw 'Fixture entry escaped disposable root'}
        if ($entry.PSIsContainer) {
            $paths.Add([ordered]@{Path=$relative;Kind='directory'})
        } else {
            $length=$entry.Length;$mtime=$entry.LastWriteTimeUtc.Ticks
            $hash=(Get-FileHash -LiteralPath $entry.FullName -Algorithm SHA256).Hash
            $entry.Refresh()
            if (!$entry.Exists -or $entry.Length -ne $length -or $entry.LastWriteTimeUtc.Ticks -ne $mtime) {throw "Fixture entry changed while hashing: $relative"}
            $paths.Add([ordered]@{Path=$relative;Kind='file';Length=$length;Stamp=$mtime;Hash=$hash})
        }
    }
    while ($queue.Count) {
        $dir=Get-Item -LiteralPath $queue.Pop() -Force
        if (!$dir.PSIsContainer) {throw 'Fixture directory missing'}
        Add-FixtureEntry264 $dir
        foreach ($entry in @(Get-ChildItem -LiteralPath $dir.FullName -Force)) {
            if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Reparse point in fixture: $($entry.Name)"}
            if ($entry.PSIsContainer) {$queue.Push($entry.FullName)} else {Add-FixtureEntry264 $entry}
        }
    }
    # The stable updater-selection canary sits outside data; don't omit it.
    foreach ($path in $Canaries) {
        $full=[IO.Path]::GetFullPath($path)
        if (!$full.StartsWith($rootFull+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {throw 'Canary outside disposable root'}
        if ($full.StartsWith($data+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {continue}
        $entry=Get-Item -LiteralPath $full -Force
        if ($entry.PSIsContainer) {throw 'Expected canary file'}
        $parent=$entry.Directory
        while ($parent -and $parent.FullName.StartsWith($rootFull,[StringComparison]::OrdinalIgnoreCase)) {
            if ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Reparse point in canary path'}
            $parent=$parent.Parent
        }
        Add-FixtureEntry264 $entry
    }
    return ConvertTo-Json -Compress -Depth 4 -InputObject @($paths | Sort-Object -Property Path)
}

# Actual process/log observer for this one preview CI group, not a simulator.
function Invoke-LootProgramFixtureGroup264($Launcher) {
    Assert-LootProgramFixtureProfile264
    if (!$IsWindows -or !$env:RUNNER_TEMP) {throw 'Requires actual Windows CI launcher'}
    $rootFull=[IO.Path]::GetFullPath($root)
    $runnerFull=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $rootEntry=Get-Item -LiteralPath $rootFull -Force
    if ($rootEntry.Parent.FullName -ne $runnerFull -or $rootEntry.Name -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' -or
        ($rootEntry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne (Join-Path $rootFull 'data')) {throw 'Refusing fixture group outside unique redirected runner profile'}
    $exactPath=[IO.Path]::GetFullPath($active)
    if (!$exactPath.StartsWith($rootFull+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Launcher path outside disposable root'}
    $Launcher.Refresh();if ($Launcher.HasExited -or !$Launcher.MainWindowHandle) {throw 'Launcher unavailable'}
    $launcherId=$Launcher.Id;$started=$Launcher.StartTime.ToUniversalTime().Ticks;$window=[long]$Launcher.MainWindowHandle
    $title=$launcherTitle;$name=$script:AtomicProcessName;$logPath=Join-Path $rootFull 'start.log'
    $logEntry=Get-Item -LiteralPath $logPath -Force
    if ($logEntry.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Unexpected launcher log link'}
    $canaries=@($guardFiles.Keys)
    # Reject reparse points and paths before reading any expected canary hash.
    $null=Get-NativeFixtureSnapshot264 $rootFull $canaries
    foreach($p in $canaries) {if ((Get-FileHash -LiteralPath $p).Hash -cne $guardFiles[$p]) {throw 'Stable canary already changed'}}
    $identity="$launcherId|$started|$window|$exactPath|$title"
    $entryMarker='Atomic client entry: --atomic-menu'
    # main.rs child.try_wait Ok(Some(exit)) sets game=None immediately before
    # emitting this real marker; enabled Play is subsequently game.is_none().
    $readyMarker='Atomic launcher: game process ended; Play ready'
    $getRuntime={
        $process=Get-Process -Id $launcherId -ErrorAction Stop;$process.Refresh()
        if ($process.HasExited -or $process.StartTime.ToUniversalTime().Ticks -ne $started -or $process.Path -ne $exactPath -or
            [long]$process.MainWindowHandle -ne $window -or $process.MainWindowTitle -cne $title) {throw 'Launcher identity changed'}
        $matching=@(Get-Process -Name $name -ErrorAction SilentlyContinue)
        $descendants=@(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId = $launcherId" -ErrorAction Stop)
        $residue=0
        foreach($witness in $tracked) {
            $old=Get-Process -Id $witness.Id -ErrorAction SilentlyContinue
            if ($old) {
                if ($old.StartTime.ToUniversalTime().Ticks -ne $witness.StartTicks) {throw 'Tracked client PID was reused; exact absence no longer provable'}
                $residue++
            }
        }
        $childCount=[Math]::Max([Math]::Max(($matching.Count-1),$descendants.Count),$residue)
        if ($matching.Count -lt 1 -or @($matching | Where-Object {$_.Id -eq $launcherId}).Count -ne 1) {throw 'Launcher process absent from exact process set'}
        $log=[string](Get-Content -LiteralPath $logPath -Raw)
        $entries=[regex]::Matches($log,[regex]::Escape($entryMarker)).Count
        $readies=[regex]::Matches($log,[regex]::Escape($readyMarker)).Count
        return @{Healthy=[bool]$process.Responding;Identity=$identity;ChildCount=$childCount;Log=$log;EntryCount=$entries;ReadyCount=$readies;LastEntry=$log.LastIndexOf($entryMarker,[StringComparison]::Ordinal);LastReady=$log.LastIndexOf($readyMarker,[StringComparison]::Ordinal)}
    }
    $observe={param($before,$tracked)
        # Bounded observation only: the fixture finally owns all cleanup.
        # Never kill/relaunch a process to make the gate pass.
        $clock=[Diagnostics.Stopwatch]::StartNew()
        do {
            $state=& $getRuntime
            $ready=$state.Healthy -and $state.ChildCount -eq 0 -and $state.LastReady -gt $state.LastEntry
            if ($before) {$ready=$ready -and ($state.EntryCount-$before.EntryCount -eq $state.ReadyCount-$before.ReadyCount)}
            if ($ready) {break}
            Start-Sleep -Milliseconds 100
        } while ($clock.ElapsedMilliseconds -lt 5000)
        if (!$ready) {throw 'Launcher/client closure readiness was not proven within 5 seconds'}
        $snapshot=Get-NativeFixtureSnapshot264 $rootFull $canaries
        $again=& $getRuntime
        if (!$again.Healthy -or $again.ChildCount -ne 0 -or $again.Log -cne $state.Log -or $again.Identity -cne $state.Identity) {throw 'Launcher or process/log state changed during file verification'}
        $again.Snapshot=$snapshot
        return $again
    }
    $cases=@(
        @{Name='ordinary table loot stone';ExpectedClients=3;Action={param($clients) Test-NormalLootProgram264 $Launcher -Material stone -ObservedClients $clients}},
        @{Name='ordinary table loot oak planks';ExpectedClients=3;Action={param($clients) Test-NormalLootProgram264 $Launcher -Material planks -ObservedClients $clients}},
        @{Name='ordinary table loot oak log and named axe';ExpectedClients=3;Action={param($clients) Test-NormalLootProgram264 $Launcher -Material wood -ObservedClients $clients}}
    )
    Invoke-VerifiedFixtureGroup264 $cases $observe
}
