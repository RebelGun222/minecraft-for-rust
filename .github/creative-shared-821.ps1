# Dot-source beside the verified native 820/821 helpers; never execute on a
# real saved world. Use only a runner-isolated $root/$world/$profile.
# ChooseAndClose is the actual palette click (and dismiss if it remains open),
# not inventory injection. Bind it to the final modal pixel layout.
function Select-CreativeFirstCube821([IntPtr]$Window) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No Creative client rectangle'}
    $s=[Math]::Min(2.0,[Math]::Min($rect.Right/416.0,$rect.Bottom/464.0))
    if ($s -le 0.0) {throw 'Creative client had no drawable space'}
    $x=($rect.Right-384.0*$s)/2.0
    $y=($rect.Bottom-432.0*$s)/2.0
    $marker='Atomic creative: selected atomic:black_concrete in slot 5'
    $n=Get-MarkerCount $marker
    Send-Click $Window ([int][Math]::Round($x+59.0*$s)) ([int][Math]::Round($y+87.0*$s)) -Move
    Wait-UpdateLog "$root/start.log" $marker ($n+1)
    Send-Key $Window 69 0x12 # E closes and restores previous capture
}

function Test-CreativeShared821 {
    param(
        [Parameter(Mandatory)]$Launcher,
        [scriptblock]$ChooseAndClose={param($h) Select-CreativeFirstCube821 $h},
        [string]$PaletteOpenMarker='Atomic creative: palette open (ru / bundled UI font)',
        [string]$PoseMarker='Atomic creative: saved feet ',
        [string]$RejectMarker='Atomic creative: world rejected: ',
        [string]$CubeKey='atomic:black_concrete',
        [string]$CellField='shared_cubes',
        [string]$BackupGlob='default.pre-shared-v6*.json',
        [switch]$Quick,
        [scriptblock]$CheckWorldPixels
    )
    if (!(Test-Path $root -PathType Container) -or
        !(Test-Path $world -PathType Leaf) -or
        !([IO.Path]::GetFullPath($world).StartsWith(
            [IO.Path]::GetFullPath($root).TrimEnd('\')+'\',
            [StringComparison]::OrdinalIgnoreCase))) {
        throw 'Creative smoke requires a dedicated synthetic Windows runner root'
    }
    $dir=Split-Path $world
    $backupBefore=@(Get-ChildItem -LiteralPath $dir -Filter $BackupGlob)
    if ($backupBefore.Count -ne 0) {throw 'Expected zero prior shared-cube backups in test fixture'}
    [byte[]]$original=[IO.File]::ReadAllBytes($world)
    $originalHash=(Get-FileHash $world).Hash
    $other=@($profile)
    $other+=@('survival.json','mine-practice.json','crate-practice.json','slab-practice.json','stairs-practice.json' |
        ForEach-Object {Join-Path $dir $_})
    $other+=@(Get-ChildItem -LiteralPath $dir -File |
        Where-Object {$_.Extension -eq '.json' -and $_.FullName -ne $world} |
        ForEach-Object {$_.FullName})
    $protect=@{}
    foreach ($p in $other) {$protect[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    $game=$null
    try {
        $legacy='{"version":1,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]}'
        [IO.File]::WriteAllText($world,$legacy)
        $before=(Get-FileHash $world).Hash
        $expectedFloor='0,0,1;0,0,2;0,0,3;0,0,4;0,0,5'
        $targetCell='0,1,2'

        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 1
        if ((Get-FileHash $world).Hash -ne $before) {throw 'Creative mutated the v1 file on entry'}
        Send-Key $w 13 0x1c # actual capture from newly opened Creative
        $opened=Get-MarkerCount $PaletteOpenMarker
        Send-Key $w 69 0x12 # E opens palette while captured
        Wait-UpdateLog "$root/start.log" $PaletteOpenMarker ($opened+1)
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-creative-palette' -RequireCreativeText}
        Slab-Click $w -Right # inside modal; must not place legacy slot 1 behind it
        & $ChooseAndClose $w
        $picked=Save-And-Read $w $world
        if ($picked.version -ne 1 -or (Get-FileHash $world).Hash -ne $before -or
            @(Get-ChildItem -LiteralPath $dir -Filter $BackupGlob).Count) {
            throw 'Palette click/dismiss altered the world or produced a premature backup'
        }

        # Force selection of the formerly empty slot 5. This proves the
        # palette really stored the chosen cube there (not only a label).
        Send-Key $w 53 0x06
        Slab-Click $w -Right
        $placed=Save-And-Read $w $world
        $placedBytes=[IO.File]::ReadAllText($world)
        $placedDigest=(Get-FileHash $world).Hash
        $state=@($placed.$CellField | Where-Object {$_ -is [array]})
        $blocks=@($placed.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
        if ($placed.version -ne 6 -or $state.Count -ne 1 -or
            ($state[0][0] -join ',') -ne $targetCell -or $state[0][1] -ne $CubeKey -or
            ($blocks -join ';') -ne "$expectedFloor;$targetCell" -or $placed.materials.Count) {
            throw 'Actual RMB did not place exactly the chosen shared cube in its own state row'
        }
        $backups=@(Get-ChildItem -LiteralPath $dir -Filter $BackupGlob)
        if ($backups.Count -ne 1 -or (Get-FileHash $backups[0].FullName).Hash -ne $before) {
            throw 'Migration did not create exactly one original v1 rollback'
        }
        if (!$Quick -and $CheckWorldPixels) { & $CheckWorldPixels $w }

        Hold-Key $w 87 0x11 850
        $moves=Get-MarkerCount $PoseMarker
        $null=Save-And-Read $w $world
        Wait-UpdateLog "$root/start.log" $PoseMarker ($moves+1)
        $pattern=[regex]::Escape($PoseMarker)+'\s*(-?\d+\.\d+),(-?\d+\.\d+),(-?\d+\.\d+)'
        $last=([regex]::Matches([string](Get-Content -Raw "$root/start.log"),$pattern))[-1]
        if (!$last -or !$last.Success) {throw 'No actual player-pose sample from current F5'}
        $z=[double]::Parse($last.Groups[3].Value,[Globalization.CultureInfo]::InvariantCulture)
        if ([Math]::Abs($z-3.3) -gt .045) {throw "Shared cube did not stop real W at 3.3: Z=$z"}
        if ((Get-FileHash $world).Hash -ne $placedDigest) {throw 'Walking changed saved world geometry'}
        $oldPid=$game.Id
        Close-Game $w $game
        $game=$null

        $game=Start-Client $Launcher
        if ($game.Id -eq $oldPid) {throw 'Creative did not reopen in a new process'}
        $w=$game.MainWindowHandle
        Select-World $w 1
        if ((Get-FileHash $world).Hash -ne $placedDigest) {throw 'Load changed the successful v6 save before input'}
        $null=Save-And-Read $w $world
        if ((Get-FileHash $world).Hash -ne $placedDigest) {throw 'Reopened v6 did not round-trip exact bytes'}
        Send-Key $w 13 0x1c
        Slab-Click $w # actual Creative LMB breaks first target
        $ret=Get-MarkerCount 'Atomic client menu: returned'
        Send-Key $w 27 0x01 # release grab
        Send-Key $w 27 0x01 # pause / return
        Send-Key $w 13 0x1c # Save and return
        Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($ret+1)
        $removed=Get-Content -Raw $world | ConvertFrom-Json
        $coords=@($removed.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
        if ($removed.version -ne 6 -or $removed.$CellField.Count -or ($coords -join ';') -ne $expectedFloor) {
            throw 'Creative break did not remove exactly the new shared cube'
        }
        Close-Game $w $game
        $game=$null

        $afterBreak=(Get-FileHash $world).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 1
        $null=Save-And-Read $w $world
        if ((Get-FileHash $world).Hash -ne $afterBreak) {
            throw 'The empty but sticky shared v6 save did not reopen unchanged'
        }
        Close-Game $w $game
        $game=$null

        # Give the real reader an unknown key while preserving the original
        # fixture and the genuine legacy rollback; F5 must not rewrite either.
        $bad=$placedBytes.Replace('"'+$CubeKey+'"','"atomic:unknown_smoke_cube"')
        if ($bad -eq $placedBytes) {throw 'Could not construct isolated unknown-ID fixture'}
        [IO.File]::WriteAllText($world,$bad)
        $invalidDigest=(Get-FileHash $world).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        $errors=Get-MarkerCount $RejectMarker
        Select-World $w 1
        Wait-UpdateLog "$root/start.log" $RejectMarker ($errors+1)
        Send-Key $w 116 0x3f
        if ((Get-FileHash $world).Hash -ne $invalidDigest -or
            @(Get-ChildItem -LiteralPath $dir -Filter $BackupGlob).Count -ne 1 -or
            (Get-FileHash $backups[0].FullName).Hash -ne $before) {
            throw 'Unknown actual input changed the rejected bytes or previous rollback'
        }
        Close-Game $w $game
        $game=$null
        Write-Host 'Native 821 Creative: real E/choice/slot 5/RMB, physical W stop, F5 exact v6 reopen, LMB through pause-save, legacy v1 rollback, and real unknown-state read refused unchanged.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        [IO.File]::WriteAllBytes($world,$original)
        if ((Get-FileHash $world).Hash -ne $originalHash) {throw 'Synthetic Creative world restoration failed'}
        Get-ChildItem -LiteralPath $dir -Filter $BackupGlob | Remove-Item -Force
        foreach ($p in $protect.Keys) {
            $now=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($now -ne $protect[$p]) {throw "Creative smoke touched unrelated fixture $p"}
        }
    }
}
