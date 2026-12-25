# Dot-source ONLY in live.ps1's isolated runner fixture after closing its game.
# This uses the real launcher, game menu, E palette, visible page arrow, mouse, F5 and LMB.
function Test-CreativeExpansion264($Launcher) {
    if (!(Test-Path $world -PathType Leaf) -or
        !([IO.Path]::GetFullPath($world).StartsWith(
            [IO.Path]::GetFullPath($root).TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase))) {
        throw 'Creative v7 smoke requires a dedicated synthetic Windows runner root'
    }
    $dir=Split-Path $world
    $backupGlob='default.pre-creative-v7*.json'
    if (@(Get-ChildItem -LiteralPath $dir -Filter $backupGlob).Count) {throw 'Expected no prior v7 backup'}
    $original=[IO.File]::ReadAllBytes($world)
    $originalHash=(Get-FileHash $world).Hash
    $guard=@{}
    foreach ($p in @($profile)+@(Get-ChildItem -LiteralPath $dir -File |
        Where-Object {$_.FullName -ne $world} | ForEach-Object {$_.FullName})) {
        $guard[$p]=(Get-FileHash $p).Hash
    }
    $game=$null
    try {
        # Existing 821-compatible sticky v6 save with no shared cubes left.
        [IO.File]::WriteAllText($world,'{"version":6,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]}')
        $before=(Get-FileHash $world).Hash
        $floor='0,0,1;0,0,2;0,0,3;0,0,4;0,0,5'
        $cube='atomic:acacia_planks'
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 1
        if ((Get-FileHash $world).Hash -ne $before) {throw 'Opening legacy v6 modified it'}
        Send-Key $w 13 0x1c
        $opened=Get-MarkerCount 'Atomic creative: palette open'
        Send-Key $w 69 0x12
        Wait-UpdateLog "$root/start.log" 'Atomic creative: palette open' ($opened+1)
        # Real page arrow, followed by a click on first expansion row.
        $rect=[AtomicInput+Rect]::new()
        if (![AtomicInput]::GetClientRect($w,[ref]$rect)) {throw 'Missing Creative drawable area'}
        $s=[Math]::Min(2.0,[Math]::Min($rect.Right/416.0,$rect.Bottom/464.0))
        $x=($rect.Right-384.0*$s)/2.0
        $y=($rect.Bottom-432.0*$s)/2.0
        Send-Click $w ([int][Math]::Round($x+346.0*$s)) ([int][Math]::Round($y+47.0*$s)) -Move
        $marker="Atomic creative: selected $cube in slot 5"
        $n=Get-MarkerCount $marker
        Send-Click $w ([int][Math]::Round($x+59.0*$s)) ([int][Math]::Round($y+87.0*$s)) -Move
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Send-Key $w 69 0x12
        $unchanged=Save-And-Read $w $world
        if ($unchanged.version -ne 6 -or (Get-FileHash $world).Hash -ne $before -or
            @(Get-ChildItem -LiteralPath $dir -Filter $backupGlob).Count) {throw 'Selecting from new page migrated the legacy save prematurely'}
        Send-Key $w 53 0x06
        Slab-Click $w -Right
        $placed=Save-And-Read $w $world
        $state=@($placed.shared_cubes | Where-Object {$_ -is [array]})
        if ($placed.version -ne 7 -or $state.Count -ne 1 -or
            ($state[0][0] -join ',') -ne '0,1,2' -or $state[0][1] -ne $cube -or
            (@($placed.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne "$floor;0,1,2") {
            throw 'Expansion RMB did not place the exact selected new identity'
        }
        $backups=@(Get-ChildItem -LiteralPath $dir -Filter $backupGlob)
        if ($backups.Count -ne 1 -or (Get-FileHash $backups[0].FullName).Hash -ne $before) {throw 'v7 migration did not preserve original v6'}
        $bytes=[IO.File]::ReadAllText($world)
        $placedHash=(Get-FileHash $world).Hash
        Close-Game $w $game
        $game=$null
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 1
        $null=Save-And-Read $w $world
        if ((Get-FileHash $world).Hash -ne $placedHash) {throw 'v7 native reopen changed bytes'}
        Send-Key $w 13 0x1c
        Slab-Click $w
        $removed=Save-And-Read $w $world
        if ($removed.version -ne 7 -or $removed.shared_cubes.Count -or
            (@($removed.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne $floor) {
            throw 'Expansion LMB did not restore original geometry with sticky v7'
        }
        Close-Game $w $game
        $game=$null
        $bad=$bytes.Replace('"version":7','"version":6')
        if ($bad -eq $bytes) {throw 'Expected compact v7 writer output'}
        [IO.File]::WriteAllText($world,$bad)
        $badHash=(Get-FileHash $world).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        $rejected=Get-MarkerCount 'Atomic creative: world rejected: '
        Select-World $w 1
        Wait-UpdateLog "$root/start.log" 'Atomic creative: world rejected: ' ($rejected+1)
        Send-Key $w 116 0x3f
        if ((Get-FileHash $world).Hash -ne $badHash -or (Get-FileHash $backups[0].FullName).Hash -ne $before) {
            throw 'Rejected new identity masquerading as v6 changed bytes or its backup'
        }
        Close-Game $w $game
        $game=$null
        Write-Host 'Native 26.4 Creative expanded page: actual E/page-arrow/click/RMB, v6 untouched until v7 write, LMB/F5/reopen, downgraded v6 rejected and backup protected.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        [IO.File]::WriteAllBytes($world,$original)
        if ((Get-FileHash $world).Hash -ne $originalHash) {throw 'Synthetic world restoration failed'}
        Get-ChildItem -LiteralPath $dir -Filter $backupGlob | Remove-Item -Force
        foreach ($p in $guard.Keys) {
            if ((Get-FileHash $p).Hash -ne $guard[$p]) {throw "Creative expansion modified unrelated fixture $p"}
        }
    }
}
