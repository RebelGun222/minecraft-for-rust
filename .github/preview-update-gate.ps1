# Native preview GUI test helper. The product still only contacts its fixed
# production feed. No response substitution, URL override or credentials.
param([switch]$DrySelfTest)

function Get-PreviewUpdateEvents([string]$Path) {
    # Only complete lines count; a concurrent stderr writer may be halfway
    # through its terminal diagnostic when the polling reader samples it.
    $raw = [string](Get-Content -LiteralPath $Path -Raw)
    $lines = $raw -split '\r?\n'
    for ($i=0; $i -lt ($lines.Count-1); $i++) {
        if ($lines[$i] -cmatch '^Atomic update: ') { $lines[$i] }
    }
}
function Resolve-PreviewUpdateOutcome([string[]]$Events, [int]$Offset, [string]$Source) {
    if ($Events.Count -lt $Offset) { throw 'Updater log was truncated' }
    if ($Events.Count -eq $Offset) { return }
    if ($Events[$Offset] -cne "Atomic update: $Source check started") {
        throw "Unexpected updater event at offset ${Offset}: $($Events[$Offset])"
    }
    if ($Events.Count -eq ($Offset + 1)) { return }
    if ($Events.Count -ne ($Offset + 2)) { throw 'Unexpected additional updater event' }
    $terminal = $Events[$Offset+1]
    if ($terminal -ceq 'Atomic update: up-to-date') { return 'up-to-date' }
    # Curl DNS/connect, specific transient HTTP results, timeout,
    # and failed SSL/transport. Not process spawn, oversized response,
    # malformed metadata, invalid payload, selection errors or new release.
    if ($terminal -cmatch '^Atomic update: unavailable \(GitHub request did not complete \(curl exit (5|6|7|28|35|52|55|56)\)\)$') {
        return 'network-unavailable'
    }
    # Permission, unknown/removed repo, bad certificate, size and invalid
    # responses are not transient successes. Do not ignore a generic 403.
    if ($terminal -cmatch '^Atomic update: unavailable \(GitHub request did not complete \(curl exit 22, HTTP (429|500|502|503|504)\)\)$') {
        return 'network-unavailable'
    }
    throw "Unexpected terminal updater event: $terminal"
}
function Wait-PreviewUpdateOutcome([string]$Path, [int]$Offset, [string]$Source) {
    for ($i=0; $i -lt 85; $i++) {
        $events = @(Get-PreviewUpdateEvents $Path)
        $result = Resolve-PreviewUpdateOutcome $events $Offset $Source
        if ($result) { return $result }
        Start-Sleep -Seconds 1
    }
    throw "Missing $Source updater completion at event offset $Offset"
}
function Test-PreviewHomeUpdate($Launcher,$Game,[string]$Path) {
    $startup = Wait-PreviewUpdateOutcome $Path 0 'startup'
    Write-Host "Preview real startup check: $startup"
    $offset = 2
    $manual = $null
    for ($attempt=1; $attempt -le 3; $attempt++) {
        if (@(Get-PreviewUpdateEvents $Path).Count -ne $offset) {throw 'Unexpected updater events before click'}
        $Launcher.Refresh()
        $Game.Refresh()
        if ($Launcher.HasExited -or $Game.HasExited -or !$Launcher.MainWindowHandle -or !$Game.MainWindowHandle) {
            throw 'Launcher or game window closed before manual update check'
        }
        # The real Home button, same client-relative coordinates as before.
        Send-Click $Launcher.MainWindowHandle 530 585 -Move
        $manual = Wait-PreviewUpdateOutcome $Path $offset 'manual'
        $offset += 2
        $Launcher.Refresh()
        $Game.Refresh()
        if ($Launcher.HasExited -or $Game.HasExited -or !$Launcher.MainWindowHandle -or !$Game.MainWindowHandle) {
            throw 'Launcher or game window closed during manual update check'
        }
        Write-Host "Preview real Home manual check $attempt : $manual"
        if ($manual -eq 'up-to-date') { break }
        Start-Sleep -Seconds 2
    }
    if ($manual -eq 'up-to-date') {
        Write-Host 'PASS: real Home click received successful production feed result (current).'
        $summary = 'PASS: Preview native Home click received an actual current-build response.'
    } else {
        Write-Host 'BLOCKED: production feed unavailable across all three actual Home clicks; network error and retry UI path exercised, no online success claimed.'
        $summary = 'BLOCKED: Preview native Home online current-build result unavailable (3 real clicks); deterministic latest gate and local historical activation remain required. This is not online update proof.'
    }
    if ($env:GITHUB_STEP_SUMMARY) { $summary >> $env:GITHUB_STEP_SUMMARY }
}

if ($DrySelfTest) {
    $net='Atomic update: unavailable (GitHub request did not complete (curl exit 28))'
    $start='Atomic update: startup check started'
    $manual='Atomic update: manual check started'
    $current='Atomic update: up-to-date'
    if ((Resolve-PreviewUpdateOutcome @($start,$net) 0 startup) -cne 'network-unavailable') {throw 'Network case'}
    if ((Resolve-PreviewUpdateOutcome @($start,$net,$manual,$current) 2 manual) -cne 'up-to-date') {throw 'Recovery case'}
    if (Resolve-PreviewUpdateOutcome @($start,$current,$manual) 2 manual) {throw 'Stale current must not count'}
    if ((Resolve-PreviewUpdateOutcome @($start,$current,$manual,$net,$manual,$net,$manual,$net) 6 manual) -cne 'network-unavailable') {throw 'Repeat error case'}
    if ((Resolve-PreviewUpdateOutcome @($start,'Atomic update: unavailable (GitHub request did not complete (curl exit 22, HTTP 429))') 0 startup) -cne 'network-unavailable') {throw 'Rate limit case'}
    foreach ($bad in @(
        @($start,$current,$manual,'Atomic update: unavailable (GitHub request did not complete (curl exit 22, HTTP 404))'),
        @($start,$current,$manual,'Atomic update: unavailable (GitHub request did not complete (curl exit 22, HTTP 403))'),
        @($start,$current,$manual,'Atomic update: unavailable (GitHub request did not complete (curl exit 60))'),
        @($start,$current,$current),
        @($start,$current,$manual,'Atomic update: unavailable (malformed JSON)'),
        @($start,$current,$manual,'Atomic update: unavailable (GitHub response exceeded size limit)'),
        @($start,$current,$manual,'Atomic update: unavailable (GitHub request did not complete (curl exit 63))'),
        @($start,$current,$manual,'Atomic update: unavailable (Could not verify or download offered build: GitHub request did not complete (curl exit 28))'),
        @($start,$current,$manual,'Atomic update: available 99'),
        @($start,$current,$manual,$current,$manual)
    )) {
        $rejected=$false
        try { $null=Resolve-PreviewUpdateOutcome $bad 2 manual } catch {$rejected=$true}
        if (!$rejected) {throw "Accepted bad event sequence: $($bad -join '; ')"}
    }
    Write-Host 'PASS: deterministic native updater event classifier; no network or native GUI was exercised by this self-test.'
}
