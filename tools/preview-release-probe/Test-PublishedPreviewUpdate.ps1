# Standalone post-publication probe. No repository write, release creation,
# upload, credentials, proxy/host override, updater-store seed or staged DLLs.
param(
    [string]$Tag,
    [string]$ExpectedSha256,
    [long]$ExpectedSize,
    [string]$HistoricalExe,
    [string]$MesaArchive,
    [ValidateRange(1,168)][int]$MaxAgeHours=24,
    [ValidateRange(60,300)][int]$TimeoutSeconds=150,
    [switch]$ApprovedForPublishedTest,
    [switch]$DrySelfTest
)
$ErrorActionPreference='Stop'
$prefix='atomic-integration-26.4-win-'
$repo='https://github.com/RebelGun222/minecraft-for-rust'
$api='https://api.github.com/repos/RebelGun222/minecraft-for-rust'
$asset='Atomic-26.4-Preview.exe'
$baseHash='e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef'
$baseSize=6068224
$baseBuild=5
$procName='Atomic-26.4-Preview'

function Get-CanonicalBuild($value) {
    if ($value -isnot [string] -or !$value.StartsWith($prefix,[StringComparison]::Ordinal)) {return $null}
    $s=$value.Substring($prefix.Length)
    if ($s -cnotmatch '^[1-9][0-9]*$') {return $null}
    [uint64]$n=0
    if (![uint64]::TryParse($s,[ref]$n) -or $n -eq 0 -or $n.ToString() -cne $s) {return $null}
    return $n
}
function Is-JsonUnsignedInteger($value) {
    return (($value -is [long] -or $value -is [int] -or $value -is [uint64] -or $value -is [uint32]) -and $value -ge 0)
}
function Get-Offer($rows) {
    # Mirror historical #5 offer() admission on the exact anonymous first
    # page. The updater, not this script, still performs the actual download.
    if ($rows -isnot [System.Array] -or $rows.Count -gt 30) {throw 'Invalid production release-list shape'}
    $best=$null
    $seen=[Collections.Generic.HashSet[uint64]]::new()
    foreach ($r in $rows) {
        if ($r.draft -isnot [bool] -or $r.draft -or $r.prerelease -isnot [bool] -or !$r.prerelease) {continue}
        $b=Get-CanonicalBuild $r.tag_name
        if ($null -eq $b -or $b -le $baseBuild -or $r.assets -isnot [System.Array]) {continue}
        $matching=@($r.assets | Where-Object {$_.name -is [string] -and $_.name -ceq $asset})
        if ($matching.Count -ne 1) {continue}
        $a=$matching[0]
        if ($a.state -cne 'uploaded' -or $a.digest -isnot [string] -or $a.digest -cnotmatch '^sha256:[0-9a-f]{64}$' -or
            !(Is-JsonUnsignedInteger $a.size) -or $a.size -lt 512 -or $a.size -gt 32MB) {continue}
        $url="$repo/releases/download/$prefix$b/$asset"
        if ($a.browser_download_url -cne $url) {continue}
        if (!$seen.Add($b)) {throw 'Duplicate admissible preview build tag'}
        if ($null -eq $best -or $b -gt $best.Build) {
            $best=[pscustomobject]@{Build=$b;Tag=$r.tag_name;Hash=$a.digest.Substring(7);Size=[long]$a.size;Release=$r;Asset=$a}
        }
    }
    return $best
}
function New-DryRow([uint64]$Number,[bool]$Preview=$true,[bool]$Draft=$false,[string]$Hash=('a'*64),[long]$Size=512) {
    return [pscustomobject]@{tag_name="$prefix$Number";draft=$Draft;prerelease=$Preview;assets=@(
        [pscustomobject]@{name=$asset;state='uploaded';digest="sha256:$Hash";size=$Size;browser_download_url="$repo/releases/download/$prefix$Number/$asset"}
    )}
}
function Test-DryContract {
    $old=New-DryRow 5
    $six=New-DryRow 6
    $eight=New-DryRow 8
    $stable=New-DryRow 20 $false
    $draft=New-DryRow 21 $true $true
    $badUrl=New-DryRow 22; $badUrl.assets[0].browser_download_url='https://example.invalid/Atomic.exe'
    $badDigest=New-DryRow 23 $true $false 'A'
    $wrongName=New-DryRow 24; $wrongName.assets[0].name='atomic-26.4-preview.exe'
    $wrongChannel=New-DryRow 25; $wrongChannel.tag_name='atomic-standalone-win-25'
    $dupAsset=New-DryRow 26; $dupAsset.assets=@($dupAsset.assets[0],$dupAsset.assets[0])
    $badSize=New-DryRow 27; $badSize.assets[0].size='512'
    $badTag=New-DryRow 28; $badTag.tag_name=$prefix+'028'
    $badState=New-DryRow 29; $badState.assets[0].state='new'
    if ($null -ne (Get-Offer @($old))) {throw 'Old build admitted'}
    $filtered=Get-Offer @($old,$six,$eight,$stable,$draft,$badUrl,$badDigest,$wrongName,$wrongChannel,$dupAsset,$badSize,$badTag,$badState)
    if ($filtered.Build -ne 8 -or $filtered.Hash -ne ('a'*64)) {throw 'Wrong ranked offer'}
    if ((Get-Offer @($six)).Build -ne 6) {throw 'Explicit target not admitted'}
    $rejected=$false
    try {$null=Get-Offer @($six,$six)} catch {$rejected=$true}
    if (!$rejected) {throw 'Duplicate build not refused'}
    $rejected=$false
    try {$null=Get-Offer @(1..31 | ForEach-Object {$old})} catch {$rejected=$true}
    if (!$rejected) {throw 'Oversized release list not refused'}
    $rejected=$false
    try {$null=Get-Offer $six} catch {$rejected=$true}
    if (!$rejected) {throw 'Non-array feed not refused'}
    if ($null -ne (Get-CanonicalBuild ($prefix+'18446744073709551616'))) {throw 'Overflow tag admitted'}
    Write-Host 'DRY_SELF_TEST PASS: exact #5 offer filter, ranking, superseding build, duplicates, malformed feed/asset and canonical tags; no network or native GUI used.'
}
if ($DrySelfTest) {Test-DryContract; exit 0}
if (!$ApprovedForPublishedTest) {throw 'Not run: explicit post-publication approval flag is required'}
if (!$IsWindows -or !$env:SystemRoot) {throw 'Windows PowerShell 7+ is required for native verification'}
$n=Get-CanonicalBuild $Tag
if ($null -eq $n -or $n -le $baseBuild -or $ExpectedSha256 -cnotmatch '^[0-9a-fA-F]{64}$' -or
    $ExpectedSize -lt 512 -or $ExpectedSize -gt 32MB -or !$HistoricalExe) {throw 'Provide exact dedicated preview tag N>5, CI SHA-256, byte size and historical EXE'}
$ExpectedSha256=$ExpectedSha256.ToLowerInvariant()
function Digest([string]$p) {return (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
$HistoricalExe=(Resolve-Path -LiteralPath $HistoricalExe).Path
if ((Get-Item -LiteralPath $HistoricalExe).Length -ne $baseSize -or (Digest $HistoricalExe) -ne $baseHash -or $ExpectedSha256 -eq $baseHash) {
    throw 'The previously distributed #5 executable is not the expected exact file'
}
$temp=if ($env:RUNNER_TEMP) {$env:RUNNER_TEMP} else {[IO.Path]::GetTempPath()}
$root=Join-Path ([IO.Path]::GetFullPath($temp)) ('atomic-published-probe-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root)|Out-Null
$starter=Join-Path $root $asset
$store=Join-Path $root '.atomic-integration-26.4-updates'
$stage=Join-Path $store "$n-$ExpectedSha256"
$expectedExe=Join-Path $stage $asset
$selection=Join-Path $store 'selection.json'
$log=Join-Path $root 'native.log'
$result=[ordered]@{status='RUNNING';detail='';tag=$Tag;build=$n;expected_sha256=$ExpectedSha256;expected_size=$ExpectedSize;baseline_sha256=$baseHash;utc_start=[DateTimeOffset]::UtcNow.ToString('o');fixture=$root}
$saved=@{}
foreach ($key in @('APPDATA','LOCALAPPDATA','ATOMIC_READY_TOKEN','GALLIUM_DRIVER','LIBGL_ALWAYS_SOFTWARE')) {
    $saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
function End-Probe([string]$Status,[string]$Detail) {
    $script:result.status=$Status
    $script:result.detail=$Detail
    throw "Probe ended: $Status"
}
function Get-RemoteJson([string]$Url,[string]$OutputName) {
    $curl=Join-Path $env:SystemRoot 'System32/curl.exe'
    $out=Join-Path $root $OutputName
    # Same read-only anonymous endpoint/protocol/curl flags as #5. No -H
    # authorization, proxy override, --resolve, --connect-to or fabricated data.
    $status=& $curl -q --fail --silent --show-error --location --max-redirs 3 --proto '=https' --proto-redir '=https' --connect-timeout 5 --max-time 12 --max-filesize 524288 --user-agent 'Atomic-Update/1' --output $out --write-out '%{http_code}' -- $Url
    $code=$LASTEXITCODE
    if ($code -eq 22 -and "$status" -eq '404') {return [pscustomobject]@{Http=404;Body=$null}}
    if ($code -ne 0 -or "$status" -ne '200' -or !(Test-Path -LiteralPath $out -PathType Leaf) -or (Get-Item -LiteralPath $out).Length -gt 524288) {
        End-Probe 'BLOCKED_REMOTE_UNAVAILABLE' "Anonymous HTTPS metadata request failed (curl $code, HTTP $status)"
    }
    $body=Get-Content -LiteralPath $out -Raw | ConvertFrom-Json -NoEnumerate
    return [pscustomobject]@{Http=200;Body=$body}
}
function Canary([string]$p,[string]$value) {
    [IO.Directory]::CreateDirectory((Split-Path $p -Parent))|Out-Null
    [IO.File]::WriteAllText($p,$value)
}
function Snapshot-Guard {
    $rows=foreach($dir in $guardDirs) {
        Get-ChildItem -LiteralPath $dir -Force -Recurse | ForEach-Object {
            $e=$_
            $preview=$false
            foreach($allowed in $previewDirs) {
                if ($e.FullName -eq $allowed -or $e.FullName.StartsWith("$allowed\",[StringComparison]::OrdinalIgnoreCase)) {$preview=$true}
            }
            if (!$preview) {
                $rel=$e.FullName.Substring($root.Length)
                if ($e.PSIsContainer) {"$rel directory"}else{"$rel $(Digest $e.FullName)"}
            }
        }
    }
    return (($rows|Sort-Object)-join "`n")
}
function Check-Selection([switch]$Required) {
    if (!(Test-Path -LiteralPath $selection -PathType Leaf)) {
        if ($Required) {End-Probe 'FAIL_SELECTION' 'Production updater did not write its selection metadata'}
        return $null
    }
    try {$sel=Get-Content -LiteralPath $selection -Raw|ConvertFrom-Json} catch {
        if ($Required) {End-Probe 'FAIL_SELECTION' 'Selection metadata could not be decoded'}
        return $null
    }
    if ($sel.active -and (Is-JsonUnsignedInteger $sel.active.build) -and $sel.active.build -gt $n) {
        $script:result.observed_build=$sel.active.build
        End-Probe 'SUPERSEDED_DURING_TEST' 'A newer build was selected by the real updater; nothing will be removed remotely'
    }
    if ($Required -and ($null -eq $sel.active -or $sel.active.build -ne $n -or
        $sel.active.sha256 -cne $ExpectedSha256 -or $sel.active.size -ne $ExpectedSize)) {
        End-Probe 'FAIL_SELECTION' 'The selected build does not match the requested CI candidate'
    }
    return $sel
}
function Marker-Count([string]$Marker) {
    if (!(Test-Path -LiteralPath $log)) {return 0}
    return [regex]::Matches([string](Get-Content -LiteralPath $log -Raw),[regex]::Escape($Marker)).Count
}
function Wait-Log([string]$Marker,[int]$Count=1) {
    for ($i=0;$i -lt 30;$i++) {
        $null=Check-Selection
        if ((Marker-Count $Marker) -ge $Count) {return}
        Start-Sleep 1
    }
    End-Probe 'FAIL_NATIVE_LOG' "Missing production marker: $Marker"
}
function Find-Window([string]$Path,[string]$Title) {
    $p=@(Get-Process -Name $procName -ErrorAction SilentlyContinue|Where-Object {
        $_.Path -eq $Path -and $_.MainWindowTitle -eq $Title -and $_.MainWindowHandle -ne 0
    })
    if ($p.Count -gt 1) {End-Probe 'FAIL_NATIVE_WINDOW' "Multiple native windows matching $Title"}
    if ($p.Count -eq 1) {return $p[0]}
    return $null
}
function Wait-Window([string]$Path,[string]$Title) {
    for ($i=0;$i -lt 80;$i++) {
        $null=Check-Selection
        $p=Find-Window $Path $Title
        if ($p) {return $p}
        Start-Sleep 1
    }
    End-Probe 'FAIL_NATIVE_WINDOW' "Missing native window: $Title"
}
function Post-Native([IntPtr]$w,[uint32]$m,[long]$a,[long]$b) {
    if (![AtomicPublishedProbeInput]::PostMessageW($w,$m,[IntPtr]::new($a),[IntPtr]::new($b))) {
        End-Probe 'FAIL_NATIVE_INPUT' "Native input failed: $m"
    }
}
function Click-Native([IntPtr]$w,[int]$x,[int]$y) {
    $xy=($y -shl 16)-bor $x
    Post-Native $w 0x200 0 $xy
    Post-Native $w 0x201 1 $xy
    Start-Sleep -Milliseconds 250
    Post-Native $w 0x202 0 $xy
    Start-Sleep -Milliseconds 250
}
function Close-Native($p) {
    $p.Refresh()
    if ($p.HasExited -or !$p.MainWindowHandle) {End-Probe 'FAIL_NATIVE_WINDOW' 'Native window vanished before close'}
    Post-Native $p.MainWindowHandle 0x10 0 0
    if (!$p.WaitForExit(10000)) {End-Probe 'FAIL_NATIVE_WINDOW' 'Native window did not close normally'}
}
function Check-CandidateBytes {
    $null=Check-Selection -Required
    if (!(Test-Path -LiteralPath $expectedExe -PathType Leaf) -or (Get-Item -LiteralPath $expectedExe).Length -ne $ExpectedSize -or
        (Digest $expectedExe) -ne $ExpectedSha256) {End-Probe 'FAIL_DOWNLOADED_BYTES' 'The production-downloaded executable differs from CI digest/size'}
}
try {
    # First check exact remote tag; no release means no client start, no PASS.
    $direct=Get-RemoteJson "$api/releases/tags/$Tag" 'release.json'
    if ($direct.Http -eq 404) {
        # Still disclose a newer eligible tag if one is visible. The exact
        # requested tag remains untested and blocked, even in that case.
        $result.status='BLOCKED_NOT_PUBLISHED'
        $result.detail='Exact public dedicated release tag is absent (HTTP 404)'
        try {
            $missingFeed=Get-RemoteJson "$api/releases?per_page=30" 'feed-missing-tag.json'
            if ($missingFeed.Http -eq 200) {
                $latest=Get-Offer $missingFeed.Body
                if ($latest) {
                    $result.preflight_best_tag=$latest.Tag
                    if ($latest.Build -gt $n) {$result.detail+="; newer eligible $($latest.Tag) is also visible"}
                }
            }
        } catch {
            $result.detail='Exact public dedicated release tag is absent (HTTP 404); feed comparison unavailable'
        }
        End-Probe 'BLOCKED_NOT_PUBLISHED' $result.detail
    }
    if ($direct.Body.tag_name -cne $Tag -or $direct.Body.draft -isnot [bool] -or $direct.Body.draft -or
        $direct.Body.prerelease -isnot [bool] -or !$direct.Body.prerelease -or !$direct.Body.published_at) {
        End-Probe 'BLOCKED_NOT_PUBLISHED' 'The exact tag is not a published dedicated prerelease'
    }
    $published=[DateTimeOffset]$direct.Body.published_at
    $age=([DateTimeOffset]::UtcNow-$published).TotalHours
    $result.published_utc=$published.ToUniversalTime().ToString('o')
    $result.release_id=$direct.Body.id
    if ($age -lt -0.08334 -or $age -gt $MaxAgeHours) {End-Probe 'BLOCKED_RELEASE_NOT_FRESH' "Publication age outside allowed recent window ($MaxAgeHours h)"}
    $targetOffer=Get-Offer @($direct.Body)
    if ($null -eq $targetOffer) {End-Probe 'BLOCKED_RELEASE_METADATA' 'Exact published tag has no #5-admissible uploaded EXE/digest'}
    if ($targetOffer.Hash -cne $ExpectedSha256 -or $targetOffer.Size -ne $ExpectedSize) {
        End-Probe 'FAIL_REMOTE_ASSET_MISMATCH' 'Remote release digest/byte size differs from the verified CI candidate'
    }
    $feed=Get-RemoteJson "$api/releases?per_page=30" 'feed.json'
    if ($feed.Http -ne 200) {End-Probe 'BLOCKED_REMOTE_UNAVAILABLE' 'Real anonymous release feed is unavailable'}
    $best=Get-Offer $feed.Body
    if ($null -eq $best -or $best.Build -lt $n) {End-Probe 'BLOCKED_NOT_IN_FEED' 'Exact tag is absent from the updater visible first page'}
    $result.preflight_best_tag=$best.Tag
    if ($best.Build -gt $n) {End-Probe 'SUPERSEDED_BEFORE_TEST' 'A newer admissible dedicated tag is already present; #5 would choose it instead'}
    if ($best.Hash -cne $ExpectedSha256 -or $best.Size -ne $ExpectedSize -or $best.Release.id -ne $direct.Body.id) {
        End-Probe 'FAIL_REMOTE_ASSET_MISMATCH' 'Direct release and production feed disagree'
    }
    Write-Host "Remote preflight accepted exact fresh $Tag; beginning real anonymous updater path."

    # The only EXE copied by this harness is the historical #5 starter.
    Copy-Item -LiteralPath $HistoricalExe -Destination $starter
    if ((Digest $starter) -ne $baseHash) {End-Probe 'FAIL_BASELINE' 'Historical starter copy differs'}
    # Optional runner-local Mesa supports #5 only. Never copy a DLL into the
    # production update store (including after download) or override DLL search.
    if ($MesaArchive) {
        $MesaArchive=(Resolve-Path -LiteralPath $MesaArchive).Path
        if ((Digest $MesaArchive) -ne 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08') {
            End-Probe 'FAIL_MESA' 'Unexpected Mesa archive digest'
        }
        & 7z e $MesaArchive "-o$root" 'x64/opengl32.dll' 'x64/libgallium_wgl.dll' 'x64/libglapi.dll' -y
        if ($LASTEXITCODE -or !(Test-Path (Join-Path $root 'opengl32.dll'))) {End-Probe 'FAIL_MESA' 'Mesa extraction failed'}
        $env:GALLIUM_DRIVER='llvmpipe'
        $env:LIBGL_ALWAYS_SOFTWARE='true'
    }
    $env:ATOMIC_READY_TOKEN=$null
    $env:APPDATA=Join-Path $root 'roaming'
    $env:LOCALAPPDATA=Join-Path $root 'local'
    $guardDirs=@($env:APPDATA,$env:LOCALAPPDATA,(Join-Path $root '.atomic-standalone-updates'))
    $previewDirs=@((Join-Path $env:APPDATA 'AtomicIntegration26.4'),(Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4'))
    Canary (Join-Path $env:APPDATA 'Atomic/settings.json') '{"Nickname":"KeepStable"}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/default.json') '{"version":1,"blocks":[[0,0,2]]}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/survival.json') 'stable survival sentinel'
    Canary (Join-Path $env:APPDATA '.minecraft/saves/test/level.dat') 'vanilla roaming sentinel'
    Canary (Join-Path $env:LOCALAPPDATA '.minecraft/saves/test/level.dat') 'vanilla local sentinel'
    Canary (Join-Path $root '.atomic-standalone-updates/selection.json') 'separate stable updater sentinel'
    $previewProfile=Join-Path $previewDirs[0] 'settings.json'
    $world=Join-Path $previewDirs[1] 'standalone/worlds/default.json'
    $resources=Join-Path $previewDirs[1] 'standalone/resources'
    Canary $previewProfile '{"Nickname":"RemoteProbe","RAM":4096}'
    Canary $world '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
    $before=Snapshot-Guard
    $profileHash=Digest $previewProfile
    $worldHash=Digest $world
    if ((Test-Path -LiteralPath $store) -or (Test-Path -LiteralPath $resources)) {
        End-Probe 'FAIL_FIXTURE' 'Update store/resources must not exist before launch'
    }
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class AtomicPublishedProbeInput {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect rc);
}
'@
    $result.started_utc=[DateTimeOffset]::UtcNow.ToString('o')
    $old=Start-Process $starter -WorkingDirectory $root -RedirectStandardError $log -PassThru
    $result.baseline_pid=$old.Id
    $oldSeen=$false
    $updated=$null
    $deadline=[DateTimeOffset]::UtcNow.AddSeconds($TimeoutSeconds)
    while ([DateTimeOffset]::UtcNow -lt $deadline) {
        $null=Check-Selection
        if (Find-Window $starter 'Atomic Preview 26.4 #5') {$oldSeen=$true}
        $updated=Find-Window $expectedExe "Atomic Preview 26.4 #$n"
        if ($updated) {break}
        if (Test-Path -LiteralPath (Join-Path $store ".failed-$n-$ExpectedSha256")) {
            End-Probe 'FAIL_CANDIDATE_BOOT' 'Real supervisor rejected downloaded candidate or its GUI (no staging workaround attempted)'
        }
        Start-Sleep -Milliseconds 200
    }
    $result.baseline_title_observed=$oldSeen
    if (!$updated) {
        # The feed could have changed since preflight; a second anonymous read
        # distinguishes supersession without changing any remote release.
        $finalFeed=Get-RemoteJson "$api/releases?per_page=30" 'feed-after-timeout.json'
        $latest=Get-Offer $finalFeed.Body
        if ($latest -and $latest.Build -gt $n) {End-Probe 'SUPERSEDED_DURING_TEST' "Feed now offers $($latest.Tag)"}
        End-Probe 'FAIL_NATIVE_UPDATE_TIMEOUT' 'No matching new title appeared through the real online updater'
    }
    if ($updated.Id -eq $old.Id) {End-Probe 'FAIL_NATIVE_WINDOW' 'Candidate must be a new executable process'}
    $result.updated_pid=$updated.Id
    $result.updated_window=$updated.MainWindowTitle
    Wait-Log 'Atomic update: startup check started'
    Wait-Log "Atomic update: available $n"
    if (!$old.WaitForExit(30000) -or $old.ExitCode -ne 0) {End-Probe 'FAIL_BASELINE_EXIT' 'Original #5 did not exit normally after relaunch'}
    Check-CandidateBytes
    # The initial #5 process relaunches the same historical starter as a
    # distinct supervisor. Require ALL root starter processes to finish,
    # because absence of a .ready-* file alone could precede token creation.
    # No ready file is written, read for contents, or deleted by this probe.
    $readyDeadline=[DateTimeOffset]::UtcNow.AddSeconds(35)
    do {
        $null=Check-Selection -Required
        $supervisors=@(Get-Process -Name $procName -ErrorAction SilentlyContinue|Where-Object {$_.Path -eq $starter})
        $markers=@(Get-ChildItem -LiteralPath $store -Force -Filter '.ready-*')
        if (!$supervisors.Count -and !$markers.Count) {break}
        Start-Sleep -Milliseconds 100
    } while ([DateTimeOffset]::UtcNow -lt $readyDeadline)
    $updated.Refresh()
    if ($supervisors.Count -or $markers.Count -or $updated.HasExited -or
        (Test-Path -LiteralPath (Join-Path $store ".failed-$n-$ExpectedSha256"))) {
        End-Probe 'FAIL_CANDIDATE_READINESS' 'Supervisor did not finish accepting the actual live candidate title'
    }
    Check-CandidateBytes

    $updated.Refresh()
    $w=$updated.MainWindowHandle
    $rect=[AtomicPublishedProbeInput+Rect]::new()
    if ($updated.HasExited -or !$w -or ![AtomicPublishedProbeInput]::GetClientRect($w,[ref]$rect) -or $rect.Right -lt 400 -or $rect.Bottom -lt 338) {
        End-Probe 'FAIL_NATIVE_WINDOW' 'Updated launcher has no usable Play control'
    }
    $titleBefore=Marker-Count 'Atomic client menu screen: Title'
    $soloBefore=Marker-Count 'Atomic client menu screen: Solo'
    Start-Sleep -Milliseconds 500
    Click-Native $w 314 337 # actual visible Играть
    $game=Wait-Window $expectedExe 'Atomic Client · Main menu'
    if ($game.Id -eq $updated.Id -or $game.Path -ne $expectedExe) {End-Probe 'FAIL_NATIVE_GAME' 'Play did not launch a distinct candidate client process'}
    Wait-Log 'Atomic client entry: --atomic-menu'
    Wait-Log 'Atomic client menu screen: Title' ($titleBefore+1)
    if (!(Test-Path -LiteralPath $resources -PathType Container)) {End-Probe 'FAIL_PROFILE_REDIRECTION' 'Actual Play did not create its isolated local resource directory'}
    $game.Refresh(); $gw=$game.MainWindowHandle; $gr=[AtomicPublishedProbeInput+Rect]::new()
    if (!$gw -or ![AtomicPublishedProbeInput]::GetClientRect($gw,[ref]$gr)) {End-Probe 'FAIL_NATIVE_GAME' 'No client drawable rectangle'}
    $fit=[Math]::Max(.01,[Math]::Min(($gr.Right-12)/480,($gr.Bottom-12)/340))
    $k=[Math]::Min(1.95,$fit*.865)
    $gx=[int][Math]::Round(($gr.Right-480*$k)/2+$k*240)
    $gy=[int][Math]::Round(($gr.Bottom-340*$k)/2+$k*163)
    Start-Sleep -Milliseconds 500
    Click-Native $gw $gx $gy
    Wait-Log 'Atomic client menu screen: Solo' ($soloBefore+1)
    Post-Native $gw 0x100 27 0x10001
    Start-Sleep -Milliseconds 250
    Post-Native $gw 0x101 27 0xc0010001L
    Wait-Log 'Atomic client menu screen: Title' ($titleBefore+2)
    Close-Native $game
    Close-Native $updated
    Check-CandidateBytes
    if ((Digest $HistoricalExe) -ne $baseHash -or (Digest $starter) -ne $baseHash -or
        (Snapshot-Guard) -cne $before -or (Digest $previewProfile) -ne $profileHash -or (Digest $world) -ne $worldHash) {
        End-Probe 'FAIL_PROFILE_OR_BASELINE_CHANGED' 'Synthetic stable/Minecraft/preview canaries or #5 executable changed'
    }
    $result.downloaded_sha256=Digest $expectedExe
    $result.downloaded_size=(Get-Item -LiteralPath $expectedExe).Length
    $result.downloaded_path=$expectedExe
    $result.client_menu='Title -> Solo -> Title'
    $result.status='PASS'
    $result.detail='Exact public dedicated prerelease selected, actually downloaded by historical Preview #5, launched and played; CI digest and size match'
} catch {
    if ($result.status -eq 'RUNNING') {$result.status='FAIL';$result.detail=$_.Exception.Message}
} finally {
    # Tear down only executables running inside this GUID fixture, not user
    # processes. Keep fixture and unaltered actual download/logs as evidence.
    Get-Process -Name $procName -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and $_.Path.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)
    } | Stop-Process -Force -ErrorAction SilentlyContinue
    foreach($key in $saved.Keys) {[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    $result.utc_end=[DateTimeOffset]::UtcNow.ToString('o')
    $reportPath=Join-Path $root 'result.json'
    $result|ConvertTo-Json -Depth 6|Set-Content -LiteralPath $reportPath -Encoding utf8
    Write-Host "$($result.status): $($result.detail)"
    Write-Host "Report: $reportPath"
}
if ($result.status -eq 'PASS') {exit 0}
if ($result.status.StartsWith('BLOCKED_')) {exit 3}
if ($result.status.StartsWith('SUPERSEDED_')) {exit 4}
exit 1
