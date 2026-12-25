# Dot-source ONLY in live.ps1's isolated runner fixture after closing its game.
# This uses the real launcher, game menu, E palette, visible page arrow, mouse, F5 and LMB.
function Test-CreativeMasonry264($Launcher) {
    if (!(Test-Path $world -PathType Leaf) -or
        !([IO.Path]::GetFullPath($world).StartsWith(
            [IO.Path]::GetFullPath($root).TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase))) {
        throw 'Creative v8 smoke requires a dedicated synthetic Windows runner root'
    }
    $dir=Split-Path $world
    $backupGlob='default.pre-creative-v8*.json'
    if (@(Get-ChildItem -LiteralPath $dir -Filter $backupGlob).Count) {throw 'Expected no prior v8 backup'}
    $original=[IO.File]::ReadAllBytes($world)
    $originalHash=(Get-FileHash $world).Hash
    $guard=@{}
    foreach ($p in @($profile)+@(Get-ChildItem -LiteralPath $dir -File |
        Where-Object {$_.FullName -ne $world} | ForEach-Object {$_.FullName})) {
        $guard[$p]=(Get-FileHash $p).Hash
    }
    $materialRoot=Join-Path (Split-Path $dir) 'resources/assets/atomic/textures/block'
    $ownTile=Join-Path $materialRoot 'andesite.png'
    if (Test-Path -LiteralPath $ownTile) {throw 'Expected no prior synthetic Atomic material override'}
    $ownCreated=$false
    $game=$null
    try {
        # Existing sticky v7 save with no shared cubes left.
        [IO.File]::WriteAllText($world,'{"version":7,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]}')
        $before=(Get-FileHash $world).Hash
        $floor='0,0,1;0,0,2;0,0,3;0,0,4;0,0,5'
        $cube='atomic:andesite'
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        $stock='Atomic GUI texture upload: block/andesite.png 32x32 rgba=3914734019e61115e67cbc03c5942d6990720c8782f4d6d6e97656e867795d4a'
        $textures=Get-MarkerCount $stock
        Select-World $w 1
        Wait-UpdateLog "$root/start.log" $stock ($textures+1)
        if ((Get-FileHash $world).Hash -ne $before) {throw 'Opening legacy v7 modified it'}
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
        Send-Click $w ([int][Math]::Round($x+346.0*$s)) ([int][Math]::Round($y+47.0*$s)) -Move
        $marker="Atomic creative: selected $cube in slot 5"
        $n=Get-MarkerCount $marker
        Send-Click $w ([int][Math]::Round($x+59.0*$s)) ([int][Math]::Round($y+87.0*$s)) -Move
        Wait-UpdateLog "$root/start.log" $marker ($n+1)
        Send-Key $w 69 0x12
        $unchanged=Save-And-Read $w $world
        if ($unchanged.version -ne 7 -or (Get-FileHash $world).Hash -ne $before -or
            @(Get-ChildItem -LiteralPath $dir -Filter $backupGlob).Count) {throw 'Selecting from new page migrated the legacy save prematurely'}
        Send-Key $w 53 0x06
        Slab-Click $w -Right
        $placed=Save-And-Read $w $world
        $state=@($placed.shared_cubes | Where-Object {$_ -is [array]})
        if ($placed.version -ne 8 -or $placed.creative_format -ne "atomic-creative-v8" -or $state.Count -ne 1 -or
            ($state[0][0] -join ',') -ne '0,1,2' -or $state[0][1] -ne $cube -or
            (@($placed.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne "$floor;0,1,2") {
            throw 'Expansion RMB did not place the exact selected new identity'
        }
        $backups=@(Get-ChildItem -LiteralPath $dir -Filter $backupGlob)
        if ($backups.Count -ne 1 -or (Get-FileHash $backups[0].FullName).Hash -ne $before) {throw 'v8 migration did not preserve original v7'}
        $bytes=[IO.File]::ReadAllText($world)
        $placedHash=(Get-FileHash $world).Hash
        # Pass actual files obtained from UI to the genuine historical executable.
        $env:ATOMIC_V8_GUARD_DIR=Join-Path $env:RUNNER_TEMP ('preview5-save-guard-input-'+[guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $env:ATOMIC_V8_GUARD_DIR | Out-Null
        Copy-Item -LiteralPath $world -Destination (Join-Path $env:ATOMIC_V8_GUARD_DIR 'default.json')
        Copy-Item -LiteralPath $backups[0].FullName -Destination (Join-Path $env:ATOMIC_V8_GUARD_DIR 'default.pre-creative-v8.json')
        Close-Game $w $game
        $game=$null
        # Same actual retained andesite, this time explicitly supplied Atomic art.
        # No downloaded pack or original pixels. Test resource changes, not world edits.
        New-Item -ItemType Directory -Force -Path $materialRoot | Out-Null
        Add-Type -AssemblyName System.Drawing
        $bitmap=[Drawing.Bitmap]::new(32,32)
        $paint=[Drawing.Graphics]::FromImage($bitmap)
        try {
            $paint.Clear([Drawing.Color]::FromArgb(255,22,222,239))
            $ownCreated=$true
            $bitmap.Save($ownTile,[Drawing.Imaging.ImageFormat]::Png)
        } finally {$paint.Dispose();$bitmap.Dispose()}
        $ownHash=(Get-FileHash -LiteralPath $ownTile).Hash
        $ownMarker='Atomic GUI texture upload: block/andesite.png 32x32 rgba=df06b45adb4acec4a0bf20be8099a50c9915050eab4709ed148bc8aff016e76c'
        $n=Get-MarkerCount $ownMarker
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 1
        Wait-UpdateLog "$root/start.log" $ownMarker ($n+1)
        Start-Sleep -Milliseconds 750
        Save-ClientScreenshot $w 'Atomic-264-owned-andesite-surface' -RequireSyntheticCube
        if ((Get-FileHash -LiteralPath $ownTile).Hash -ne $ownHash) {throw 'Local authored surface was modified'}
        $null=Save-And-Read $w $world
        if ((Get-FileHash $world).Hash -ne $placedHash) {throw 'v8 native reopen changed bytes'}
        Send-Key $w 13 0x1c
        Slab-Click $w
        $removed=Save-And-Read $w $world
        if ($removed.version -ne 8 -or $removed.creative_format -ne "atomic-creative-v8" -or $removed.shared_cubes.Count -or
            (@($removed.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne $floor) {
            throw 'Expansion LMB did not restore original geometry with sticky v8'
        }
        Close-Game $w $game
        $game=$null
        $bad=$bytes.Replace('"version":8,"creative_format":"atomic-creative-v8"','"version":7')
        if ($bad -eq $bytes) {throw 'Expected compact v8 writer output'}
        [IO.File]::WriteAllText($world,$bad)
        $badHash=(Get-FileHash $world).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        $rejected=Get-MarkerCount 'Atomic creative: world rejected: '
        Select-World $w 1
        Wait-UpdateLog "$root/start.log" 'Atomic creative: world rejected: ' ($rejected+1)
        Send-Key $w 116 0x3f
        if ((Get-FileHash $world).Hash -ne $badHash -or (Get-FileHash $backups[0].FullName).Hash -ne $before) {
            throw 'Rejected new identity masquerading as v7 changed bytes or its backup'
        }
        Close-Game $w $game
        $game=$null
        Write-Host 'Native 26.4 Creative masonry page: actual E/two page arrows/click/RMB, v7 untouched until v8 write, LMB/F5/reopen, downgraded v7 rejected and backup protected.'
    } finally {
        if ($game -and !$game.HasExited) {
            Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue
            if (!$game.WaitForExit(8000)) {throw "Creative cleanup: game retained fixture lock after 8 s"}
        }
        if ($ownCreated -and (Test-Path -LiteralPath $ownTile -PathType Leaf)) {Remove-Item -LiteralPath $ownTile}
        [IO.File]::WriteAllBytes($world,$original)
        if ((Get-FileHash $world).Hash -ne $originalHash) {throw 'Synthetic world restoration failed'}
        Get-ChildItem -LiteralPath $dir -Filter $backupGlob | Remove-Item -Force
        foreach ($p in $guard.Keys) {
            if ((Get-FileHash $p).Hash -ne $guard[$p]) {throw "Creative expansion modified unrelated fixture $p"}
        }
    }
}
