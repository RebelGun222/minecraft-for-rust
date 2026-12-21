# Run using Windows PowerShell 5.1 (shell: powershell), on an interactive runner.
# The workflow supplies only Atomic; this test downloads via its real UI.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$AtomicExe,
    [string]$Diagnostics = (Join-Path $env:RUNNER_TEMP 'atomic-gui-diagnostics')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($PSVersionTable.PSEdition -ne 'Desktop' -or -not [Environment]::UserInteractive) {
    throw 'GUI test needs an interactive Windows PowerShell 5.1 session.'
}
$AtomicExe = (Resolve-Path -LiteralPath $AtomicExe).ProviderPath
$expected = '97301a5d7f4ca98a185ddc2771cbe59d4887f5df7e23c9897b49a9e98b72bf2c'
New-Item -ItemType Directory -Force -Path $Diagnostics | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('atomic-gui-' + [Guid]::NewGuid().ToString('N'))
$profile = Join-Path $root 'Atomic\VoxelCraft-1.11.0'
$data = Join-Path $profile 'game'
$runtime = Join-Path $profile 'runtime'
$installed = Join-Path $runtime 'voxelcraft.exe'
$lastLaunch = Join-Path $data 'atomic-last-launch.log'
$notices = @('INSTALL.txt','LICENSE.txt','LICENSE-MIT','LICENSE-APACHE','THIRD-PARTY-LICENSES.html')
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
    for ($i=0; $i -lt 12; $i++) {
        if (@(Games).Count -ne 0) { throw "Unexpected game process: $step" }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "ASSERTED: $step did not launch VoxelCraft."
}
function GetStarts {
    @(Get-Event -SourceIdentifier $trace -ErrorAction SilentlyContinue | ForEach-Object { $_.SourceEventArgs.NewEvent })
}
function AssertNoSetup {
    $setupStarts = @(GetStarts | Where-Object { $_.ParentProcessID -in $launcherIds -and $_.ProcessName -match '(?i)(setup|installer|msiexec)' })
    if ($setupStarts.Count -ne 0) { throw 'Atomic started an installer process.' }
    if (Test-Path -LiteralPath (Join-Path $root 'Programs\VoxelCraft')) { throw 'Unexpected installation outside the Atomic profile.' }
}
function StartAtomic([string]$label,[bool]$offline) {
    $script:stderr = Join-Path $Diagnostics "atomic-$label-stderr.txt"
    $script:stdout = Join-Path $Diagnostics "atomic-$label-stdout.txt"
    # Set only child-process environment: do not modify runner network settings.
    $proxyNames = @('HTTPS_PROXY','ALL_PROXY','NO_PROXY')
    $saved = @{}
    foreach ($n in $proxyNames) { $saved[$n] = [Environment]::GetEnvironmentVariable($n,'Process') }
    if ($offline) {
        [Environment]::SetEnvironmentVariable('HTTPS_PROXY','http://127.0.0.1:1','Process')
        [Environment]::SetEnvironmentVariable('ALL_PROXY','http://127.0.0.1:1','Process')
        [Environment]::SetEnvironmentVariable('NO_PROXY',$null,'Process')
    }
    try {
        $script:atomic = Start-Process -FilePath $AtomicExe -WorkingDirectory (Split-Path $AtomicExe) -WindowStyle Normal -RedirectStandardError $stderr -RedirectStandardOutput $stdout -PassThru
    } finally { foreach ($n in $proxyNames) { [Environment]::SetEnvironmentVariable($n,$saved[$n],'Process') } }
    $script:launcherIds += $atomic.Id
    $null = Until "Atomic window is visible ($label)" 30 {
        $atomic.Refresh()
        if ($atomic.HasExited) { throw "Atomic exited early ($($atomic.ExitCode))." }
        $atomic.MainWindowHandle -ne [IntPtr]::Zero
    }
    $null = Until 'Atomic game-data directory initialized' 10 { Test-Path -LiteralPath $data -PathType Container }
}
function CloseAtomic {
    if (-not $atomic.HasExited) {
        Key $atomic '%{F4}'
        $null = Until 'Atomic closed normally' 12 { $atomic.Refresh(); $atomic.HasExited }
    }
}
function AssertRuntime {
    if ((Get-FileHash -LiteralPath $installed -Algorithm SHA256).Hash -ne $expected) {
        throw 'Portable VoxelCraft differs from the original release executable.'
    }
    $children = @(Get-ChildItem -LiteralPath $runtime -Force)
    $expectedNames = @('voxelcraft.exe') + $notices
    if ($children.Count -ne $expectedNames.Count -or @($children | Where-Object {
        $_.PSIsContainer -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $_.Name -cnotin $expectedNames -or $_.Length -le 0
    }).Count -ne 0) { throw 'Unexpected runtime output or absent license notice.' }
    $installNotes = Join-Path $runtime 'INSTALL.txt'
    if ((Get-Item -LiteralPath $installNotes).Length -ne 4902 -or
        (Get-FileHash -LiteralPath $installNotes -Algorithm SHA256).Hash -ne '9f9e209551cb633a12d2b5e73ad16384fbccfdc9876325fd099a66256be32946') {
        throw 'Official portable setup instructions were changed.'
    }
    AssertNoSetup
    Write-Host 'ASSERTED: exact original VoxelCraft, upstream INSTALL.txt, and four license notices.'
}
function StartGame {
    AssertRuntime
    # A previous launch's report must not satisfy this attempt (synthetic profile only).
    if (Test-Path -LiteralPath $lastLaunch) { Remove-Item -LiteralPath $lastLaunch -Force }
    # Return quickly after click: software DX12 can fail shortly after launch.
    $g = Activate $atomic
    if (-not [AtomicGui]::SetCursorPos($g.X+320,$g.Y+336)) { throw 'Cursor did not reach Play' }
    Start-Sleep -Milliseconds 450
    [AtomicGui]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 40
    [AtomicGui]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    $gameProcess = $null
    $command = $null
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $gameProcess = Games | Select-Object -First 1
        if ($gameProcess) {
            $ci = Get-CimInstance Win32_Process -Filter "ProcessId=$($gameProcess.Id)" -ErrorAction SilentlyContinue
            if ($ci) { $command = $ci; break }
        }
        Start-Sleep -Milliseconds 40
    } while ($clock.Elapsed.TotalSeconds -lt 20)
    if (-not $command -or $command.ParentProcessId -ne $atomic.Id -or $command.ExecutablePath -ne $installed) {
        throw 'Play did not prove a direct launcher child from the exact profile runtime.'
    }
    $cmd = $command.CommandLine
    if ($cmd -notlike "*--data-dir*$data*" -or $cmd -notlike '*--no-update-check*' -or
        $cmd -match '(?i)(--server|--world)(\s|$)') { throw 'Unexpected stock game flags or game-data folder.' }
    Write-Host 'ASSERTED: Play spawned exact verified VoxelCraft as Atomic child, isolated data path, no updater/server flags.'
    $gameProcess
}
function ReadCurrentLaunchReport([string]$mode) {
    $report = Until 'new Atomic launch report recorded after child exit' 12 {
        if (Test-Path -LiteralPath $lastLaunch -PathType Leaf) {
            $entry = Get-Item -LiteralPath $lastLaunch
            if ($entry.Length -gt 32768 -or ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'Launch report exceeded the QA bound or is not a regular file.'
            }
            $raw = Get-Content -LiteralPath $lastLaunch -Encoding UTF8 -Raw
            if ($raw -match '(?m)^result=exit\r?$') { $raw }
        }
    }
    if ($report -notmatch ('(?m)^mode=' + [regex]::Escape($mode) + '\r?$') -or
        $report -notmatch '(?m)^exit=0x[0-9A-F]{8}\r?$' -or
        $report.IndexOf($root,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw 'Invalid or unsanitized Atomic launch report.'
    }
    Set-Content -LiteralPath (Join-Path $Diagnostics "safe-launch-report-$($atomic.Id).txt") `
        -Value $report -Encoding UTF8
    $report
}
function TestGameTitle($app) {
    try {
        $null = FindLabel $app '^Single\s*player$|^Singleplayer$' 50
        return $true
    } catch {
        $reason = $_
        if (-not $app.WaitForExit(5000) -or $app.ExitCode -eq 0) { throw $reason }
        $report = ReadCurrentLaunchReport 'portable'
        if ($report -notmatch '(?m)^exit=0xC0000409\r?$' -or
            $report -notmatch '(?m)^stderr\.adapter=Microsoft Basic Render Driver \(Dx12\)\r?$' -or
            $report -notmatch '(?m)^stderr\.fxc_x3500=true\r?$') { throw $reason }
        Write-Warning 'Windows CI reached the verified stock executable, then Microsoft Basic Render Driver hit upstream FXC X3500. Atomic recorded this in the current safe launch report. No gameplay passed.'
        return $false
    }
}
function TestOpenLaunchReport {
    $null = ReadCurrentLaunchReport 'portable'
    Click $atomic 875 429
    $null = Until 'Notepad opened Atomic launch report by name' 20 {
        $notes = @(Get-Process notepad -ErrorAction SilentlyContinue)
        $notes | Where-Object { $_.MainWindowTitle -like '*atomic-last-launch*' } | Select-Object -First 1
    }
}
function TestInstalledEquivalent([bool]$portableVisible) {
    AssertRuntime
    # The installer has no role here: emulate the default layout with the
    # same already hash-verified stock bytes, and never touch the host profile.
    $stockDir = Join-Path $root 'Programs\VoxelCraft'
    $stockData = Join-Path $root 'installed-equivalent-data'
    New-Item -ItemType Directory -Path $stockDir,$stockData | Out-Null
    foreach ($name in (@('voxelcraft.exe') + $notices)) {
        Copy-Item -LiteralPath (Join-Path $runtime $name) -Destination (Join-Path $stockDir $name)
    }
    $stockExe = Join-Path $stockDir 'voxelcraft.exe'
    if ((Get-FileHash -LiteralPath $stockExe -Algorithm SHA256).Hash -ne $expected) {
        throw 'Installed-equivalent bytes differ from the approved stock game.'
    }
    $stockStdout = Join-Path $root 'installed-equivalent.stdout'
    $stockStderr = Join-Path $root 'installed-equivalent.stderr'
    $stock = Start-Process -FilePath $stockExe -WorkingDirectory $stockDir -ArgumentList @('--data-dir',('"' + $stockData + '"'),'--no-update-check') -RedirectStandardOutput $stockStdout -RedirectStandardError $stockStderr -PassThru
    try {
        try {
            $null = FindLabel $stock '^Single\s*player$|^Singleplayer$' 50
        } catch {
            $reason = $_
            if (-not $stock.WaitForExit(5000)) { throw $reason }
            # Inspect two fresh, bounded sources from this disposable profile.
            # Keep raw engine output/local paths out of CI artifacts and logs.
            $bits = $null
            $stock.Refresh()
            if ($null -ne $stock.ExitCode) {
                $bits = [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$stock.ExitCode),0)
            }
            $exitHex = if ($null -eq $bits) { 'unknown' } else { '{0:X8}' -f $bits }
            $logPath = Join-Path $stockData 'voxelcraft.log'
            $logFacts = @()
            foreach ($path in @($stockStderr,$logPath)) {
                $entry = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
                $log = if ($entry -and $entry.Length -gt 0 -and $entry.Length -le 524288 -and
                    -not ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                    Get-Content -LiteralPath $entry.FullName -Raw
                } else { '' }
                $logFacts += [pscustomobject]@{
                    Present = [bool]$entry
                    Bytes = if ($entry) { $entry.Length } else { 0 }
                    BasicDx12 = $log -match 'Microsoft Basic Render Driver \(Dx12\)'
                    FxcX3500 = $log -match 'FXC[^\r\n]*error X3500'
                }
            }
            $stderrFacts = $logFacts[0]
            $fileFacts = $logFacts[1]
            Write-Host "Stock evidence: exit=$exitHex; stderr=$($stderrFacts.Present)/$($stderrFacts.Bytes) B (BasicDx12=$($stderrFacts.BasicDx12), FXC=$($stderrFacts.FxcX3500)); upstream log=$($fileFacts.Present)/$($fileFacts.Bytes) B (BasicDx12=$($fileFacts.BasicDx12), FXC=$($fileFacts.FxcX3500))."
            $sameShaderClass = ($stderrFacts.BasicDx12 -and $stderrFacts.FxcX3500) -or
                ($fileFacts.BasicDx12 -and $fileFacts.FxcX3500)
            if ($portableVisible -or ($exitHex -ne 'unknown' -and $exitHex -ne 'C0000409')) {
                throw 'Direct stock process had a different outcome from the launcher run. Investigate before delivery.'
            }
            if ($exitHex -eq 'C0000409' -and $sameShaderClass) {
                Write-Host 'ASSERTED: identical stock SHA from synthetic installed path, directly launched outside Atomic, reproduced VM Microsoft Basic Render Driver / DX12 FXC X3500 / 0xC0000409.'
            } else {
                Write-Warning 'STOCK_AB_DIAGNOSTICS_INCONCLUSIVE: stock also closed before title; the isolated direct run did not expose a complete diagnosis. See bounded stock facts above.'
            }
            return
        }
        if (-not $portableVisible) { throw 'Installed-equivalent reached title, but Atomic portable did not.' }
        Write-Host 'ASSERTED: identical stock SHA run directly from synthetic installed path reached title, as did Atomic portable.'
        ClickLabel $stock '^Quit Game$|^Quit$|^Exit$'
        $null = Until 'direct stock quit normally' 40 { $stock.Refresh(); $stock.HasExited }
    } finally {
        if (-not $stock.HasExited) { Stop-Process -Id $stock.Id -ErrorAction SilentlyContinue }
        Remove-Item -LiteralPath $stockDir -Recurse -Force
    }
}
$trace = 'atomic-portable-process-start-' + [Guid]::NewGuid().ToString('N')
$launcherIds = @()
$stderr = $null
$stdout = $null
try {
    New-Item -ItemType Directory -Path $root | Out-Null
    $env:LOCALAPPDATA = $root
    Register-WmiEvent -Query 'SELECT * FROM Win32_ProcessStartTrace' -SourceIdentifier $trace | Out-Null
    StartAtomic 'no-network' $true
    Click $atomic 320 336
    AssertNoGame 'missing runtime'
    # Initial auto-update request is independent; do not mistake it for Download.
    $null = Until 'initial update check had its own curl before Download' 12 {
        GetStarts | Where-Object { $_.ParentProcessID -eq $atomic.Id -and $_.ProcessName -eq 'curl.exe' } | Select-Object -First 1
    }
    Start-Sleep -Seconds 16
    $negativeCutoff = [DateTime]::UtcNow.ToFileTimeUtc()
    Click $atomic 360 429
    $null = Until 'offline Download reached its curl transport' 12 {
        GetStarts | Where-Object { $_.ParentProcessID -eq $atomic.Id -and $_.ProcessName -eq 'curl.exe' -and [Int64]$_.TIME_CREATED -ge $negativeCutoff } | Select-Object -First 1
    }
    Start-Sleep -Seconds 3
    if (Test-Path -LiteralPath $runtime) { throw 'Offline download committed a runtime.' }
    AssertNoGame 'offline failed download'
    AssertNoSetup
    CloseAtomic

    StartAtomic 'download' $false
    if (Test-Path -LiteralPath $installed) { throw 'A prior game install contaminated clean Download.' }
    Click $atomic 360 429
    $null = Until 'real Download committed verified runtime from network' 140 {
        Test-Path -LiteralPath $installed -PathType Leaf
    }
    AssertRuntime
    $toolRun = @(GetStarts | Where-Object { $_.ParentProcessID -eq $atomic.Id -and $_.ProcessName -eq 'innoextract-windows-amd64.exe' })
    if ($toolRun.Count -ne 1) { throw 'Expected one downloadable extractor child, never Setup' }
    $legacy = Join-Path $root 'Atomic/standalone/worlds'
    New-Item -ItemType Directory -Force -Path $legacy | Out-Null
    $legacyMarker = Join-Path $legacy 'test-existing-world.txt'
    $previewMarker = Join-Path $data 'test-existing-settings.txt'
    [IO.File]::WriteAllText($legacyMarker,'legacy intact')
    [IO.File]::WriteAllText($previewMarker,'preview intact')
    Capture $atomic (Join-Path $Diagnostics '01-atomic-downloaded.png')
    Click $atomic 505 336
    $window = Until 'Explorer opened the exact isolated game folder' 20 {
        $explorer.Windows() | Where-Object { try { $_.Document.Folder.Self.Path -eq $data } catch { $false } } | Select-Object -First 1
    }
    $ownedWindows += $window
    $window.Quit()

    Start-Sleep -Seconds 16
    $checkCutoff = [DateTime]::UtcNow.ToFileTimeUtc()
    Click $atomic 750 336
    $null = Until 'manual Check updates started distinct curl child' 20 {
        GetStarts | Where-Object { $_.ParentProcessID -eq $atomic.Id -and $_.ProcessName -eq 'curl.exe' -and [Int64]$_.TIME_CREATED -ge $checkCutoff } | Select-Object -First 1
    }
    $world = 'AtomicPortableCi' + [Guid]::NewGuid().ToString('N').Substring(0,8)
    $game = StartGame
    $canPlay = TestGameTitle $game
    if ($canPlay) {
        Click $atomic 320 336
        Start-Sleep -Seconds 2
        if (@(Games).Count -ne 1 -or (Games | Select-Object -First 1).Id -ne $game.Id) { throw 'Repeat Play launched another game or lost the original' }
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
    }
    TestOpenLaunchReport
    CloseAtomic
    $before = (Get-Item -LiteralPath $installed).LastWriteTimeUtc
    StartAtomic 'offline-reopen' $true
    Start-Sleep -Seconds 16
    $beforePlay = [DateTime]::UtcNow.ToFileTimeUtc()
    $offlineGame = StartGame
    $offlineVisible = TestGameTitle $offlineGame
    if ($offlineVisible) {
        if (-not $canPlay) { throw 'Offline world reopen lacks the required first-run world proof.' }
        ClickLabel $offlineGame '^Single\s*player$|^Singleplayer$' 50
        ClickLabel $offlineGame ([regex]::Escape($world)) 40
        ClickLabel $offlineGame '^Play( Selected World)?$|^Load( World)?$' 12
        Start-Sleep -Seconds 5
        Key $offlineGame '{ESC}'
        $null = FindLabel $offlineGame 'Save\s*(and|&)\s*Quit' 80
        Write-Host 'ASSERTED: the same named world reopened after a second launcher Play.'
        ClickLabel $offlineGame 'Save\s*(and|&)\s*Quit'
        $null = FindLabel $offlineGame '^Single\s*player$|^Singleplayer$' 50
        AssertWorldIdentity
        ClickLabel $offlineGame '^Quit Game$|^Quit$|^Exit$'
        $null = Until 'offline game exited' 40 { $offlineGame.Refresh(); $offlineGame.HasExited }
    }
    $unwanted = @(GetStarts | Where-Object { $_.ParentProcessID -eq $atomic.Id -and $_.ProcessName -eq 'curl.exe' -and [Int64]$_.TIME_CREATED -ge $beforePlay })
    if ($unwanted.Count -ne 0 -or (Get-Item -LiteralPath $installed).LastWriteTimeUtc -ne $before) {
        throw 'Offline Play downloaded or rewrote the cached runtime.'
    }
    Write-Host 'ASSERTED: fresh launcher process started stock runtime without downloading it again.'
    TestInstalledEquivalent $canPlay
    [IO.File]::WriteAllText($installed,'deliberately invalid synthetic runtime')
    Click $atomic 320 336
    AssertNoGame 'damaged previously downloaded runtime'
    AssertNoSetup
    if ([IO.File]::ReadAllText($legacyMarker) -ne 'legacy intact' -or
        [IO.File]::ReadAllText($previewMarker) -ne 'preview intact') { throw 'Existing files in game or standalone changed' }
    Write-Host 'ASSERTED: existing Atomic standalone and preview data were not replaced.'
    if (-not $canPlay -or -not $offlineVisible) {
        Write-Warning 'PORTABLE_LAUNCH_VERIFIED / GAMEPLAY_NOT_VERIFIED (stock FXC on the hosted Windows VM)'
    } else {
        Write-Host 'PORTABLE_LAUNCH_VERIFIED / GAME_WORLD_SAVE_REOPEN_VERIFIED'
    }
} catch {
    $err = $_
    GetStarts | Where-Object { $_.ParentProcessID -in $launcherIds } |
        Select-Object ProcessName,ProcessID,ParentProcessID | Format-Table | Out-String | Write-Host
    foreach ($log in @($stderr,$stdout)) {
        if ($log -and (Test-Path -LiteralPath $log -PathType Leaf)) { Get-Content -LiteralPath $log -Tail 35 | Write-Host }
    }
    if ($atomic -and -not $atomic.HasExited -and $atomic.MainWindowHandle -ne [IntPtr]::Zero) {
        try { Capture $atomic (Join-Path $Diagnostics 'launcher-failure.png') } catch {}
    }
    throw $err
} finally {
    foreach ($window in $ownedWindows) { try { $window.Quit() } catch {} }
    foreach ($app in (@(Games) + @($atomic))) {
        if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -ErrorAction SilentlyContinue }
    }
    Unregister-Event -SourceIdentifier $trace -ErrorAction SilentlyContinue
    Remove-Event -SourceIdentifier $trace -ErrorAction SilentlyContinue
    $env:LOCALAPPDATA = $oldLocalAppData
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
