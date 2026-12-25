# Windows CI only. Local post-download activation of actual numbered binaries.
# Run after live.ps1; reuse its verified Mesa archive and saved candidate.
param([string]$Candidate=$env:ATOMIC_TEST_EXE,[string]$ExpectedHash=$env:EXPECTED_HASH)
$ErrorActionPreference='Stop'
if (!$IsWindows -or !$env:RUNNER_TEMP) {throw 'Windows CI required'}
$n=[long]$env:ATOMIC_RELEASE_BUILD
if ($n -lt 2) {throw 'Build N must be >=2 for previous build fixture'}
$prior=$n-1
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
$root=Join-Path $env:RUNNER_TEMP ('atomic-preview-update-'+[guid]::NewGuid().ToString('N'))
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
function Wait-Log($path,$marker) {
    for ($i=0;$i -lt 30;$i++) {
        if ((Test-Path -LiteralPath $path) -and ([string](Get-Content -LiteralPath $path -Raw)).Contains($marker)) {return}
        Start-Sleep 1
    }
    throw "Missing production marker '$marker' in $path"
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
    $xy=(337 -shl 16) -bor 314
    Post-Native $w 0x200 0 $xy
    Post-Native $w 0x201 1 $xy
    Start-Sleep -Milliseconds 250
    Post-Native $w 0x202 0 $xy
    $client=Wait-Window $path 'Atomic Client · Main menu'
    if ($client.Id -eq $launcher.Id -or $launcher.HasExited) {throw 'Play did not start a distinct client process'}
    Wait-Log $log 'Atomic client entry: --atomic-menu'
    Wait-Log $log 'Atomic client menu screen: Title'
    Close-Native $client
    if ($launcher.HasExited) {throw 'Launcher exited while playing'}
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
            $rel=$_.FullName.Substring($root.Length)
            if ($_.PSIsContainer) {"$rel directory"} else {"$rel $(Digest $_.FullName)"}
        }
    }
    return (($lines | Sort-Object) -join "`n")
}
try {
    # Reuse cached release target for N-1; never alter separately saved N.
    try {
        $env:ATOMIC_RELEASE_BUILD=[string]$prior
        cargo build --features integration-preview --locked --release --manifest-path (Join-Path $repo 'rebel-launcher/Cargo.toml')
        if ($LASTEXITCODE) {throw 'Previous build failed'}
        Copy-Item -LiteralPath $target -Destination $starter
        if ((Digest $starter) -eq $ExpectedHash) {throw 'Previous numbered build equals candidate'}
    } finally {
        $env:ATOMIC_RELEASE_BUILD=[string]$n
        Copy-Item -LiteralPath $Candidate -Destination $target -Force
    }
    $starterHash=Digest $starter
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
    $guardDirs=@((Join-Path $env:APPDATA 'Atomic'),(Join-Path $env:LOCALAPPDATA 'Atomic'),(Join-Path $env:APPDATA '.minecraft'),(Join-Path $root '.atomic-standalone-updates'))
    Canary (Join-Path $env:APPDATA 'Atomic/settings.json') '{"Nickname":"KeepStable"}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/default.json') '{"version":1,"blocks":[[0,0,2]]}'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/survival.json') 'stable survival sentinel'
    Canary (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/client-options.json') 'stable options sentinel'
    Canary (Join-Path $env:APPDATA '.minecraft/saves/test/level.dat') 'vanilla level sentinel'
    Canary (Join-Path $root '.atomic-standalone-updates/selection.json') 'stable updater sentinel'
    $before=Guard-Snapshot
    $profile=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
    $world=Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/worlds/default.json'
    Canary $profile '{"Nickname":"PreviewTest","RAM":4096}'
    Canary $world '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
    $profileHash=Digest $profile
    $worldHash=Digest $world

    $oldLog=Join-Path $root 'prior.log'
    $old=Open-Starter $oldLog
    $oldWindow=Wait-Window $starter "Atomic Preview 26.4 #$prior"
    if ($old.Id -ne $oldWindow.Id) {throw 'Unexpected prior build window'}
    Wait-Log $oldLog 'Atomic update: unavailable'
    Test-Play $oldWindow $starter $oldLog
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
    Write-Host "Positive local activation #$prior -> #${n}: genuine Play opens updated client menu."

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
    Close-Native $fallbackWindow
    if ((Digest $starter) -ne $starterHash -or (Digest $Candidate) -ne $ExpectedHash -or (Digest $target) -ne $ExpectedHash) {throw 'Starter or upload artifact modified'}
    if ((Guard-Snapshot) -cne $before -or (Digest $profile) -ne $profileHash -or (Digest $world) -ne $worldHash) {throw 'Stable or preview canary modified'}
    Write-Host 'Native same-size SHA failure: failed selection cleared, prior Play opened client; stable/Minecraft guard trees and preview profile/world unchanged.'
} finally {
    # Stop ONLY processes in the newly allocated fixture; retain diagnostic logs.
    Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and $_.Path.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)
    } | Stop-Process -Force
    foreach ($key in $saved.Keys) {[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
