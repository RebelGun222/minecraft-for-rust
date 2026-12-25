# Dot-source ONLY in atomic-preview-update.ps1's isolated Windows CI fixture.
# Inputs MUST be copies exported from the successful #8 native v7 -> v8 test,
# not hand-authored bytes, a real user world, or a compile of the current tree.
function Test-Preview5SaveGuard {
    param(
        [Parameter(Mandatory)]$Launcher,
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string]$World,
        [Parameter(Mandatory)][string]$HistoricalPath,
        [Parameter(Mandatory)][string]$Log,
        [Parameter(Mandatory)][string]$V8Fixture,
        [Parameter(Mandatory)][string]$V7Fixture
    )
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -ne 'true') {
        throw 'Historical save safety test requires Windows GitHub CI'
    }
    $Root=[IO.Path]::GetFullPath($Root)
    $runner=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')+'\'
    $expectedRoot=$runner+'atomic-preview-update-'
    $expectedProfile=Join-Path $Root 'local/AtomicIntegration26.4/standalone/worlds/default.json'
    if (!$Root.StartsWith($expectedRoot,[StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFullPath($World) -ne [IO.Path]::GetFullPath($expectedProfile) -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne (Join-Path $Root 'local') -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne (Join-Path $Root 'roaming')) {
        throw 'Refusing to touch any world outside the updater synthetic profile'
    }
    $World=(Resolve-Path -LiteralPath $World).Path
    $HistoricalPath=(Resolve-Path -LiteralPath $HistoricalPath).Path
    $V8Fixture=(Resolve-Path -LiteralPath $V8Fixture).Path
    $V7Fixture=(Resolve-Path -LiteralPath $V7Fixture).Path
    $exportRoot=$runner+'preview5-save-guard-input-'
    if (!$V8Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        !$V7Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        (Split-Path $V8Fixture -Parent) -ne (Split-Path $V7Fixture -Parent) -or
        (Split-Path $V8Fixture -Leaf) -ne 'default.json' -or
        (Split-Path $V7Fixture -Leaf) -ne 'default.pre-creative-v8.json') {
        throw 'Expected separately exported synthetic v8 writer output and v7 rollback'
    }
    # Reparse points in the supplied paths are not permitted.
    foreach ($path in @($World,$V8Fixture,$V7Fixture,$HistoricalPath)) {
        $item=Get-Item -LiteralPath $path -Force
        while ($item -and $item.FullName.StartsWith($runner,[StringComparison]::OrdinalIgnoreCase)) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Reparse point not permitted: $($item.FullName)"}
            $item=if ($item.PSIsContainer) {$item.Parent} else {$item.Directory}
        }
    }
    $hash5='e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef'
    $Launcher.Refresh()
    if ($Launcher.HasExited -or !$Launcher.MainWindowHandle -or
        $HistoricalPath -ne (Join-Path $Root 'Atomic-26.4-Preview.exe') -or
        $Launcher.Path -ne $HistoricalPath -or $Launcher.MainWindowTitle -ne 'Atomic Preview 26.4 #5' -or
        (Get-Item -LiteralPath $HistoricalPath).Length -ne 6068224 -or (Digest $HistoricalPath) -ne $hash5) {
        throw 'Fallback launcher is not the exact previously distributed #5 executable'
    }
    $v8=Get-Content -LiteralPath $V8Fixture -Raw | ConvertFrom-Json
    $v7=Get-Content -LiteralPath $V7Fixture -Raw | ConvertFrom-Json
    $newRows=@($v8.shared_cubes | Where-Object {$_ -is [array]})
    if ($v8.version -ne 8 -or $v8.creative_format -cne 'atomic-creative-v8' -or
        $newRows.Count -ne 1 -or $newRows[0][1] -cne 'atomic:andesite' -or
        ($newRows[0][0] -join ',') -ne '0,1,2' -or
        $v7.version -ne 7 -or $v7.PSObject.Properties.Name -contains 'creative_format' -or
        $v7.shared_cubes.Count -or
        (@($v7.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5' -or
        (@($v8.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5;0,1,2') {
        throw 'Synthetic export is not the known actual #8 migration fixture'
    }

    $backup=Join-Path (Split-Path $World -Parent) 'default.pre-creative-v8.json'
    $lock=[IO.Path]::ChangeExtension($World,'.lock')
    $hadLock=Test-Path -LiteralPath $lock
    if (Test-Path -LiteralPath $backup) {throw 'Expected no prior synthetic v8 backup'}
    $original=[IO.File]::ReadAllBytes($World)
    $originalHash=Digest $World
    $originalStamp=[IO.File]::GetLastWriteTimeUtc($World)
    $v8Hash=Digest $V8Fixture
    $v7Hash=Digest $V7Fixture
    $profilePath=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
    $profileBefore=Digest $profilePath
    $client=$null
    function Guard5-Count([string]$Marker) {
        return [regex]::Matches([string](Get-Content -LiteralPath $Log -Raw),[regex]::Escape($Marker)).Count
    }
    function Guard5-Verify {
        if ((Digest $World) -ne $v8Hash -or (Digest $backup) -ne $v7Hash -or
            (Digest $V8Fixture) -ne $v8Hash -or (Digest $V7Fixture) -ne $v7Hash -or
            [IO.File]::GetLastWriteTimeUtc($World) -ne $worldStamp -or
            [IO.File]::GetLastWriteTimeUtc($backup) -ne $backupStamp -or
            (Digest $profilePath) -ne $profileBefore) {
            throw 'Historical #5 changed v8 world/previous v7 rollback bytes or timestamps'
        }
    }
    function Guard5-MenuClick([IntPtr]$w,[double]$X,[double]$Y) {
        $cr=[AtomicPreviewInput+Rect]::new()
        if (!$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$cr)) {throw 'Missing native client rectangle'}
        $fit=[Math]::Max(.01,[Math]::Min(($cr.Right-12)/480,($cr.Bottom-12)/340))
        $k=[Math]::Min(1.95,$fit*.865)
        $cx=[int][Math]::Round(($cr.Right-480*$k)/2+$k*$X)
        $cy=[int][Math]::Round(($cr.Bottom-340*$k)/2+$k*$Y)
        Click-Native $w $cx $cy
    }
    function Guard5-Key([IntPtr]$w,[int]$VK,[int]$Scan) {
        $down=($Scan -shl 16) -bor 1
        Post-Native $w 0x100 $VK $down
        Start-Sleep -Milliseconds 250
        Post-Native $w 0x101 $VK ($down -bor 0xc0000000L)
        Start-Sleep -Milliseconds 250
    }
    try {
        # Only the updater's UUID-scoped synthetic world is replaced; exported
        # files are never opened for writing. The previous v7 copy is separate.
        Copy-Item -LiteralPath $V8Fixture -Destination $World -Force
        Copy-Item -LiteralPath $V7Fixture -Destination $backup
        $worldStamp=[IO.File]::GetLastWriteTimeUtc($World)
        $backupStamp=[IO.File]::GetLastWriteTimeUtc($backup)
        Guard5-Verify
        $ready='Atomic launcher: game process ended; Play ready'
        Wait-Log $Log $ready # Test-Play just closed an earlier real client.
        $readyBefore=Guard5-Count $ready
        $title='Atomic client menu screen: Title'
        $titleBefore=Guard5-Count $title
        $solo='Atomic client menu screen: Solo'
        $soloBefore=Guard5-Count $solo
        $worldMarker='Atomic client world: Creative'
        $worldBefore=Guard5-Count $worldMarker
        $entry='Atomic client entry: --atomic-menu'
        $entryBefore=Guard5-Count $entry
        $reject='Atomic creative: world rejected: unknown field `creative_format`'
        $rejectBefore=Guard5-Count $reject
        $returned='Atomic client menu: returned'
        $returnedBefore=Guard5-Count $returned
        $save='Atomic creative: saved feet '
        $saveBefore=Guard5-Count $save

        Click-Native $Launcher.MainWindowHandle 314 337 # genuine Home Play
        $client=Wait-Window $HistoricalPath 'Atomic Client · Main menu'
        if ($client.Id -eq $Launcher.Id -or $client.Path -ne $HistoricalPath) {throw 'Historical Play did not create its own client'}
        Wait-Log $Log $entry ($entryBefore+1)
        Wait-Log $Log $title ($titleBefore+1)
        Start-Sleep -Milliseconds 500
        Guard5-MenuClick $client.MainWindowHandle 240 163
        Wait-Log $Log $solo ($soloBefore+1)
        Guard5-MenuClick $client.MainWindowHandle 136 92
        Wait-Log $Log $worldMarker ($worldBefore+1)
        # Exact serde denial confirms it was v8 schema incompatibility, not a
        # missing file, failed texture load, or lock contention.
        Wait-Log $Log $reject ($rejectBefore+1)
        Guard5-Verify
        Guard5-Key $client.MainWindowHandle 116 0x3f # F5 while rejected
        Guard5-Verify
        if ((Guard5-Count $save) -ne $saveBefore) {throw 'Historical game claimed to save rejected v8'}
        Guard5-Key $client.MainWindowHandle 27 0x01 # Esc from error screen
        Wait-Log $Log $returned ($returnedBefore+1)
        Wait-Log $Log $title ($titleBefore+2)
        Guard5-Verify
        Close-Native $client
        $client=$null
        Wait-Log $Log $ready ($readyBefore+1)
        Guard5-Verify
        if ((Guard5-Count $save) -ne $saveBefore -or (Digest $HistoricalPath) -ne $hash5) {
            throw 'Historical #5 wrote a rejected world or its executable changed'
        }
        Write-Host 'Historical Preview #5 refused actual #8 Creative v8 writer output; F5, Esc and normal client close preserved both v8 and v7 backup byte hashes and timestamps.'
    } finally {
        if ($client -and !$client.HasExited) {Stop-Process -Id $client.Id -Force -ErrorAction SilentlyContinue; $null=$client.WaitForExit(10000)}
        [IO.File]::WriteAllBytes($World,$original)
        [IO.File]::SetLastWriteTimeUtc($World,$originalStamp)
        if ((Digest $World) -ne $originalHash) {throw 'Synthetic updater world restoration failed'}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
        if (!$hadLock -and (Test-Path -LiteralPath $lock)) {Remove-Item -LiteralPath $lock}
    }
}
