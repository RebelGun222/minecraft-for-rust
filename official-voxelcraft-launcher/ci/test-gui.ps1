# Run using Windows PowerShell 5.1 (shell: powershell), on an interactive runner.
# The workflow supplies the already verified upstream EXE, never an installer.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$AtomicExe,
    [Parameter(Mandatory)][string]$VoxelCraftExe,
    [string]$Diagnostics = (Join-Path $env:RUNNER_TEMP 'atomic-gui-diagnostics')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($PSVersionTable.PSEdition -ne 'Desktop' -or -not [Environment]::UserInteractive) {
    throw 'GUI test needs an interactive Windows PowerShell 5.1 session.'
}
$AtomicExe = (Resolve-Path -LiteralPath $AtomicExe).ProviderPath
$VoxelCraftExe = (Resolve-Path -LiteralPath $VoxelCraftExe).ProviderPath
$expected = '97301a5d7f4ca98a185ddc2771cbe59d4887f5df7e23c9897b49a9e98b72bf2c'
if ((Get-FileHash -LiteralPath $VoxelCraftExe -Algorithm SHA256).Hash -ne $expected) {
    throw 'CI did not supply the exact official VoxelCraft 1.11.0 executable.'
}
New-Item -ItemType Directory -Force -Path $Diagnostics | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('atomic-gui-' + [Guid]::NewGuid().ToString('N'))
$profile = Join-Path $root 'Atomic\VoxelCraft-1.11.0'
$data = Join-Path $profile 'game'
$installed = Join-Path $root 'Programs\VoxelCraft\voxelcraft.exe'
$world = 'AtomicCi' + [Guid]::NewGuid().ToString('N').Substring(0,8)
$oldLocalAppData = $env:LOCALAPPDATA
$atomic = $null
$shell = New-Object -ComObject WScript.Shell
$explorer = New-Object -ComObject Shell.Application
$ownedWindows = @()
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Runtime.WindowsRuntime
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class AtomicGui {
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref Point p);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr extra);
}
'@
[void][AtomicGui]::SetProcessDPIAware()
$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Storage.FileAccessMode,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.IRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null = [Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime]
$ocr = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]::TryCreateFromUserProfileLanguages()
if (-not $ocr) { throw 'Windows OCR is unavailable; cannot locate actual rendered game controls.' }
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Length -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
} | Select-Object -First 1
function Await($operation, [Type]$type) {
    $task = $asTask.MakeGenericMethod($type).Invoke($null, @($operation))
    if (-not $task.Wait(8000)) { throw 'Windows OCR operation timed out' }
    $task.Result
}
function Until([string]$label, [int]$seconds, [scriptblock]$probe) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $value = & $probe
        if ($value) { Write-Host "ASSERTED: $label"; return $value }
        Start-Sleep -Milliseconds 200
    } while ($clock.Elapsed.TotalSeconds -lt $seconds)
    throw "Timeout: $label"
}
function Geometry($app) {
    $app.Refresh()
    $h = $app.MainWindowHandle
    $r = New-Object AtomicGui+Rect
    $p = New-Object AtomicGui+Point
    if ($h -eq [IntPtr]::Zero -or -not [AtomicGui]::GetClientRect($h,[ref]$r) -or
        -not [AtomicGui]::ClientToScreen($h,[ref]$p) -or $r.Right -lt 320 -or $r.Bottom -lt 240) {
        throw "Cannot measure visible client for PID $($app.Id)."
    }
    @{ H=$h; X=$p.X; Y=$p.Y; W=$r.Right; Height=$r.Bottom }
}
function Activate($app) {
    if (-not $shell.AppActivate($app.Id)) { throw "Cannot activate PID $($app.Id)." }
    $g = Geometry $app
    if (-not [AtomicGui]::GetForegroundWindow().Equals($g.H)) {
        Start-Sleep -Milliseconds 350
        if (-not [AtomicGui]::GetForegroundWindow().Equals($g.H)) { throw "Wrong foreground for PID $($app.Id)." }
    }
    $g
}
function Click($app,[int]$x,[int]$y) {
    $g = Activate $app
    if ($x -lt 0 -or $x -ge $g.W -or $y -lt 0 -or $y -ge $g.Height) { throw 'Click outside client' }
    if (-not [AtomicGui]::SetCursorPos($g.X+$x,$g.Y+$y)) { throw 'System cursor did not move to the requested button' }
    # Macroquad hit-tests the last WM_MOUSEMOVE received by its own event
    # loop. Allow the renderer to consume that move before pressing.
    Start-Sleep -Milliseconds 450
    [AtomicGui]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 90
    [AtomicGui]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 240
}
function Key($app,[string]$keys) {
    $null = Activate $app
    $shell.SendKeys($keys)
    Start-Sleep -Milliseconds 300
}
function Capture($app,[string]$path) {
    $g = Activate $app
    $image = New-Object Drawing.Bitmap($g.W,$g.Height)
    $graphics = [Drawing.Graphics]::FromImage($image)
    try {
        $graphics.CopyFromScreen($g.X,$g.Y,0,0,$image.Size)
        $image.Save($path,[Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $image.Dispose() }
}
function ReadFrame($app) {
    $capture = Join-Path $root ('ocr-' + [Guid]::NewGuid().ToString('N') + '.png')
    Capture $app $capture
    try {
        $file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($capture)) ([Windows.Storage.StorageFile])
        $stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
        try {
            $decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
            $bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
            try { Await ($ocr.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult]) }
            finally { $bitmap.Dispose() }
        } finally { $stream.Dispose() }
    } finally { Remove-Item -LiteralPath $capture -Force }
}
function FindLabel($app,[string]$pattern,[int]$seconds=30) {
    Until "rendered control /$pattern/" $seconds {
        $result = ReadFrame $app
        foreach ($line in $result.Lines) {
            if ($line.Text -match $pattern) {
                $first = $line.Words[0].BoundingRect
                $last = $line.Words[$line.Words.Count - 1].BoundingRect
                return @{ X=[int](($first.X+$last.X+$last.Width)/2); Y=[int]($first.Y+$first.Height/2); H=$first.Height }
            }
        }
        $null
    }
}
function ClickLabel($app,[string]$pattern,[int]$seconds=30) {
    $point = FindLabel $app $pattern $seconds
    Click $app $point.X $point.Y
}
function Games {
    @(Get-Process voxelcraft -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $installed })
}
function AssertNoGame([string]$step) {
    1..12 | ForEach-Object {
        if (@(Games).Count -ne 0) { throw "Unexpected game process: $step" }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "ASSERTED: $step did not launch VoxelCraft."
}
function StartGame {
    Click $atomic 320 336
    $game = Until 'Play starts the exact installed official process' 20 {
        Games | Select-Object -First 1
    }
    $command = (Get-CimInstance Win32_Process -Filter "ProcessId=$($game.Id)").CommandLine
    if ($command -notlike "*--data-dir*$(Join-Path $profile 'game')*") { throw 'Game did not receive isolated data dir.' }
    if ($command -notlike '*--no-update-check*' -or $command -match '(--server|--world)(\s|$)') { throw 'Unexpected stock game flags' }
    Write-Host 'ASSERTED: official process command line selects the isolated profile, no server or game updater.'
    $null = Until 'official game created its visible title window' 55 {
        $game.Refresh()
        if ($game.HasExited) { throw "Unchanged VoxelCraft exited before its title (exit $($game.ExitCode))." }
        ($game.MainWindowHandle -ne [IntPtr]::Zero) -and ($game.MainWindowTitle -match 'VoxelCraft')
    }
    $game
}
try {
    New-Item -ItemType Directory -Path (Split-Path $installed) -Force | Out-Null
    $env:LOCALAPPDATA = $root
    $stderr = Join-Path $Diagnostics 'atomic-stderr.txt'
    $stdout = Join-Path $Diagnostics 'atomic-stdout.txt'
    $atomic = Start-Process -FilePath $AtomicExe -WorkingDirectory (Split-Path $AtomicExe) -WindowStyle Normal -RedirectStandardError $stderr -RedirectStandardOutput $stdout -PassThru
    Write-Host "Atomic runner process: PID $($atomic.Id); desktop session $($atomic.SessionId)."
    $null = Until 'Atomic window is visible' 30 {
        $atomic.Refresh()
        if ($atomic.HasExited) { throw "Atomic exited before showing a window (exit $($atomic.ExitCode))." }
        $atomic.MainWindowHandle -ne [IntPtr]::Zero
    }
    $null = Until 'Atomic profile initialized' 10 {
        Test-Path -LiteralPath $data -PathType Container
    }
    $marker = Get-Content -LiteralPath (Join-Path $profile '.atomic-voxelcraft-profile') -Raw
    if ($marker -cne "Atomic/Official-VoxelCraft/profile-v1`nupstream=VoxelCraft/1.11.0 (windows x64)`n") { throw 'Wrong profile owner marker' }
    Write-Host 'ASSERTED: isolated profile owner marker has exactly the preview identity.'
    Click $atomic 320 336
    AssertNoGame 'missing installation'
    # Never execute the damaged specimen.
    [IO.File]::WriteAllText($installed,'Atomic CI: deliberately not the official EXE')
    Click $atomic 320 336
    AssertNoGame 'modified installation'
    Copy-Item -LiteralPath $VoxelCraftExe -Destination $installed -Force
    foreach ($notice in @('LICENSE.txt','LICENSE-MIT','LICENSE-APACHE','THIRD-PARTY-LICENSES.html')) {
        $path = Join-Path (Split-Path $VoxelCraftExe) $notice
        if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing official notice $notice" }
        Copy-Item -LiteralPath $path -Destination (Split-Path $installed)
    }

    Click $atomic 505 336
    $window = Until 'Explorer opened the exact isolated game folder' 20 {
        $explorer.Windows() | Where-Object {
            try { $_.Document.Folder.Self.Path -eq $data } catch { $false }
        } | Select-Object -First 1
    }
    $ownedWindows += $window
    $window.Quit()

    # Observe the actual GitHub Releases request launched in response to the
    # click (not just the startup result). WMI tracing can see short-lived curl.
    Start-Sleep -Seconds 16
    $eventId = "atomic-curl-$($atomic.Id)"
    Register-WmiEvent -Query "SELECT * FROM Win32_ProcessStartTrace WHERE ProcessName='curl.exe'" -SourceIdentifier $eventId | Out-Null
    try {
        Click $atomic 750 336
        $null = Until 'manual update click started a curl child of Atomic' 20 {
            Get-Event -SourceIdentifier $eventId -ErrorAction SilentlyContinue | Where-Object {
                $_.SourceEventArgs.NewEvent.ParentProcessID -eq $atomic.Id
            } | Select-Object -First 1
        }
    } finally {
        Unregister-Event -SourceIdentifier $eventId -ErrorAction SilentlyContinue
        Remove-Event -SourceIdentifier $eventId -ErrorAction SilentlyContinue
    }
    Start-Sleep -Seconds 16
    Capture $atomic (Join-Path $Diagnostics '01-atomic.png')

    $game = StartGame
    $null = FindLabel $game '^Single\s*player$|^Singleplayer$' 50
    Click $atomic 320 336
    Start-Sleep -Seconds 2
    if (@(Games).Count -ne 1 -or (Games | Select-Object -First 1).Id -ne $game.Id) { throw 'Repeat Play launched another game or lost the original' }
    Write-Host 'ASSERTED: repeated Play was single-instance.'
    Capture $game (Join-Path $Diagnostics '02-voxelcraft-title.png')
    # At upstream 0b4b511, Singleplayer goes straight to CreateWorld
    # when the saves list is empty; don't click the Create action prematurely.
    ClickLabel $game '^Single\s*player$|^Singleplayer$'
    $name = FindLabel $game '^World Name$'
    $g = Geometry $game
    Click $game ([int]($g.W / 2)) ($name.Y + [int]($name.H * 2.4))
    Key $game ('^a' + $world)
    ClickLabel $game '^World$'
    $seed = FindLabel $game '^Seed for the world generator$'
    Click $game ([int]($g.W / 2)) ($seed.Y + [int]($seed.H * 2.4))
    Key $game '84613729'
    ClickLabel $game '^Create New World$' 60
    Start-Sleep -Seconds 6
    Key $game '{ESC}'
    $null = FindLabel $game 'Save\s*(and|&)\s*Quit' 80
    Capture $game (Join-Path $Diagnostics '03-synthetic-world-pause.png')
    ClickLabel $game 'Save\s*(and|&)\s*Quit'
    $null = FindLabel $game '^Single\s*player$|^Singleplayer$' 60
    $levels = @(Get-ChildItem -LiteralPath (Join-Path $data 'saves') -Recurse -File -Filter 'level.txt')
    if ($levels.Count -ne 1) { throw 'Expected exactly one saved-world level.txt in isolated profile.' }
    $levelFile = $levels[0].FullName
    function AssertWorldIdentity {
        $level = Get-Content -LiteralPath $levelFile
        if ($level -cnotcontains "name=$world" -or $level -cnotcontains 'seed=84613729') {
            throw 'Persisted world name or seed did not match the entered values.'
        }
    }
    AssertWorldIdentity
    Write-Host "ASSERTED: Save and Quit returned to title and persisted the synthetic world's exact name/seed."
    ClickLabel $game '^Quit Game$|^Quit$|^Exit$'
    $null = Until 'official game exited after Quit' 40 { $game.Refresh(); $game.HasExited }
    $reopened = StartGame
    ClickLabel $reopened '^Single\s*player$|^Singleplayer$' 50
    ClickLabel $reopened ([regex]::Escape($world)) 40
    ClickLabel $reopened '^Play( Selected World)?$|^Load( World)?$' 12
    Start-Sleep -Seconds 5
    Key $reopened '{ESC}'
    $null = FindLabel $reopened 'Save\s*(and|&)\s*Quit' 80
    Write-Host 'ASSERTED: the same named world reopened after a second launcher Play.'
    Capture $reopened (Join-Path $Diagnostics '04-synthetic-world-reopened.png')
    ClickLabel $reopened 'Save\s*(and|&)\s*Quit'
    $null = FindLabel $reopened '^Single\s*player$|^Singleplayer$' 50
    ClickLabel $reopened '^Quit Game$|^Quit$|^Exit$'
    $null = Until 'second game exited cleanly' 40 { $reopened.Refresh(); $reopened.HasExited }
    if ((Get-Content -LiteralPath (Join-Path $profile '.atomic-voxelcraft-profile') -Raw) -cne $marker) { throw 'Profile owner marker changed' }
    AssertWorldIdentity
    Write-Host 'ASSERTED: profile ownership and world identity preserved after both game runs.'
    Write-Host 'NOT ASSERTED: movement/block break, update verdict text, installation UI, Java compatibility.'
} catch {
    $err = $_
    if ($atomic) {
        $atomic.Refresh()
        Write-Host "Atomic startup diagnostics: exited=$($atomic.HasExited); handle=$($atomic.MainWindowHandle); profile=$(Test-Path -LiteralPath $data -PathType Container); title=$($atomic.MainWindowTitle)"
        foreach ($log in @($stderr,$stdout)) {
            if (Test-Path -LiteralPath $log -PathType Leaf) { Get-Content -LiteralPath $log -Tail 35 | Write-Host }
        }
        Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion | Format-Table | Out-String | Write-Host
    }
    foreach ($app in (@(Games) + @($atomic))) {
        if ($app -and -not $app.HasExited -and $app.MainWindowHandle -ne 0) {
            try { Capture $app (Join-Path $Diagnostics "failure-$($app.Id).png") } catch { Write-Warning "Unable to capture failure window: $_" }
        }
    }
    throw $err
} finally {
    foreach ($window in $ownedWindows) { try { $window.Quit() } catch {} }
    foreach ($app in (@(Games) + @($atomic))) {
        if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -ErrorAction SilentlyContinue }
    }
    $env:LOCALAPPDATA = $oldLocalAppData
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
