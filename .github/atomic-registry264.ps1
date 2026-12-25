# Runs in the disposable Windows integration profile inside live.ps1.
function Test-Registry264Craft($Launcher) {
    $dir=Split-Path $world
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-registry-v8.json'
    if (Test-Path -LiteralPath $backup) {throw 'Expected isolated registry test profile'}
    $existed=Test-Path -LiteralPath $save -PathType Leaf
    $original=if ($existed){[IO.File]::ReadAllBytes($save)} else {$null}
    $game=$null
    try {
        $fixture='{"version":1,"world":{"version":1,"blocks":[[0,0,3],[0,0,4],[0,0,5]]},"slots":[{"item":"atomic:planks","count":2,"wear":0},null,null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$fixture)
        $before=(Get-FileHash $save).Hash
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2
        $m='Atomic survival inventory: Hands';$n=Get-MarkerCount $m
        Send-Key $w 69 0x12; Wait-UpdateLog "$root/start.log" $m ($n+1)
        Normal-InventoryClick $w 41 216                 # pick up both planks
        Normal-InventoryClick $w 131 42 -Right          # exactly one into the hand grid
        Normal-InventoryClick $w 41 216                 # give the other plank back
        $m='Atomic survival craft: oak_button x1';$n=Get-MarkerCount $m
        Normal-InventoryClick $w 222 67                 # take the newly supported output
        Wait-UpdateLog "$root/start.log" $m ($n+1)
        Normal-InventoryClick $w 70 216                 # second hotbar slot
        Send-Key $w 69 0x12
        $s=Save-And-Read $w $save
        Assert-Count $s 'minecraft:oak_button' 1;Assert-Count $s 'atomic:planks' 1
        if($s.version -ne 8 -or (Get-FileHash $backup).Hash -ne $before) {throw 'Registry migration lost original bytes'}
        Close-Game $w $game; $game=$null
        $game=Start-Client $Launcher; $w=$game.MainWindowHandle
        Select-World $w 2; $s=Save-And-Read $w $save
        Assert-Count $s 'minecraft:oak_button' 1;Assert-Count $s 'atomic:planks' 1
        Close-Game $w $game; $game=$null
        Write-Host 'Native 26.4 recipe: actual Play/Hands grid clicks produced oak_button, spent exactly one plank, preserved the original v1 bytes and reopened the same v8 world.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force}
        if ($existed){[IO.File]::WriteAllBytes($save,$original)} elseif (Test-Path -LiteralPath $save) {Remove-Item -LiteralPath $save}
        if (Test-Path -LiteralPath $backup) {Remove-Item -LiteralPath $backup}
    }
}
