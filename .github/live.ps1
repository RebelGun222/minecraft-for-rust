param([switch]$VerifyUpdate)

$ErrorActionPreference = 'Stop'
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $root | Out-Null
$env:LOCALAPPDATA = $env:APPDATA = Join-Path $root data
$world = Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/default.json'
$profile = Join-Path $env:APPDATA 'Atomic/settings.json'
New-Item -ItemType Directory -Path (Split-Path $world) -Force | Out-Null
Set-Content -Path $profile -Value '{"Nickname":"TestUser","RAM":4096}'
# Keep a floor under the spawn and another block directly under the crosshair.
Set-Content -Path $world -Value '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
$profileBefore = (Get-FileHash $profile).Hash
$worldBefore = (Get-FileHash $world).Hash
$starterPath = Join-Path $root Atomic.exe
$store = Join-Path $root '.atomic-standalone-updates'
$active = if ($VerifyUpdate) { Join-Path $store "807-$env:EXPECTED_HASH/Atomic.exe" } else { $starterPath }
$active = [IO.Path]::GetFullPath($active)

function Wait-AtomicWindow($title) {
    for ($n = 0; $n -lt 80; $n++) {
        $proc = Get-Process -Name Atomic -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq $active -and $_.MainWindowTitle -eq $title } |
            Select-Object -First 1
        if ($proc) { return $proc }
        if ($starter.HasExited -and $starter.ExitCode -ne 0) { throw "Starter failed: $($starter.ExitCode)" }
        Start-Sleep 1
    }
    Get-Process -Name Atomic -ErrorAction SilentlyContinue | Format-Table Id,Path,MainWindowTitle | Out-Host
    if (Test-Path $store) { Get-ChildItem -Recurse $store -Filter '*.json' | Get-Content | Out-Host }
    Get-Content "$root/start.log" -Tail 8 | Out-Host
    throw "Missing window $title"
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class AtomicInput {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect rect);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, uint flags);
}
'@
function Post-Input([IntPtr]$Window, [uint32]$Message, [long]$WParam, [long]$LParam) {
    if (![AtomicInput]::PostMessageW($Window, $Message, [IntPtr]::new($WParam), [IntPtr]::new($LParam))) {
        throw "Failed to post window input $Message"
    }
}
function Send-Key([IntPtr]$Window, [int]$VK, [int]$Scan) {
    $l = ($Scan -shl 16) -bor 1
    Post-Input $Window 256 $VK $l
    Start-Sleep -Milliseconds 250
    Post-Input $Window 257 $VK ($l -bor 0xc0000000L)
    Start-Sleep -Milliseconds 250
}
function Send-Click([IntPtr]$Window, [int]$X, [int]$Y, [switch]$Right, [switch]$Move) {
    $xy = ($Y -shl 16) -bor $X
    if ($Move) { Post-Input $Window 0x200 0 $xy }
    if ($Right) { Post-Input $Window 0x204 2 $xy } else { Post-Input $Window 0x201 1 $xy }
    Start-Sleep -Milliseconds 250
    if ($Right) { Post-Input $Window 0x205 0 $xy } else { Post-Input $Window 0x202 0 $xy }
    Start-Sleep -Milliseconds 250
}
function Save-And-Read([IntPtr]$Window, [string]$Path = $world) {
    # Old timestamp makes "key did nothing" fail even if bytes are unchanged.
    $past = (Get-Date).ToUniversalTime().AddDays(-1)
    if (Test-Path $Path -PathType Leaf) { [IO.File]::SetLastWriteTimeUtc($Path, $past) }
    Send-Key $Window 116 0x3f
    for ($i = 0; $i -lt 20; $i++) {
        if ((Test-Path $Path -PathType Leaf) -and [IO.File]::GetLastWriteTimeUtc($Path) -gt $past.AddSeconds(1)) {
            return (Get-Content -Raw $Path | ConvertFrom-Json)
        }
        Start-Sleep -Milliseconds 250
    }
    throw 'F5 did not save the world'
}
function Assert-StarterWorld($doc) {
    $coords = @($doc.blocks | ForEach-Object { $_ -join ',' } | Sort-Object)
    if ($doc.version -ne 1 -or ($coords -join ';') -ne '0,0,2;0,0,5') {
        throw "Expected unmodified profile world, got $($doc | ConvertTo-Json -Compress)"
    }
}
function Assert-Material($doc, [string]$kind) {
    if ($doc.version -ne 2 -or $doc.blocks.Count -ne 3 -or
        $doc.materials.Count -ne 1 -or $doc.materials[0][1] -ne $kind) {
        throw "Expected added $kind block, got $($doc | ConvertTo-Json -Depth 5 -Compress)"
    }
}


function Click-HotbarSlot([IntPtr]$Window, [int]$Slot) {
    $rect = [AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window, [ref]$rect)) { throw 'Game window has no client area' }
    $scale = [Math]::Max(1, [Math]::Floor([Math]::Min($rect.Right / 320, $rect.Bottom / 240)))
    $scale = [Math]::Min($scale, [Math]::Min(($rect.Right - 4) / 182, $rect.Bottom / 23))
    $x = [int]([Math]::Floor(($rect.Right - 182 * $scale) / 2) + (11 + $Slot * 20) * $scale)
    $y = [int]([Math]::Floor($rect.Bottom - 23 * $scale) + 11 * $scale)
    Send-Click $Window $x $y -Move
}
function Wait-UpdateLog([string]$Path, [string]$Marker, [int]$Count = 1) {
    for ($i = 0; $i -lt 24; $i++) {
        $raw = Get-Content -Raw $Path
        if ($raw -and [regex]::Matches($raw, [regex]::Escape($Marker)).Count -ge $Count) { return }
        Start-Sleep -Seconds 1
    }
    Get-Content $Path | Out-Host
    throw "Missing updater marker $Marker x $Count"
}


function Hold-Mine([IntPtr]$Window,[int]$Ms) {
    Post-Input $Window 0x201 1 0
    Start-Sleep -Milliseconds $Ms
    Post-Input $Window 0x202 0 0
    Start-Sleep -Milliseconds 250
}
function Get-ItemStack($Doc,[string]$Identifier) {
    $Doc.slots | Where-Object { $_ -and $_.item -eq $Identifier } | Select-Object -First 1
}


function Assert-HorizontalLog($Doc,[string]$Cell) {
    $axes = @($Doc.wood_axes | Where-Object { ($_[0] -join ',') -eq $Cell -and $_[1] -eq 'z' })
    if ($Doc.version -ne 3 -or $axes.Count -ne 1) {
        throw "Expected Z log at ${Cell}: $($Doc | ConvertTo-Json -Depth 6 -Compress)"
    }
}

try {
    if ($VerifyUpdate) {
        curl.exe -q -fsSL --retry 2 --max-time 90 -o $starterPath 'https://github.com/RebelGun222/minecraft-for-rust/releases/download/atomic-standalone-win-806/Atomic.exe'
        if ($LASTEXITCODE -or (Get-FileHash $starterPath).Hash -ne '41262fa5b008a4f0b96c5f50caf4874768fef51ab772cbe1921a1180e6b9e2dc') {
            throw 'The previously published 806 EXE failed verification'
        }
    } else {
        Copy-Item $env:ATOMIC_TEST_EXE $starterPath
        if ((Get-FileHash $starterPath).Hash -ne $env:EXPECTED_HASH) { throw 'Candidate copy differs' }
    }

    # Runner-only OpenGL. The driver is not uploaded or packaged with Atomic.
    $archive = Join-Path $env:RUNNER_TEMP 'mesa.7z'
    curl.exe -q -fsSL --retry 2 --max-time 90 -o $archive 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.2/mesa3d-26.3.2-release-msvc.7z'
    if ($LASTEXITCODE -or (Get-FileHash $archive).Hash -ne 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08') { throw 'CI Mesa digest mismatch' }
    7z e $archive "-o$root" 'x64/opengl32.dll' 'x64/libgallium_wgl.dll' 'x64/libglapi.dll' -y
    if ($LASTEXITCODE -or !(Test-Path "$root/opengl32.dll")) { throw 'CI Mesa missing' }
    $env:GALLIUM_DRIVER = 'llvmpipe'
    $env:LIBGL_ALWAYS_SOFTWARE = 'true'
    if ($VerifyUpdate) {
        $driverDir = Split-Path $active
        New-Item -ItemType Directory -Force $driverDir | Out-Null
        Copy-Item "$root/*.dll" $driverDir
    }

    $starter = Start-Process $starterPath -WorkingDirectory $root -PassThru -RedirectStandardError "$root/start.log"
    $launcher = Wait-AtomicWindow 'Atomic 0.8.7 #807'
    if ((Get-FileHash $active).Hash -ne $env:EXPECTED_HASH) { throw 'Running EXE differs' }
    if ($VerifyUpdate -and (Get-Content -Raw (Join-Path $store selection.json) | ConvertFrom-Json).active.build -ne 807) {
        throw 'Running update was not selected'
    }
    Start-Sleep 3
    Send-Key $launcher.MainWindowHandle 13 0x1c
    $game = Wait-AtomicWindow 'Atomic Client · prototype'
    Start-Sleep 2
    if ($game.HasExited -or $launcher.HasExited) { throw 'Early exit' }
    if ((Get-FileHash $world).Hash -ne $worldBefore -or (Get-FileHash $profile).Hash -ne $profileBefore) {
        throw 'Starting the game modified the world or profile'
    }
    if ($VerifyUpdate) {
        Write-Host 'The exact released 806 EXE downloaded 807, restarted and opened Play. World and profile bytes match.'
    } else {
        $window = $game.MainWindowHandle

        Send-Key $window 13 0x1c
        Send-Key $window 27 0x01
        Click-HotbarSlot $window 3 # Wood
        Assert-StarterWorld (Save-And-Read $window)
        Send-Key $window 13 0x1c
        Send-Click $window 0 0 -Right
        Assert-Material (Save-And-Read $window) 'wood'
        Send-Click $window 0 0
        Assert-StarterWorld (Save-And-Read $window)

        Post-Input $window 0x20a (120 -shl 16) 0
        Start-Sleep -Milliseconds 500
        Send-Click $window 0 0 -Right
        Assert-Material (Save-And-Read $window) 'stone'
        Send-Click $window 0 0
        Assert-StarterWorld (Save-And-Read $window)

        Send-Key $window 53 0x06 # 5: Empty
        Send-Click $window 0 0 -Right
        Assert-StarterWorld (Save-And-Read $window)
        Send-Key $window 57 0x0a # 9: Empty
        Send-Click $window 0 0 -Right
        Assert-StarterWorld (Save-And-Read $window)
        Post-Input $window 0x20a ((-120 -band 0xffffL) -shl 16) 0 # 9 -> 1
        Start-Sleep -Milliseconds 500
        Send-Click $window 0 0 -Right
        $grass = Save-And-Read $window
        if ($grass.blocks.Count -ne 3 -or $grass.version -ne 1) { throw 'Wheel did not wrap from empty slot 9 to grass' }
        Send-Click $window 0 0
        Assert-StarterWorld (Save-And-Read $window)

        Send-Key $window 27 0x01
        if (![AtomicInput]::SetWindowPos($window, [IntPtr]::Zero, 0, 0, 550, 420, 0x16)) { throw 'Could not resize the game' }
        Start-Sleep -Milliseconds 500
        $small = [AtomicInput+Rect]::new()
        if (![AtomicInput]::GetClientRect($window, [ref]$small) -or $small.Right -ge 600) { throw 'Game did not resize' }
        Click-HotbarSlot $window 2 # Stone at the new scale
        Assert-StarterWorld (Save-And-Read $window)
        Send-Key $window 13 0x1c
        Send-Click $window 0 0 -Right
        Assert-Material (Save-And-Read $window) 'stone'
        Send-Click $window 0 0
        Assert-StarterWorld (Save-And-Read $window)

        Send-Key $window 50 0x03
        Send-Click $window 0 0 -Right
        Assert-Material (Save-And-Read $window) 'dirt'
        if ((Get-FileHash $profile).Hash -ne $profileBefore) { throw 'Gameplay altered launcher profile' }
        Write-Host 'Play, Escape, slot click, number keys, wheel/wrap, empty slots, resize, both block actions and F5 passed in the game window.'

        # Wait for the startup check, then click the visible Home button and observe
        # a second success without opening Downloads or restarting.
        Wait-UpdateLog "$root/start.log" 'Atomic update: up-to-date'
        Send-Click $launcher.MainWindowHandle 530 585 -Move
        Wait-UpdateLog "$root/start.log" 'Atomic update: manual check started'
        Wait-UpdateLog "$root/start.log" 'Atomic update: up-to-date' 2
        if ($launcher.HasExited -or $game.HasExited) { throw 'Checking an up-to-date build closed a window' }
        Write-Host 'The Home update button started a second check and confirmed the current build.'


        # Use the same on-screen Play button, after switching the scenario mode.
        Send-Key $window 27 0x01
        Post-Input $window 0x10 0 0
        if (!$game.WaitForExit(8000)) { throw 'Creative game did not close before survival test' }

        # Separate scratch fixture for a side click from the standard Play path.
        Set-Content -Path $world -Value '{"version":2,"blocks":[[0,0,5],[0,1,2]],"materials":[[[0,1,2],"wood"]]}'
        $preCreativeHash = (Get-FileHash $world).Hash
        Send-Key $launcher.MainWindowHandle 13 0x1c
        $oriented = Wait-AtomicWindow 'Atomic Client · prototype'
        Start-Sleep 2
        Send-Key $oriented.MainWindowHandle 13 0x1c
        Send-Key $oriented.MainWindowHandle 52 0x05
        Send-Click $oriented.MainWindowHandle 0 0 -Right
        Assert-HorizontalLog (Save-And-Read $oriented.MainWindowHandle) '0,1,3'
        $creativeBackup = Join-Path (Split-Path $world) 'default.pre-v3.json'
        if ((Get-FileHash $creativeBackup).Hash -ne $preCreativeHash) { throw 'Creative backup is not byte exact' }
        Send-Key $oriented.MainWindowHandle 27 0x01
        Post-Input $oriented.MainWindowHandle 0x10 0 0
        if (!$oriented.WaitForExit(8000)) { throw 'Oriented Creative game did not close' }
        Start-Sleep 1
        Send-Key $launcher.MainWindowHandle 13 0x1c
        $oriented = Wait-AtomicWindow 'Atomic Client · prototype'
        Start-Sleep 1
        Assert-HorizontalLog (Save-And-Read $oriented.MainWindowHandle) '0,1,3'
        Post-Input $oriented.MainWindowHandle 0x10 0 0
        if (!$oriented.WaitForExit(8000)) { throw 'Reopened Creative game did not close' }
        Write-Host 'Creative mode placed a Z log from a face click, saved it, and reopened it. Pre-v3 file bytes match.'
        $oldWorld = (Get-FileHash $world).Hash
        Start-Sleep 1
        Send-Click $launcher.MainWindowHandle 720 337 -Move
        Send-Key $launcher.MainWindowHandle 13 0x1c
        $survival = Wait-AtomicWindow 'Atomic Client · survival trial'
        $survivalPath = Join-Path (Split-Path $world) 'survival.json'
        $sw = $survival.MainWindowHandle
        Start-Sleep 2
        Send-Key $sw 13 0x1c

        Hold-Mine $sw 800
        $start = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $start 'atomic:wood') -or
            @($start.world.materials | Where-Object { $_[1] -eq 'wood' }).Count -ne 3) {
            throw 'Short press did not preserve the training logs'
        }

        # Mine the first starter log, then place it against the face of the second.
        Hold-Mine $sw 3700
        Start-Sleep 1
        $single = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $single 'atomic:wood').count -ne 1) { throw 'Expected one starter log before placement' }
        $preSurvivalHash = (Get-FileHash $survivalPath).Hash
        Send-Key $sw 49 0x02
        Send-Click $sw 0 0 -Right
        $horizontal = Save-And-Read $sw $survivalPath
        Assert-HorizontalLog $horizontal.world '0,1,4'
        $survivalBackup = Join-Path (Split-Path $survivalPath) 'survival.pre-v3.json'
        if ((Get-FileHash $survivalBackup).Hash -ne $preSurvivalHash) { throw 'Survival backup lost world or inventory bytes' }
        if (Get-ItemStack $horizontal 'atomic:wood') { throw 'Placing the log did not consume it' }

        Hold-Mine $sw 11300
        Start-Sleep 1
        $logs = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $logs 'atomic:wood').count -ne 3 -or $logs.world.wood_axes) { throw 'Mined logs were not picked up' }

        Send-Key $sw 69 0x12 # E, hand crafting
        for ($j = 0; $j -lt 3; $j++) { Send-Key $sw 49 0x02 } # planks
        Send-Key $sw 50 0x03 # sticks
        Send-Key $sw 51 0x04 # table
        Send-Key $sw 52 0x05 # rejected pick recipe without table
        $hand = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $hand 'atomic:wooden_pickaxe') -or
            (Get-ItemStack $hand 'atomic:crafting_table').count -ne 1 -or
            (Get-ItemStack $hand 'atomic:planks').count -ne 6 -or
            (Get-ItemStack $hand 'atomic:stick').count -ne 4) {
            throw 'Hand crafting/table requirement mismatch'
        }
        Send-Key $sw 69 0x12 # close
        Send-Key $sw 51 0x04 # table in hotbar slot 3
        Send-Click $sw 0 0 -Right
        $placed = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $placed 'atomic:crafting_table') -or
            @($placed.world.materials | Where-Object { $_[1] -eq 'crafting_table' }).Count -ne 1) {
            throw 'Crafting table was not placed from inventory'
        }
        Send-Key $sw 69 0x12 # open placed table while aiming at it
        Send-Key $sw 52 0x05 # first pickaxe
        $tool = Save-And-Read $sw $survivalPath
        if (!$tool.slots[2] -or $tool.slots[2].item -ne 'atomic:wooden_pickaxe' -or
            $tool.slots[2].wear -ne 0) { throw 'Workbench did not craft the pickaxe' }
        Send-Key $sw 69 0x12
        Send-Key $sw 57 0x0a # empty hand
        Hold-Mine $sw 4200
        Start-Sleep 1
        $recovered = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $recovered 'atomic:crafting_table').count -ne 1) {
            throw 'Crafting table did not drop or was not picked up'
        }
        Send-Key $sw 51 0x04 # pickaxe
        Hold-Mine $sw 1600
        Start-Sleep 1
        $mined = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $mined 'atomic:cobblestone').count -ne 1 -or
            (Get-ItemStack $mined 'atomic:wooden_pickaxe').wear -ne 1) {
            throw 'Stone drop or pickaxe wear mismatch'
        }
        $survivalHash = (Get-FileHash $survivalPath).Hash
        Send-Key $sw 27 0x01
        Post-Input $sw 0x10 0 0
        if (!$survival.WaitForExit(8000)) { throw 'Survival did not close before reopen' }
        Start-Sleep 1
        Send-Key $launcher.MainWindowHandle 13 0x1c
        $again = Wait-AtomicWindow 'Atomic Client · survival trial'
        Start-Sleep 1
        $reopened = Save-And-Read $again.MainWindowHandle $survivalPath
        if ((Get-FileHash $survivalPath).Hash -ne $survivalHash -or
            (Get-ItemStack $reopened 'atomic:wooden_pickaxe').wear -ne 1 -or
            (Get-FileHash $world).Hash -ne $oldWorld -or
            (Get-FileHash $profile).Hash -ne $profileBefore) {
            throw 'Reopen failed or survival affected creative world/profile'
        }
        Post-Input $again.MainWindowHandle 0x10 0 0
        if (!$again.WaitForExit(8000)) { throw 'Reopened survival did not close' }
        Write-Host 'Play in survival: held mining, sideways log placement and unchanged drop, hand recipes, table placement, pickaxe craft, cobblestone drop, one wear and F5/reopen passed; creative file unchanged.'
        Post-Input $launcher.MainWindowHandle 0x10 0 0
        if (!$launcher.WaitForExit(8000)) { throw 'Launcher did not close before offline test' }

        # A separate candidate process inherits this unreachable loopback proxy only.
        # Nothing changes on the runner or in the real updater configuration.
        $offlineDir = Join-Path $root offline
        New-Item -ItemType Directory $offlineDir | Out-Null
        $active = Join-Path $offlineDir Atomic.exe
        Copy-Item $starterPath $active
        Copy-Item "$root/*.dll" $offlineDir
        $proxy = $env:HTTPS_PROXY
        $noproxy = $env:NO_PROXY
        try {
            $env:HTTPS_PROXY = 'http://127.0.0.1:1'
            $env:NO_PROXY = ''
            $starter = Start-Process $active -WorkingDirectory $offlineDir -PassThru -RedirectStandardError "$root/offline.log"
        } finally {
            $env:HTTPS_PROXY = $proxy
            $env:NO_PROXY = $noproxy
        }
        $offline = Wait-AtomicWindow 'Atomic 0.8.7 #807'
        Wait-UpdateLog "$root/offline.log" 'Atomic update: unavailable'
        # The window title can exist before the first rendered frame.
        Start-Sleep -Seconds 3
        Send-Click $offline.MainWindowHandle 530 585 -Move
        Wait-UpdateLog "$root/offline.log" 'Atomic update: manual check started'
        Wait-UpdateLog "$root/offline.log" 'Atomic update: unavailable' 2
        if ($offline.HasExited) { throw 'Offline update check closed launcher' }
        Write-Host 'The Home update button completed a real repeat check when current and a real retry when offline.'
    }
} finally {
    Get-Process Atomic -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith("$root\") } | Stop-Process -Force
}
