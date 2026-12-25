# Packet 9 native GUI smoke: isolated synthetic prepared stock, NOT a proof of
# obtaining either station/food from the current fresh ordinary starter.
# Import from live.ps1; does not execute automatically or change the harness.
function Test-NormalFastStations264($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-stations-v11.json'
    if (Test-Path -LiteralPath $backup) {throw 'Expected isolated ordinary station test profile'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'))) {
        $protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
    }
    $game=$null
    try {
        $scenarios=@(
            @{ key='minecraft:blast_furnace'; station='blast_furnace'; marker='BlastFurnace'; wrong='minecraft:potato'; input='atomic:raw_iron'; output='atomic:iron_ingot' },
            @{ key='minecraft:smoker'; station='smoker'; marker='Smoker'; wrong='atomic:raw_iron'; input='minecraft:potato'; output='minecraft:baked_potato' }
        )
        foreach($q in $scenarios) {
            # Same default-camera corridor proved in fast_stations_native_corridor...
            # All stock is a plain registered 26.4 vanilla item. No starter grants,
            # custom data, preplaced station, preloaded fuel, or output in the fixture.
            $fixture='{"version":10,"world":{"version":1,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]},"slots":[{"item":"'+$q.key+'","count":1,"wear":0},{"item":"'+$q.wrong+'","count":1,"wear":0},{"item":"'+$q.input+'","count":1,"wear":0},{"item":"atomic:planks","count":1,"wear":0},null,null,null,null,null],"drops":[]}'
            [IO.File]::WriteAllText($save,$fixture)
            $before=(Get-FileHash $save).Hash
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash $save).Hash -ne $before) {throw 'Opening legacy v10 changed bytes'}
            $doc=Get-Content -Raw $save | ConvertFrom-Json
            Choose-Item $w $doc $q.key
            Slab-Click $w -Right
            $placed=Save-And-Read $w $save
            Assert-Count $placed $q.key 0
            if ($placed.version -ne 11 -or $placed.thermal.Count -ne 1 -or
                ($placed.thermal[0][0] -join ',') -ne '0,1,2' -or
                $placed.thermal[0][1].station -ne $q.station -or
                @($placed.world.materials | Where-Object { $_ -and $_[1] -eq $q.station }).Count -ne 1 -or
                !(Test-Path -LiteralPath $backup) -or (Get-FileHash $backup).Hash -ne $before) {
                throw ("Distinct physical station or exact v10 backup missing: "+$q.station)
            }
            $marker='Atomic normal station: '+$q.marker+' opened'
            $n=Get-MarkerCount $marker
            Slab-Click $w -Right
            Wait-UpdateLog "$root/start.log" $marker ($n+1)
            # Wrong input must not transfer: pick actual slot 1, attempt input,
            # then return the real cursor to slot 1. No fuel loaded yet.
            Normal-InventoryClick $w 70 216
            Normal-InventoryClick $w 105 41
            Normal-InventoryClick $w 70 216
            Send-Key $w 69 0x12
            $wrong=Save-And-Read $w $save
            Assert-Count $wrong $q.wrong 1
            if ($wrong.thermal[0][1].input -or $wrong.thermal[0][1].fuel -or $wrong.thermal[0][1].output -or
                $wrong.thermal[0][1].lit -ne 0) {throw ("Wrong "+$q.station+" input transferred or fuel burned")}
            # Correct actual input slot 2 and planks from real slot 3.
            $n=Get-MarkerCount $marker
            Slab-Click $w -Right
            Wait-UpdateLog "$root/start.log" $marker ($n+1)
            Normal-InventoryClick $w 99 216
            Normal-InventoryClick $w 105 41
            Normal-InventoryClick $w 128 216
            Normal-InventoryClick $w 105 93
            Send-Key $w 69 0x12
            $burning=Save-And-Read $w $save
            $f=$burning.thermal[0][1]
            if ($f.station -ne $q.station -or $f.input.count -ne 1 -or $f.fuel -or $f.output -or
                $f.cook -le 0 -or $f.cook -ge 100 -or $f.cook_total -ne 100 -or
                $f.lit -le 0 -or $f.lit_total -ne 150) {
                throw ('Expected partial real fast station: '+($f|ConvertTo-Json -Compress))
            }
            Assert-Count $burning $q.input 0
            Assert-Count $burning 'atomic:planks' 0
            $digest=(Get-FileHash $save).Hash
            Close-Game $w $game; $game=$null
            $m='Atomic normal furnace: produced 1';$produced=Get-MarkerCount $m
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash $save).Hash -ne $digest) {throw 'Reopening fast station changed bytes before action'}
            $n=Get-MarkerCount $marker
            Slab-Click $w -Right
            Wait-UpdateLog "$root/start.log" $marker ($n+1)
            Wait-UpdateLog "$root/start.log" $m ($produced+1)
            if (!$Quick) {Save-ClientScreenshot $w ('Atomic-264-'+$q.station)}
            Normal-InventoryClick $w 215 67 # output
            Normal-InventoryClick $w 41 216 # now-empty former station hotbar slot
            Normal-InventoryClick $w 215 67 # deliberate second extraction; empty
            Send-Key $w 69 0x12
            $done=Save-And-Read $w $save
            Assert-Count $done $q.output 1
            Assert-Count $done $q.wrong 1
            $xp=[long]$done.experience_total
            if ($xp -lt 0 -or $xp -gt 1 -or $done.thermal[0][1].output -or
                $done.thermal[0][1].input -or $done.thermal[0][1].used.Count -ne 0) {
                throw 'Result or fractional real XP not transferred exactly once'
            }
            for($i=0;$i -lt 2;$i++) {
                Close-Game $w $game; $game=$null
                $game=Start-Client $Launcher; $w=$game.MainWindowHandle
                Select-World $w 2
                $n=Get-MarkerCount $marker
                Slab-Click $w -Right
                Wait-UpdateLog "$root/start.log" $marker ($n+1)
                Normal-InventoryClick $w 215 67
                Send-Key $w 69 0x12
                $done=Save-And-Read $w $save
                Assert-Count $done $q.output 1
                if ($done.version -ne 11 -or $done.thermal[0][1].station -ne $q.station -or
                    $done.thermal[0][1].output -or [long]$done.experience_total -ne $xp -or
                    (Get-FileHash $backup).Hash -ne $before) {throw 'Fast station changed identity/result/XP or original backup'}
            }
            Close-Game $w $game; $game=$null
            Write-Host ("Native 26.4 ordinary "+$q.station+": prepared v10 stock, distinct RMB placement/open, wrong input rejection, active fast recipe, partial F5/restart, actual result/XP and two reopens, exact pre-v11 copy.")
            Remove-Item -LiteralPath $backup
        }
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        if ($existed){[IO.File]::WriteAllBytes($save,$original)} elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "Normal station test touched unrelated file $p"}
        }
    }
}
