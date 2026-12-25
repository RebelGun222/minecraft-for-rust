# Dot-source in the controlled native survival replay only. Release LMB on
# the actual gameplay event, never an old guessed wall-clock break duration.
function Hold-ObservedMine264([IntPtr]$Window,[string]$Material,[string]$Cell,[int]$PickupCount) {
    if ($env:ATOMIC_GUI_PROBE -ne '1') {throw 'Observed ordinary mining requires explicit GUI probe telemetry'}
    $event="Atomic GUI ordinary broken: $Material at $Cell"
    $all='Atomic GUI ordinary broken:'
    $pickup="Atomic GUI ordinary pickup: $PickupCount"
    $before=Get-MarkerCount $event; $allBefore=Get-MarkerCount $all
    $pickedBefore=Get-MarkerCount $pickup
    $clock=[Diagnostics.Stopwatch]::StartNew();$seen=$false
    Post-Input $Window 0x201 1 0
    try {
        while ($clock.ElapsedMilliseconds -lt 10000) {
            # Wrong target ends the hold immediately too; no blind retries.
            if ((Get-MarkerCount $all) -gt $allBefore) {
                $seen=(Get-MarkerCount $event) -eq ($before+1)
                break
            }
            Start-Sleep -Milliseconds 10
        }
    } finally {Post-Input $Window 0x202 0 0}
    if (!$seen) {throw "Expected actual break event never observed: $event"}
    # Wait only for genuine pickup, AFTER releasing LMB. A second break under
    # scheduling jitter is hard failure, independently of saved world checks.
    Wait-UpdateLog "$root/start.log" $pickup ($pickedBefore+1)
    if ((Get-MarkerCount $all) -ne ($allBefore+1) -or (Get-MarkerCount $event) -ne ($before+1)) {throw 'Observed mine broke a collateral block'}
}
