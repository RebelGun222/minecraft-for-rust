# Synthetic self-test only: no game, launcher, CI call, user paths or network.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/atomic-independent-fixture264.ps1"
function Assert-True($ok,[string]$message){if (!$ok){throw $message}}
function Test-GroupCase264([string]$kind) {
    $state=@{Snapshot='profile-clean';Identity='pid-start-window';Healthy=$true;ChildCount=0;Entries=2;Readies=2;Log='entry ready entry ready';LastEntry=12;LastReady=18;Calls=0}
    $observe={param($before,$tracked)
        @{Snapshot=$state.Snapshot;Identity=$state.Identity;Healthy=$state.Healthy;ChildCount=$state.ChildCount;EntryCount=$state.Entries;ReadyCount=$state.Readies;Log=$state.Log;LastEntry=$state.LastEntry;LastReady=$state.LastReady}
    }
    function Complete-Synthetic264($clients) {
        $clients.Add(@{Id=(100+$state.Calls);StartTicks=(200+$state.Calls)})
        $state.LastEntry=$state.Log.Length+1;$state.Log+=' entry';$state.Entries++
        $state.LastReady=$state.Log.Length+1;$state.Log+=' ready';$state.Readies++
    }
    $cases=@(
        @{Name='first';ExpectedClients=1;Action={param($clients)
            $state.Calls++
            Complete-Synthetic264 $clients
            switch ($kind) {
                'contaminated' {$state.Snapshot='profile-dirty'}
                'stale-launcher' {$state.Identity='different-pid-start-window'}
                'leftover-client' {$state.ChildCount=1}
                'stale-ready' {$state.Readies--; $state.LastReady=18}
                'log-replaced' {$state.Log='rewritten entry ready'}
                'untracked-client' {$clients.Clear()}
                'launcher-dead' {$state.Healthy=$false}
                'failed-no-entry' {$state.Entries--; $state.Readies--; $clients.Clear(); $state.Log='entry ready entry ready';$state.LastEntry=12;$state.LastReady=18}
            }
            if ($kind -ne 'positive') {throw 'first injected failure'}
        }},
        @{Name='second';ExpectedClients=1;Action={param($clients)
            $state.Calls++;Complete-Synthetic264 $clients
            if ($kind -eq 'two-recovered-failures') {throw 'second injected failure'}
        }}
    )
    $message=$null
    try {Invoke-VerifiedFixtureGroup264 $cases $observe} catch {$message=$_.Exception.Message}
    switch ($kind) {
        'positive' {Assert-True (!$message -and $state.Calls -eq 2) 'Clean successful cases must complete'}
        'recovered' {Assert-True ($message -like '*first injected failure*' -and $state.Calls -eq 2 -and $message -notlike '*Safety gate:*') 'Recovered case must continue then fail group'}
        'two-recovered-failures' {Assert-True ($message -like '*first injected failure*' -and $message -like '*second injected failure*' -and $state.Calls -eq 2) 'Both independent failures must be reported'}
        default {Assert-True ($state.Calls -eq 1 -and $message -like '*first injected failure*' -and $message -like '*Safety gate:*') "Unsafe recovery must halt: $kind; $message"}
    }
    Write-Host "Synthetic group guard PASS: $kind"
}
foreach($kind in @('positive','recovered','two-recovered-failures','contaminated','stale-launcher','leftover-client','stale-ready','log-replaced','untracked-client','launcher-dead','failed-no-entry')) {Test-GroupCase264 $kind}
# Actual snapshot implementation exercised against generated files only.
$root=Join-Path ([IO.Path]::GetTempPath()) ('atomic-fixture-snapshot-'+[guid]::NewGuid().ToString('N'))
try {
    $data=Join-Path $root 'data';[IO.Directory]::CreateDirectory($data)|Out-Null
    $file=Join-Path $data 'world.json';[IO.File]::WriteAllText($file,'{"world":"synthetic"}')
    $canary=Join-Path $root 'canary.json';[IO.File]::WriteAllText($canary,'{"canary":1}')
    $before=Get-NativeFixtureSnapshot264 $root @($canary)
    $temporary=Join-Path $data 'temporary.json';[IO.File]::WriteAllText($temporary,'temporary');Remove-Item -LiteralPath $temporary
    [IO.Directory]::SetLastWriteTimeUtc($data,[DateTime]::UtcNow.AddDays(-1))
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -ceq $before) 'Legal parent directory mtime churn must not block recovery'
    $stamp=[IO.File]::GetLastWriteTimeUtc($file)
    [IO.File]::SetLastWriteTimeUtc($file,$stamp.AddSeconds(-20))
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -cne $before) 'Same bytes but changed save mtime must fail'
    [IO.File]::SetLastWriteTimeUtc($file,$stamp)
    [IO.File]::WriteAllText($file,'{"world":"modified"}');[IO.File]::SetLastWriteTimeUtc($file,$stamp)
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -cne $before) 'Same timestamp but changed bytes must fail'
    [IO.File]::WriteAllText($file,'{"world":"synthetic"}');[IO.File]::SetLastWriteTimeUtc($file,$stamp)
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -ceq $before) 'Exact restoration must pass'
    [IO.Directory]::CreateDirectory((Join-Path $data 'unexpected'))|Out-Null
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -cne $before) 'Unexpected directory must fail'
    Remove-Item -LiteralPath (Join-Path $data 'unexpected')
    [IO.File]::WriteAllText($canary,'{"canary":2}')
    Assert-True ((Get-NativeFixtureSnapshot264 $root @($canary)) -cne $before) 'Outside-data stable canary mutation must fail'
    Write-Host 'Synthetic real-file snapshot PASS: temporary directory mtime ignored; path/bytes/mtime/canary contamination detected'
} finally {if (Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}}
