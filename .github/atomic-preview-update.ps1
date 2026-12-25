# Windows CI only. Default: activation starting with exact distributed Preview #5; independent switch verifies #12 v13 refusal.
# Run after live.ps1; reuse its verified Mesa archive and saved candidate.
param([string]$Candidate=$env:ATOMIC_TEST_EXE,[string]$ExpectedHash=$env:EXPECTED_HASH,[Parameter(Mandatory)][string]$HistoricalExe,[switch]$Historical12Guard)
$ErrorActionPreference='Stop'
if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -ne 'true') {throw 'Windows GitHub CI required'}
$n=[long]$env:ATOMIC_RELEASE_BUILD
$prior=if ($Historical12Guard) {12} else {5}
if ($n -le $prior) {throw "Candidate must be newer than the distributed Preview #$prior"}
$name='Atomic-26.4-Preview'
$exeName="$name.exe"
$repo=Split-Path $PSScriptRoot -Parent
$target=Join-Path $repo 'rebel-launcher/target/release/Atomic.exe'
$Candidate=(Resolve-Path -LiteralPath $Candidate).Path
function Digest($p) {return (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
if ((Split-Path $Candidate -Leaf) -ne $exeName -or $Candidate -eq $target -or !$ExpectedHash -or (Digest $Candidate) -ne $ExpectedHash.ToLowerInvariant()) {
    throw 'The previously tested separate preview artifact is required'
}
$ExpectedHash=$ExpectedHash.ToLowerInvariant()
$rootPrefix=if ($Historical12Guard) {'atomic-preview12-guard-'} else {'atomic-preview-update-'}
$root=Join-Path $env:RUNNER_TEMP ($rootPrefix+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root) | Out-Null
$starter=Join-Path $root $exeName
$store=Join-Path $root '.atomic-integration-26.4-updates'
$stage=Join-Path $store "$n-$ExpectedHash"
$active=Join-Path $stage $exeName
$selection=Join-Path $store 'selection.json'
$failed=Join-Path $store ".failed-$n-$ExpectedHash"
$saved=@{}
foreach ($key in @('ATOMIC_RELEASE_BUILD','ATOMIC_READY_TOKEN','APPDATA','LOCALAPPDATA','HTTPS_PROXY','ALL_PROXY','NO_PROXY','GALLIUM_DRIVER','LIBGL_ALWAYS_SOFTWARE')) {
    $saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class AtomicPreviewInput {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect rc);
}
'@
function Wait-Window($path,$title) {
    for ($i=0;$i -lt 80;$i++) {
        $p=@(Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object {
            $_.Path -eq $path -and $_.MainWindowTitle -eq $title -and $_.MainWindowHandle -ne 0
        })
        if ($p.Count -gt 1) {throw "Ambiguous $title at $path"}
        if ($p.Count -eq 1) {return $p[0]}
        Start-Sleep 1
    }
    throw "Missing $title at $path"
}
function Post-Native([IntPtr]$w,[uint32]$m,[long]$a,[long]$b) {
    if (![AtomicPreviewInput]::PostMessageW($w,$m,[IntPtr]::new($a),[IntPtr]::new($b))) {throw "Native input failed: $m"}
}
function Wait-Log($path,$marker,[int]$count=1) {
    for ($i=0;$i -lt 30;$i++) {
        if ((Test-Path -LiteralPath $path) -and
            [regex]::Matches([string](Get-Content -LiteralPath $path -Raw),[regex]::Escape($marker)).Count -ge $count) {return}
        Start-Sleep 1
    }
    throw "Missing production marker '$marker' x $count in $path"
}
function Click-Native([IntPtr]$w,[int]$x,[int]$y) {
    $xy=($y -shl 16) -bor $x
    Post-Native $w 0x200 0 $xy
    Post-Native $w 0x201 1 $xy
    Start-Sleep -Milliseconds 250
    Post-Native $w 0x202 0 $xy
    Start-Sleep -Milliseconds 250
}
function Test-Profile([IntPtr]$w) {
    # Persist the existing nickname by the actual Profile → Save button.
    # This proves the roaming read/write uses the synthetic preview path,
    # including the previously seeded nondefault nickname and RAM.
    # No user profile is edited; the synthetic fixture is restored verbatim.
    $original=[IO.File]::ReadAllBytes($previewProfile)
    if ((Digest $previewProfile) -ne $profileHash) {throw 'Unexpected preview profile before GUI save'}
    try {
        $past=[DateTime]::UtcNow.AddDays(-1)
        [IO.File]::SetLastWriteTimeUtc($previewProfile,$past)
        Click-Native $w 90 412 # launcher sidebar Profile
        Click-Native $w 540 290 # profile Save nickname; current name remains
        for ($i=0;$i -lt 30;$i++) {
            if ([IO.File]::GetLastWriteTimeUtc($previewProfile) -gt $past.AddSeconds(1)) {break}
            Start-Sleep -Milliseconds 250
        }
        if ([IO.File]::GetLastWriteTimeUtc($previewProfile) -le $past.AddSeconds(1)) {throw 'GUI did not write the redirected roaming preview profile'}
        $actual=Get-Content -LiteralPath $previewProfile -Raw | ConvertFrom-Json
        if ($actual.Nickname -cne 'PreviewTest' -or $actual.RAM -ne 4096) {throw 'GUI did not preserve the synthetic roaming profile identity'}
        Click-Native $w 90 130 # return Home before Play
    } finally {
        [IO.File]::WriteAllBytes($previewProfile,$original)
    }
}
function Close-Native($p) {
    $p.Refresh()
    if ($p.HasExited -or !$p.MainWindowHandle) {throw 'Native window vanished'}
    Post-Native $p.MainWindowHandle 0x10 0 0
    if (!$p.WaitForExit(10000)) {throw "Native window didn't close: $($p.Id)"}
}
function Test-Play($launcher,$path,$log) {
    # Same visible Home button as live.ps1. Require distinct native game process.
    $launcher.Refresh()
    $w=$launcher.MainWindowHandle
    $rect=[AtomicPreviewInput+Rect]::new()
    if ($launcher.HasExited -or !$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$rect) -or $rect.Right -lt 400 -or $rect.Bottom -lt 338) {throw 'Unusable launcher window'}
    Start-Sleep -Seconds 2
    Test-Profile $w
    if (Test-Path -LiteralPath $previewResources) {throw 'Expected fresh synthetic local resources directory before Play'}
    Click-Native $w 314 337
    $client=Wait-Window $path 'Atomic Client · Main menu'
    if ($client.Id -eq $launcher.Id -or $launcher.HasExited) {throw 'Play did not start a distinct client process'}
    Wait-Log $log 'Atomic client entry: --atomic-menu'
    Wait-Log $log 'Atomic client menu screen: Title'
    if (!(Test-Path -LiteralPath $previewResources -PathType Container)) {throw 'Play did not prepare the redirected local preview directory'}
    # Native menu transform matches live.ps1; click Singleplayer/Solo then use
    # Escape back. The two screen transitions prove a responsive rendered menu.
    $client.Refresh()
    $cw=$client.MainWindowHandle
    $cr=[AtomicPreviewInput+Rect]::new()
    if (!$cw -or ![AtomicPreviewInput]::GetClientRect($cw,[ref]$cr)) {throw 'No client drawable area'}
    $fit=[Math]::Max(.01,[Math]::Min(($cr.Right-12)/480,($cr.Bottom-12)/340))
    $k=[Math]::Min(1.95,$fit*.865)
    $cx=[int][Math]::Round(($cr.Right-480*$k)/2+$k*240)
    $cy=[int][Math]::Round(($cr.Bottom-340*$k)/2+$k*163)
    Start-Sleep -Milliseconds 500
    Click-Native $cw $cx $cy
    Wait-Log $log 'Atomic client menu screen: Solo'
    Post-Native $cw 0x100 27 0x10001
    Start-Sleep -Milliseconds 250
    Post-Native $cw 0x101 27 0xc0010001L
    Wait-Log $log 'Atomic client menu screen: Title' 2
    Close-Native $client
    if ($launcher.HasExited) {throw 'Launcher exited while playing'}
    if (@(Get-ChildItem -LiteralPath $previewResources -Force).Count) {throw 'Unexpected resources in synthetic preview directory'}
    # Remove only the newly created and verified empty fixture directory so
    # each independent Play (#5, N, fallback #5) must prove it again.
    Remove-Item -LiteralPath $previewResources
}
function Open-Starter($log) {
    return Start-Process $starter -WorkingDirectory $root -RedirectStandardError $log -PassThru
}
function Canary($path,$value) {
    [IO.Directory]::CreateDirectory((Split-Path $path -Parent)) | Out-Null
    [IO.File]::WriteAllText($path,$value)
}
function Guard-Snapshot {
    $lines=foreach ($dir in $guardDirs) {
        Get-ChildItem -LiteralPath $dir -Force -Recurse | ForEach-Object {
            $entry=$_
            $preview=$false
            foreach ($path in $previewDirs) {
                if ($entry.FullName -eq $path -or $entry.FullName.StartsWith("$path\",[StringComparison]::OrdinalIgnoreCase)) {$preview=$true}
            }
            if (!$preview) {
                $rel=$entry.FullName.Substring($root.Length)
                if ($entry.PSIsContainer) {"$rel directory"} else {"$rel $(Digest $entry.FullName)"}
            }
        }
    }
    return (($lines | Sort-Object) -join "`n")
}
try {
    # Do NOT recompile N-1 from this tree. Start from exactly the file previously
    # given to the tester, verified a second time before any native execution.
    $HistoricalExe=(Resolve-Path -LiteralPath $HistoricalExe).Path
    if ($Historical12Guard) {
        $exactHistory=Join-Path $env:RUNNER_TEMP 'history-12/Atomic-26.4-Preview.exe'
        if ($HistoricalExe -ne [IO.Path]::GetFullPath($exactHistory)) {throw 'Expected pinned Preview #12 under disposable runner history directory'}
        $entry=Get-Item -LiteralPath $HistoricalExe -Force
        if (($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or ($entry.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw 'Historical #12 path may not be a reparse point'}
    }
    $baselineHash=if ($Historical12Guard) {'6635f4a84397c769862c371fbafc777b147afad8aa4756addfe8adcf61fcce57'} else {'e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef'}
    $baselineSize=if ($Historical12Guard) {7800320} else {6068224}
    if ((Split-Path $HistoricalExe -Leaf) -ne $exeName -or (Get-Item -LiteralPath $HistoricalExe).Length -ne $baselineSize -or
        (Digest $HistoricalExe) -ne $baselineHash -or $baselineHash -eq $ExpectedHash) {throw 'Mismatched or nonhistorical prior executable'}
    Copy-Item -LiteralPath $HistoricalExe -Destination $starter
    $starterHash=Digest $starter
    if ($starterHash -ne $baselineHash) {throw 'Historical starter copy was modified'}
    $mesa=Join-Path $env:RUNNER_TEMP 'mesa.7z'
    if ((Digest $mesa) -ne 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08') {throw 'Verified Mesa archive from live.ps1 required'}
    7z e $mesa "-o$root" 'x64/opengl32.dll' 'x64/libgallium_wgl.dll' 'x64/libglapi.dll' -y
    if ($LASTEXITCODE -or !(Test-Path (Join-Path $root 'opengl32.dll'))) {throw 'CI Mesa extraction failed'}
    $env:GALLIUM_DRIVER='llvmpipe'
    $env:LIBGL_ALWAYS_SOFTWARE='true'
    $env:ATOMIC_READY_TOKEN=$null
    $env:HTTPS_PROXY='http://127.0.0.1:1'
    $env:ALL_PROXY=$env:HTTPS_PROXY
    $env:NO_PROXY=''
    $env:APPDATA=Join-Path $root 'roaming'
    $env:LOCALAPPDATA=Join-Path $root 'local'
    $guardDirs=@($env:APPDATA,$env:LOCALAPPDATA,(Join-Path $root '.atomic-standalone-updates'))
    $previewDirs=@((Join-Path $env:APPDATA 'AtomicIntegration26.4'),(Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4'))
    Canary (Join-Path $env:APPDATA 'Atomic/settings.json') '{"Nickname":"KeepStable"}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/default.json') '{"version":1,"blocks":[[0,0,2]]}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/survival.json') 'stable survival sentinel'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/client-options.json') 'stable options sentinel'
    Canary (Join-Path $env:APPDATA '.minecraft/saves/test/level.dat') 'vanilla roaming sentinel'
    Canary (Join-Path $env:LOCALAPPDATA '.minecraft/saves/test/level.dat') 'vanilla local sentinel'
    Canary (Join-Path $root '.atomic-standalone-updates/selection.json') 'stable updater sentinel'
    $before=Guard-Snapshot
    $previewProfile=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
    $previewResources=Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/resources'
    $world=Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/worlds/default.json'
    Canary $previewProfile '{"Nickname":"PreviewTest","RAM":4096}'
    Canary $world '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
    $profileHash=Digest $previewProfile
    $worldHash=Digest $world

    $oldLog=Join-Path $root 'prior.log'
    $old=Open-Starter $oldLog
    $oldWindow=Wait-Window $starter "Atomic Preview 26.4 #$prior"
    if ($old.Id -ne $oldWindow.Id) {throw 'Unexpected prior build window'}
    Wait-Log $oldLog 'Atomic update: unavailable'
    Test-Play $oldWindow $starter $oldLog
    if ($Historical12Guard) {
        # Independent historical save compatibility, not update activation.
        # Never stage candidate metadata, launch it, or fall back from #12.
        if (!$env:ATOMIC_V13_GUARD_DIR) {throw 'Native v13 writer witness was not produced; historical #12 refusal not verified'}
        Wait-Log $oldLog 'Atomic launcher: game process ended; Play ready'
        . "$PSScriptRoot/preview12-survival-v13-guard.ps1"
        Test-Preview12SurvivalV13Guard -Launcher $oldWindow -Root $root -World $world -HistoricalPath $starter -Log $oldLog -V13Fixture (Join-Path $env:ATOMIC_V13_GUARD_DIR 'survival.json') -PreV13Fixture (Join-Path $env:ATOMIC_V13_GUARD_DIR 'survival.pre-v13.json')
        Close-Native $oldWindow
        if ((Digest $HistoricalExe) -ne $baselineHash -or (Digest $starter) -ne $starterHash -or (Digest $Candidate) -ne $ExpectedHash -or (Digest $target) -ne $ExpectedHash) {throw 'Historical starter or candidate bytes changed'}
        if ((Guard-Snapshot) -cne $before -or (Digest $previewProfile) -ne $profileHash -or (Digest $world) -ne $worldHash -or (Test-Path -LiteralPath $selection)) {throw 'Stable or preview canary changed / update selection unexpectedly created'}
        Write-Host 'Independent actual Preview #12 v12/v13 Survival guard completed; no update activation or publication.'
        return
    }
    Close-Native $oldWindow

    # Seed production's exact post-download selection: no simulated network.
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    Copy-Item -LiteralPath $Candidate -Destination $active
    Copy-Item -Path (Join-Path $root '*.dll') -Destination $stage
    $size=(Get-Item -LiteralPath $Candidate).Length
    if ((Digest $active) -ne $ExpectedHash) {throw 'Staged copy hash differs'}
    $record=@{active=@{build=$n;sha256=$ExpectedHash;size=$size};previous=$null}
    [IO.File]::WriteAllText($selection,($record | ConvertTo-Json -Compress))
    $selectionHash=Digest $selection
    $goodLog=Join-Path $root 'positive.log'
    $supervisor=Open-Starter $goodLog
    $updated=Wait-Window $active "Atomic Preview 26.4 #$n"
    if ($updated.Id -eq $supervisor.Id) {throw 'Expected separate supervised candidate'}
    if (!$supervisor.WaitForExit(35000) -or $supervisor.ExitCode -ne 0) {throw 'Supervisor did not accept actual title readiness'}
    if ((Digest $active) -ne $ExpectedHash -or (Digest $selection) -ne $selectionHash -or
        (Test-Path -LiteralPath $failed) -or @(Get-ChildItem -LiteralPath $store -Force -Filter '.ready-*').Count) {
        throw 'Candidate/pointer changed, rejected candidate, or stray ready token'
    }
    Wait-Log $goodLog 'Atomic update: unavailable'
    Test-Play $updated $active $goodLog
    Close-Native $updated
    Write-Host "Positive local activation #$prior -> #${n}: genuine Play navigates the updated client menu; redirected local and roaming profile proved."

    # Same-length corruption; preserve authenticated metadata.
    $bytes=[IO.File]::ReadAllBytes($active)
    $bytes[$bytes.Length-1]=$bytes[$bytes.Length-1] -bxor 1
    [IO.File]::WriteAllBytes($active,$bytes)
    if ((Get-Item -LiteralPath $active).Length -ne $size -or (Digest $active) -eq $ExpectedHash) {throw 'Bad hash fixture invalid'}
    $badLog=Join-Path $root 'bad-hash.log'
    $fallback=Open-Starter $badLog
    $fallbackWindow=Wait-Window $starter "Atomic Preview 26.4 #$prior"
    if ($fallback.Id -ne $fallbackWindow.Id) {throw 'Fallback did not return to starter'}
    Wait-Log $badLog "Update build $n failed: Update SHA-256 did not match GitHub"
    $reverted=Get-Content -LiteralPath $selection -Raw | ConvertFrom-Json
    if ($null -ne $reverted.active -or $null -ne $reverted.previous -or !(Test-Path -LiteralPath $failed -PathType Leaf) -or
        @(Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $active}).Count) {
        throw 'Bad hash not blocked, marked failed and reverted'
    }
    Test-Play $fallbackWindow $starter $badLog
    . "$PSScriptRoot/preview5-save-guard.ps1"
    Test-Preview5SaveGuard -Launcher $fallbackWindow -Root $root -World $world -HistoricalPath $starter -Log $badLog -V8Fixture (Join-Path $env:ATOMIC_V8_GUARD_DIR 'default.json') -V7Fixture (Join-Path $env:ATOMIC_V8_GUARD_DIR 'default.pre-creative-v8.json')
    . "$PSScriptRoot/preview5-survival-v12-guard.ps1"
    Test-Preview5SurvivalV12Guard -Launcher $fallbackWindow -Root $root -World $world -HistoricalPath $starter -Log $badLog -V12Fixture (Join-Path $env:ATOMIC_V12_GUARD_DIR 'survival.json') -PreV12Fixture (Join-Path $env:ATOMIC_V12_GUARD_DIR 'survival.pre-v12.json')
    Close-Native $fallbackWindow
    if ((Digest $HistoricalExe) -ne $baselineHash -or (Digest $starter) -ne $starterHash -or (Digest $Candidate) -ne $ExpectedHash -or (Digest $target) -ne $ExpectedHash) {throw 'Starter or upload artifact modified'}
    if ((Guard-Snapshot) -cne $before -or (Digest $previewProfile) -ne $profileHash -or (Digest $world) -ne $worldHash) {throw 'Stable or preview canary modified'}
    Write-Host 'Native same-size SHA failure: failed selection cleared, prior Play navigated responsive client; both isolated AppData trees protected; synthetic preview profile restored and world unchanged.'
} finally {
    # Stop ONLY processes in the newly allocated fixture; retain diagnostic logs.
    Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and $_.Path.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)
    } | Stop-Process -Force
    foreach ($key in $saved.Keys) {[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
