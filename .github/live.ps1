param([switch]$VerifyUpdate)

$ErrorActionPreference = 'Stop'
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $root | Out-Null
$env:LOCALAPPDATA = $env:APPDATA = Join-Path $root data
$integration = $env:ATOMIC_PREVIEW_TEST -eq '1'
if ($VerifyUpdate -and $integration) {throw 'Never pass the preview profile to a stable distribution test'}
$profileDir = if ($integration) {'AtomicIntegration26.4'} else {'Atomic'}
$script:AtomicProcessName = if ($integration) {'Atomic-26.4-Preview'} else {'Atomic'}
$exeName = "$script:AtomicProcessName.exe"
$launcherTitle = if ($integration) {"Atomic Preview 26.4 #$env:ATOMIC_RELEASE_BUILD"} else {'Atomic 0.8.21 #821'}
$updateStore = if ($integration) {'.atomic-integration-26.4-updates'} else {'.atomic-standalone-updates'}
$guardFiles = @{}
if ($integration) {
    # Never point the preview at an existing user's actual data. These are canaries in the disposable CI directory.
    foreach($path in @('Atomic/settings.json','Atomic/standalone/worlds/survival.json','Atomic/standalone/worlds/default.json','Atomic/standalone/client-options.json','.minecraft/saves/test/level.dat')) {
        $p=Join-Path $env:LOCALAPPDATA $path
        [IO.Directory]::CreateDirectory((Split-Path $p)) | Out-Null
        [IO.File]::WriteAllText($p,"untouched:$path")
        $guardFiles[$p]=(Get-FileHash $p).Hash
    }
    $p=Join-Path $root '.atomic-standalone-updates/selection.json'
    [IO.Directory]::CreateDirectory((Split-Path $p)) | Out-Null
    [IO.File]::WriteAllText($p,'{"channel":"stable-do-not-touch"}')
    $guardFiles[$p]=(Get-FileHash $p).Hash
}
$world = Join-Path $env:LOCALAPPDATA "$profileDir/standalone/worlds/default.json"
$profile = Join-Path $env:APPDATA "$profileDir/settings.json"
New-Item -ItemType Directory -Path (Split-Path $world) -Force | Out-Null
Set-Content -Path $profile -Value '{"Nickname":"TestUser","RAM":4096}'
# Keep a floor under the spawn and another block directly under the crosshair.
Set-Content -Path $world -Value '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
$profileBefore = (Get-FileHash $profile).Hash
$worldBefore = (Get-FileHash $world).Hash
$starterPath = Join-Path $root $exeName
$store = Join-Path $root $updateStore
$active = if ($VerifyUpdate) { Join-Path $store "821-$env:EXPECTED_HASH/Atomic.exe" } else { $starterPath }
$active = [IO.Path]::GetFullPath($active)

function Wait-AtomicWindow($title) {
    for ($n = 0; $n -lt 80; $n++) {
        $proc = Get-Process -Name $script:AtomicProcessName -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq $active -and $_.MainWindowTitle -eq $title } |
            Select-Object -First 1
        if ($proc) { return $proc }
        if ($starter.HasExited -and $starter.ExitCode -ne 0) { throw "Starter failed: $($starter.ExitCode)" }
        Start-Sleep 1
    }
    Get-Process -Name $script:AtomicProcessName -ErrorAction SilentlyContinue | Format-Table Id,Path,MainWindowTitle | Out-Host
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
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr target, uint flags);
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


function Hold-Key([IntPtr]$Window,[int]$VK,[int]$Scan,[int]$Ms) {
    $l = ($Scan -shl 16) -bor 1
    Post-Input $Window 256 $VK $l
    Start-Sleep -Milliseconds $Ms
    Post-Input $Window 257 $VK ($l -bor 0xc0000000L)
    Start-Sleep -Milliseconds 250
}
function Start-Client($Launcher) {
    Send-Click $Launcher.MainWindowHandle 314 337 -Move # the visible Home Play button
    $client = Wait-AtomicWindow 'Atomic Client · Main menu'
    Start-Sleep -Milliseconds 1250
    return $client
}
function Get-MarkerCount([string]$Marker) {
    return [regex]::Matches([string](Get-Content -Raw "$root/start.log"),[regex]::Escape($Marker)).Count
}
function Send-MenuClick([IntPtr]$Window,[double]$X,[double]$Y,[int]$Scale=100) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No menu client rectangle'}
    $fit=[Math]::Max(.01,[Math]::Min(($rect.Right-12)/480,($rect.Bottom-12)/340))
    $k=[Math]::Min(1.95,$fit*.865*$Scale/100)
    $dx=[int][Math]::Round(($rect.Right-480*$k)/2+$k*$X)
    $dy=[int][Math]::Round(($rect.Bottom-340*$k)/2+$k*$Y)
    Send-Click $Window $dx $dy -Move
}
function Open-MenuPage([IntPtr]$Window,[double]$X,[double]$Y,[string]$Name,[int]$Scale=100) {
    $m="Atomic client menu screen: $Name"
    $n=Get-MarkerCount $m
    Send-MenuClick $Window $X $Y $Scale
    Wait-UpdateLog "$root/start.log" $m ($n+1)
}
function Select-World([IntPtr]$Window,[int]$Mode) {
    Open-MenuPage $Window 240 163 'Solo'
    $marker='Atomic client world: '+(@('Creative','Survival','MinePractice')[$Mode-1])
    $n=Get-MarkerCount $marker
    switch ($Mode) {
        1 {Send-MenuClick $Window 136 92}
        2 {Send-MenuClick $Window 344 92}
        3 {Send-MenuClick $Window 136 127}
        default {throw 'Unsupported test world'}
    }
    Wait-UpdateLog "$root/start.log" $marker ($n+1)
    Start-Sleep -Milliseconds 1250
}
function Close-Game([IntPtr]$Window,$Game,[switch]$QuitButton,[int]$Scale=100) {
    $ready='Atomic launcher: game process ended; Play ready'
    $n=Get-MarkerCount $ready
    if ($QuitButton) {Send-MenuClick $Window 293 280 $Scale}
    else {Post-Input $Window 0x10 0 0}
    if (!$Game.WaitForExit(8000)) {throw 'Client did not close'}
    Wait-UpdateLog "$root/start.log" $ready ($n+1)
    # The event precedes the next presentation of the enabled launcher button.
    Start-Sleep -Milliseconds 350
}
function Save-ClientScreenshot([IntPtr]$Window,[string]$Name,[switch]$RequireSyntheticOre,[switch]$RequireSyntheticCube,[switch]$RequireCreativeText) {
    $bmp=$null; $gfx=$null
    try {
        Add-Type -AssemblyName System.Drawing
        $r=[AtomicInput+Rect]::new()
        if (![AtomicInput]::GetClientRect($Window,[ref]$r) -or $r.Right -lt 100 -or $r.Bottom -lt 100) {
            if ($RequireSyntheticOre -or $RequireSyntheticCube -or $RequireCreativeText) {throw 'Could not read the render witness window dimensions'}
            return
        }
        $bmp=[Drawing.Bitmap]::new($r.Right,$r.Bottom)
        $gfx=[Drawing.Graphics]::FromImage($bmp)
        $dc=$gfx.GetHdc()
        try {
            # Capture only the game HWND, never the runner desktop or other apps.
            $painted=[AtomicInput]::PrintWindow($Window,$dc,3) # CLIENTONLY | RENDERFULLCONTENT
        } finally { $gfx.ReleaseHdc($dc) }
        $palette=[System.Collections.Generic.HashSet[int]]::new()
        for ($y=12;$y -lt $bmp.Height-10;$y+=19) {
            for ($x=12;$x -lt $bmp.Width-10;$x+=23) {
                $null=$palette.Add($bmp.GetPixel($x,$y).ToArgb())
            }
        }
        if (!$painted -or ($palette.Count -lt 14 -and !$RequireSyntheticCube)) {
            if ($RequireSyntheticOre -or $RequireSyntheticCube -or $RequireCreativeText) {throw 'Could not read an authentic client frame'}
            Write-Host "Windows captured no useful pixels for $Name; GUI action tests still run."
            return
        }
        if ($RequireSyntheticOre) {
            # No real texture pack participates: the fixture places a unique
            # magenta block in the scene. The original stone tint is not magenta.
            $count=0
            for ($y=65;$y -lt $bmp.Height-60;$y+=4) {
                for ($x=35;$x -lt $bmp.Width-35;$x+=4) {
                    $c=$bmp.GetPixel($x,$y)
                    if ($c.R -gt 146 -and $c.G -lt 65 -and $c.B -gt 128) { $count++ }
                }
            }
            if ($count -lt 15) {throw "Local pack pixels were not visible in the actual game frame: $count witnesses"}
            Write-Host "Synthetic 32px ore texture visible in the game frame: $count magenta samples."
        }
        if ($RequireSyntheticCube) {
            # The cyan key exists only on the synthetic full-cube PNG. HUD
            # and palette pixels are excluded; the modal has already closed.
            $count=0
            for ($y=65;$y -lt $bmp.Height-95;$y+=4) {
                for ($x=35;$x -lt $bmp.Width-35;$x+=4) {
                    $c=$bmp.GetPixel($x,$y)
                    if ($c.R -lt 65 -and $c.G -gt 135 -and $c.B -gt 145) {$count++}
                }
            }
            if ($count -lt 15) {throw "Shared cube pixels were not visible in the real world frame: $count witnesses"}
            Write-Host "Synthetic shared cube visible: $count cyan world samples."
        }
        if ($RequireCreativeText) {
            # Native Russian heading witness. The rejected candidate's missing
            # glyphs had 10 identical-height ink columns/groups; the known
            # Cyrillic face has real ascenders and short glyphs. The paired
            # predicate proves this visible heading is not a row of tofu.
            if ($bmp.Width -ne 1000 -or $bmp.Height -ne 680) {throw 'Unexpected Russian heading witness dimensions'}
            $s=[Math]::Min(2.0,[Math]::Min($bmp.Width/416.0,$bmp.Height/464.0))
            $x=($bmp.Width-384.0*$s)/2.0
            $y=($bmp.Height-432.0*$s)/2.0
            $left=[int][Math]::Floor($x+34.0*$s)
            $right=[int][Math]::Floor($x+354.0*$s)
            $top=[int][Math]::Floor($y+6.0*$s)
            $bottom=[int][Math]::Floor($y+34.0*$s)
            $inkGroups=[System.Collections.Generic.List[int]]::new()
            $first=$bottom; $last=-1
            for ($ix=$left;$ix -le $right;$ix++) {
                $has=$false
                if ($ix -lt $right) {
                    for ($iy=$top;$iy -lt $bottom;$iy++) {
                        $c=$bmp.GetPixel($ix,$iy)
                        if ($c.R -gt 170 -and $c.G -gt 170 -and $c.B -gt 170) {
                            $has=$true
                            $first=[Math]::Min($first,$iy)
                            $last=[Math]::Max($last,$iy)
                        }
                    }
                }
                if (!$has -and $last -ge $first) {
                    $inkGroups.Add($last-$first+1)
                    $first=$bottom; $last=-1
                }
            }
            $range=($inkGroups | Measure-Object -Minimum -Maximum)
            $spread=$range.Maximum-$range.Minimum
            if ($inkGroups.Count -lt 12 -or $spread -lt 4) {
                throw "Unreadable Creative heading (missing glyphs): $($inkGroups.Count) distinct ink groups, height spread $spread px"
            }
            Write-Host "Russian Creative heading rendered with varied glyphs: $($inkGroups.Count) ink groups, height spread $spread px."
        }
        $target=Join-Path $env:RUNNER_TEMP 'Atomic-821-menu-shots'
        New-Item -ItemType Directory -Force $target|Out-Null
        $bmp.Save((Join-Path $target "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
        Write-Host "Captured Windows client $Name"
    } catch {
        if ($RequireSyntheticOre -or $RequireSyntheticCube -or $RequireCreativeText) {throw}
        Write-Host "Optional native screenshot unavailable for ${Name}: $($_.Exception.Message)"
    }
    finally {if ($gfx) {$gfx.Dispose()}; if ($bmp) {$bmp.Dispose()}}
}
function Open-Resources([IntPtr]$Window) {
    Open-MenuPage $Window 187 280 'Settings'
    Open-MenuPage $Window 344 162 'Packs'
}
function Test-LocalPacks($Game,$Launcher) {
    $directory=Join-Path $env:LOCALAPPDATA "$profileDir/standalone/resourcepacks"
    $canonical=Join-Path $directory 'Faithful 32x - 26.3.zip'
    $mw=$Game.MainWindowHandle
    $missing=Get-MarkerCount 'Atomic resources: Missing 0/12'
    Open-Resources $mw
    Wait-UpdateLog "$root/start.log" 'Atomic resources: Missing 0/12' ($missing+1)
    if (!(Test-Path $directory -PathType Container)) {throw 'The game did not create its own packs folder'}
    Save-ClientScreenshot $mw 'Atomic-821-packs-missing-ru'
    # Do not let an external Explorer window interfere with repeated Play,
    # package replacement and exact pixel tests. Its real click is below.
    Send-Key $mw 27 0x01
    Send-Key $mw 27 0x01
    Close-Game $mw $Game -QuitButton
    Set-Content -LiteralPath $canonical -Value 'not a ZIP, synthetic diagnostic only'
    $badHash=(Get-FileHash $canonical).Hash
    $n=Get-MarkerCount 'Atomic resources: Invalid 0/12'
    $bad=Start-Client $Launcher
    $bw=$bad.MainWindowHandle
    Wait-UpdateLog "$root/start.log" 'Atomic resources: Invalid 0/12' ($n+1)
    Select-World $bw 1
    if ($integration) {Wait-UpdateLog "$root/start.log" 'Atomic game texture: block/coal_ore.png / 64x64 / Own'}
    else {Wait-UpdateLog "$root/start.log" 'Atomic game texture: block/coal_ore.png / 16x16 / LicensedDonor'}
    if ((Get-FileHash $canonical).Hash -ne $badHash -or (Get-FileHash $world).Hash -ne $worldBefore) {
        throw 'Invalid package blocked play or changed existing files'
    }
    Close-Game $bw $bad

    python tools/synthetic_pack_810.py $directory partial | Out-Host
    if ($LASTEXITCODE) {throw 'Could not generate independent resource fixture'}
    $partialHash=(Get-FileHash $canonical).Hash
    $fixture=Join-Path (Split-Path $world) 'created/world-0002'
    New-Item -ItemType Directory $fixture | Out-Null
    Set-Content -LiteralPath (Join-Path $fixture 'meta.json') -Value '{"version":1,"name":"Resource QA","mode":"creative"}'
    $fixtureSave=Join-Path $fixture 'world.json'
    # Ore in view (at z=2) and standard soil under the player (at z=5).
    Set-Content -LiteralPath $fixtureSave -Value '{"version":2,"blocks":[[0,0,5],[0,0,2],[-1,0,2],[1,0,2],[-2,0,2]],"materials":[[[0,0,2],"coal_ore"],[[-1,0,2],"iron_ore"],[[1,0,2],"crafting_table"],[[-2,0,2],"cobblestone"]]}'
    $partial=Start-Client $Launcher
    $pw=$partial.MainWindowHandle
    Wait-UpdateLog "$root/start.log" 'Atomic resources: Partial 10/12 rejected=1'
    Open-Resources $pw
    Save-ClientScreenshot $pw 'Atomic-821-packs-partial-ru'
    Send-Key $pw 27 0x01
    Send-Key $pw 27 0x01
    Open-MenuPage $pw 240 163 'Solo'
    $n=Get-MarkerCount 'Atomic client world: Creative'
    Send-MenuClick $pw 136 162 # the independent named Resource QA world
    Wait-UpdateLog "$root/start.log" 'Atomic client world: Creative' ($n+1)
    foreach ($key in @('block/coal_ore','block/iron_ore','block/crafting_table_top','block/crafting_table_front','block/crafting_table_side','item/wooden_pickaxe')) {
        Wait-UpdateLog "$root/start.log" "Atomic game texture: $key.png / 32x32 / LocalPack"
    }
    if ($integration) {Wait-UpdateLog "$root/start.log" 'Atomic GUI texture upload: block/cobblestone.png 64x64 rgba=1b7de9724ad8d49aca53c5773c177a645f10686ee187e884c57333b5a4da6633'}
    else {Wait-UpdateLog "$root/start.log" 'Atomic game texture: block/cobblestone.png / 16x16 / Placeholder'}
    Start-Sleep -Milliseconds 750
    Save-ClientScreenshot $pw 'Atomic-821-synthetic-ore-render' -RequireSyntheticOre
    $save=Save-And-Read $pw $fixtureSave
    if ($save.blocks.Count -ne 5 -or $save.materials.Count -ne 4 -or (Get-FileHash $canonical).Hash -ne $partialHash) {
        throw 'Texture rendering altered the covered blocks or source package'
    }
    Close-Game $pw $partial

    python tools/synthetic_pack_810.py $directory full --minerals | Out-Host
    if ($LASTEXITCODE) {throw 'Could not generate full recovery fixture'}
    $ready=Start-Client $Launcher
    $rw=$ready.MainWindowHandle
    Wait-UpdateLog "$root/start.log" 'Atomic resources: Active 12/12 rejected=0'
    Open-Resources $rw
    Wait-UpdateLog "$root/start.log" 'Atomic resources: supplemental mineral PNGs 3'
    Save-ClientScreenshot $rw 'Atomic-821-packs-active-ru'
    Send-Key $rw 27 0x01
    Send-Key $rw 27 0x01
    if ((Get-FileHash $world).Hash -ne $worldBefore -or (Get-FileHash $profile).Hash -ne $profileBefore) {
        throw 'Pack tests touched the existing world or launcher profile'
    }
    Write-Host 'Local pack GUI: no package, corrupt package with playable fallback, automatic partial application, canonical priority, exact drawable pixels, file unchanged, successful reload and preserved existing profile/world.'
    return $ready
}
function Select-MenuPreference([IntPtr]$Window,[double]$X,[double]$Y,[int]$InputScale,[string]$Path,[string]$Language,[int]$Fov,[int]$OutputScale) {
    # Don't compute the next click's position (or read the result) against
    # the previous frame. Every click must persist its expected user setting.
    $preset=if ($Language -eq 'ru') {'Ru'} else {'En'}
    $m="Atomic client menu prefs: $preset $Fov $OutputScale"
    $n=Get-MarkerCount $m
    Send-MenuClick $Window $X $Y $InputScale
    try {Wait-UpdateLog "$root/start.log" $m ($n+1)} catch {
        $current=Get-Content -Raw $Path
        throw "Click at [$X,$Y] scale=$InputScale did not persist $Language/$Fov/$OutputScale. Last stored options: $current"
    }
    $actual=Get-Content -Raw $Path | ConvertFrom-Json
    if ($actual.language -ne $Language -or $actual.fov -ne $Fov -or $actual.menuScale -ne $OutputScale) {
        throw "Persisted option differs: expected $Language/$Fov/$OutputScale; found $($actual.language)/$($actual.fov)/$($actual.menuScale)"
    }
}
function Test-NewMenu($Game,$Launcher) {
    $mw=$Game.MainWindowHandle
    $prefs=Join-Path $env:LOCALAPPDATA "$profileDir/standalone/client-options.json"
    if (Test-Path $prefs) {throw 'Opening title wrote game options without consent'}
    if (![AtomicInput]::SetWindowPos($mw,[IntPtr]::Zero,0,0,1280,720,0x16)) {throw 'Could not size native title'}
    Start-Sleep -Milliseconds 500
    Save-ClientScreenshot $mw 'Atomic-821-title-ru'
    $initial=Get-MarkerCount 'Atomic client menu screen:'
    Send-MenuClick $mw 240 237 # visibly disabled Realms
    if ((Get-MarkerCount 'Atomic client menu screen:') -ne $initial) {throw 'Realms unexpectedly navigated'}
    Open-MenuPage $mw 240 200 'Multiplayer'
    Send-MenuClick $mw 344 92 # join server unavailable
    Send-MenuClick $mw 240 314 # real Done
    Open-MenuPage $mw 365 280 'Accessibility'
    Send-Key $mw 27 0x01
    Open-MenuPage $mw 115 280 'Language'
    Send-MenuClick $mw 344 92 # English, reached from title shortcut
    Wait-UpdateLog "$root/start.log" 'Atomic client menu prefs: En 45 100'
    Send-Key $mw 27 0x01
    Open-MenuPage $mw 187 280 'Settings'
    if (![AtomicInput]::SetWindowPos($mw,[IntPtr]::Zero,0,0,1920,1080,0x16)) {throw 'Could not size native settings'}
    Start-Sleep -Milliseconds 500
    Save-ClientScreenshot $mw 'Atomic-821-options-en'
    Send-Key $mw 9 0x0f # Tab takes first enabled control, Video
    Send-Key $mw 39 0x14d # Extended Right arrow, not numpad 6
    Send-Key $mw 13 0x1c # Enter opens Sound
    Wait-UpdateLog "$root/start.log" 'Atomic client menu screen: Sounds'
    Send-Key $mw 27 0x01
    $sections=@(
        @(136,127,'Controls'),@(344,127,'Language'),@(136,162,'Accessibility'),@(344,162,'Packs'),
        @(136,197,'Appearance'),@(344,197,'Chat'),@(136,232,'Online'),@(344,232,'Telemetry'),
        @(136,267,'LocalRules')
    )
    foreach ($section in $sections) {
        Open-MenuPage $mw $section[0] $section[1] $section[2]
        if ($integration -and $section[2] -eq 'Controls') {
            # Fresh candidate only. Do not edit the installed historical EXEs or their tests.
            $count=Get-MarkerCount 'Atomic client controls: opened'
            Send-MenuClick $mw 136 92
            Wait-UpdateLog "$root/start.log" 'Atomic client controls: opened' ($count+1)
            $count=Get-MarkerCount 'Atomic client controls: edit key.inventory (applied)'
            Send-MenuClick $mw 344 197 # action 7: Inventory
            Send-Key $mw 73 0x17 # physical I
            Wait-UpdateLog "$root/start.log" 'Atomic client controls: edit key.inventory (applied)' ($count+1)
            $bindingPrefs=Join-Path (Split-Path $prefs) 'client-bindings.json'
            $savedBinds=(Get-Content -Raw -LiteralPath $bindingPrefs | ConvertFrom-Json)
            if ($savedBinds.version -ne 1 -or $savedBinds.bindings.'key.inventory' -cne 'key.keyboard.i') {throw 'Native keybind was not saved'}
            Send-MenuClick $mw 136 267 # reset all
            $savedBinds=(Get-Content -Raw -LiteralPath $bindingPrefs | ConvertFrom-Json)
            if ($savedBinds.bindings.PSObject.Properties.Name) {throw 'Reset did not restore vanilla defaults'}
            Send-MenuClick $mw 240 314 # close key editor; continue original controls page checks
        }
        Send-MenuClick $mw 240 314
    }
    Open-MenuPage $mw 136 92 'Graphics'
    Send-MenuClick $mw 136 92 # FOV
    Send-MenuClick $mw 344 92 # menu scale
    Wait-UpdateLog "$root/start.log" 'Atomic client menu prefs: En 50 115'
    $p=Get-Content -Raw $prefs|ConvertFrom-Json
    if ($p.language -ne 'en' -or $p.fov -ne 50 -or $p.menuScale -ne 115) {throw 'Options did not persist actual settings'}
    $hash=(Get-FileHash $prefs).Hash
    if (![AtomicInput]::SetWindowPos($mw,[IntPtr]::Zero,0,0,550,420,0x16)) {throw 'Could not resize menu'}
    Start-Sleep -Milliseconds 500
    Save-ClientScreenshot $mw 'Atomic-821-video-small-en'
    Send-MenuClick $mw 136 127 115 # disabled VSync
    if ((Get-FileHash $prefs).Hash -ne $hash) {throw 'Disabled VSync updated preferences'}
    Send-MenuClick $mw 240 314 115 # Done remains reachable in small window
    Send-Key $mw 27 0x01
    Open-MenuPage $mw 240 163 'Solo' 115
    Open-MenuPage $mw 344 127 'Create' 115
    Send-MenuClick $mw 136 92 115
    foreach ($ch in 'Menu Sample'.ToCharArray()) { Post-Input $mw 0x102 ([int]$ch) 1 }
    Start-Sleep -Milliseconds 500
    Send-Key $mw 13 0x1c # accept name
    Send-MenuClick $mw 344 92 115 # actual Survival mode
    $namedRoot=Join-Path (Split-Path $world) 'created/world-0001'
    $namedGeoReady=Get-MarkerCount 'Atomic GUI ordinary frame ready: geology v16'
    Send-MenuClick $mw 136 232 115 # Create
    Wait-UpdateLog "$root/start.log" 'Atomic client camera FOV: 50'
    Wait-UpdateLog "$root/start.log" 'Atomic client world: Survival'
    $meta=Get-Content -Raw (Join-Path $namedRoot 'meta.json')|ConvertFrom-Json
    if ($meta.name -ne 'Menu Sample' -or $meta.mode -ne 'survival') {throw ("Name/mode was not applied to the separate created world: found name '{0}', mode '{1}'" -f $meta.name,$meta.mode)}
    if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
        Wait-UpdateLog "$root/start.log" 'Atomic GUI ordinary frame ready: geology v16' ($namedGeoReady+1)
    }
    $namedPath=Join-Path $namedRoot 'world.json'
    $stamp=(Save-And-Read $mw $namedPath)
    if (!$stamp.world -or $stamp.slots.Count -ne 9) {throw 'Named survival world not playable'}
    if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
        Assert-InitialGeologyRoster264 (Get-FreshGeologyRoster264 $stamp)
    }
    Send-Key $mw 27 0x01
    Wait-UpdateLog "$root/start.log" 'Atomic client pause screen: Pause'
    Send-MenuClick $mw 344 92 115 # World Options entry under Pause
    Wait-UpdateLog "$root/start.log" 'Atomic client pause screen: WorldOptions'
    Send-MenuClick $mw 136 197 115 # World Multiplayer
    Wait-UpdateLog "$root/start.log" 'Atomic client pause screen: WorldMultiplayer'
    Send-Key $mw 27 0x01
    Wait-UpdateLog "$root/start.log" 'Atomic client pause screen: WorldOptions' 2
    Send-MenuClick $mw 240 314 115
    Wait-UpdateLog "$root/start.log" 'Atomic client pause screen: Pause' 2
    Send-Key $mw 13 0x1c # Save and Quit to Title
    Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned'
    $namedHash=(Get-FileHash $namedPath).Hash
    if ((Get-FileHash $world).Hash -ne $worldBefore -or (Get-FileHash $profile).Hash -ne $profileBefore) {throw 'Menu/creation changed the existing world or launcher profile'}
    Close-Game $mw $Game -QuitButton -Scale 115
    $reopened=Start-Client $Launcher
    $rw=$reopened.MainWindowHandle
    if ($reopened.Id -eq $Game.Id) {throw 'Quit / second Play did not restart the child'}
    Wait-UpdateLog "$root/start.log" 'Atomic client menu prefs: En 50 115' 2
    Open-MenuPage $rw 240 163 'Solo' 115
    $n=Get-MarkerCount 'Atomic client world: Survival'
    $namedGeoReady=Get-MarkerCount 'Atomic GUI ordinary frame ready: geology v16'
    Send-MenuClick $rw 136 162 115 # first created world, not a template
    Wait-UpdateLog "$root/start.log" 'Atomic client world: Survival' ($n+1)
    if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
        Wait-UpdateLog "$root/start.log" 'Atomic GUI ordinary frame ready: geology v16' ($namedGeoReady+1)
    }
    $null=Save-And-Read $rw $namedPath
    if ((Get-FileHash $namedPath).Hash -ne $namedHash) {throw 'Named world did not reopen unchanged'}
    Send-Key $rw 27 0x01
    Send-Key $rw 13 0x1c
    Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' 2
    Open-MenuPage $rw 115 280 'Language' 115
    Select-MenuPreference $rw 136 92 115 $prefs 'ru' 50 115
    Send-Key $rw 27 0x01
    Open-MenuPage $rw 187 280 'Settings' 115
    Open-MenuPage $rw 136 92 'Graphics' 115
    Select-MenuPreference $rw 344 92 115 $prefs 'ru' 50 85
    Select-MenuPreference $rw 344 92 85 $prefs 'ru' 50 100
    foreach ($fov in @(60,70,80,90,100,110,30,40,45)) {
        Select-MenuPreference $rw 136 92 100 $prefs 'ru' $fov 100
    }
    $defaults=Get-Content -Raw $prefs|ConvertFrom-Json
    if ($defaults.language -ne 'ru' -or $defaults.fov -ne 45 -or $defaults.menuScale -ne 100) {throw 'Options did not restore expected defaults'}
    Send-Key $rw 27 0x01
    Send-Key $rw 27 0x01
    Write-Host 'Native 821 GUI: real title/solo/create/settings clicks, RU/EN persisted, FOV/scale persisted, disabled controls no-op, tab/arrow/enter, nested Done/Esc, named survival creation and reopen, Quit + repeated Play.'
    return $reopened
}
function Choose-Item([IntPtr]$Window,$Doc,[string]$Id) {
    for ($i=0; $i -lt 9; $i++) {
        if ($Doc.slots[$i] -and $Doc.slots[$i].item -eq $Id) {
            Send-Key $Window (49+$i) (2+$i)
            return
        }
    }
    throw "No inventory slot for $Id"
}
function Assert-Count($Doc,[string]$Id,[int]$Expected) {
    $found = @($Doc.slots | Where-Object { $_ -and $_.item -eq $Id })
    $count = if ($found.Count -eq 0) {0} else {($found | Measure-Object -Property count -Sum).Sum}
    if ($count -ne $Expected) { throw "Expected $Expected ${Id}: found $count (slots $($Doc.slots | ConvertTo-Json -Compress))" }
}

function Click-FurnaceAction([IntPtr]$Window,[int]$Ordinal) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No furnace client rectangle'}
    $k=[Math]::Max(.25,[Math]::Min(1.0,[Math]::Min(($rect.Right-16)/540,($rect.Bottom-16)/292)))
    $x=[int][Math]::Round($rect.Right/2)
    $y=[int][Math]::Round(($rect.Bottom-292*$k)/2+(103+33*$Ordinal+14.5)*$k)
    Send-Click $Window $x $y -Move
}
function Assert-FurnaceClick([IntPtr]$Window,[int]$Ordinal,[string]$Transfer) {
    $marker="Atomic furnace: transferred $Transfer"
    $before=Get-MarkerCount $marker
    Click-FurnaceAction $Window $Ordinal
    Wait-UpdateLog "$root/start.log" $marker ($before+1)
}
function Test-NewFurnace($Launcher,[string]$Mine,[string]$MineBefore) {
    # Old Ore practice was already played and re-opened normally above.
    # This independent v2 QA world is restored in finally and only supplies
    # already gathered basic ingredients. No pre-placed furnace or saved progress.
    $original=[IO.File]::ReadAllBytes($Mine)
    $backup=Join-Path (Split-Path $Mine) 'mine-practice.pre-furnace-v3.json'
    if (Test-Path $backup) {throw 'The old Ore practice unexpectedly created a furnace backup'}
    try {
        $raw='{"version":2,"world":{"version":2,"blocks":[[0,0,2],[0,0,5]],"materials":[[[0,0,2],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":8,"wear":0},{"item":"atomic:raw_iron","count":1,"wear":0},{"item":"atomic:coal","count":1,"wear":0},null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($Mine,$raw)
        $fixtureHash=(Get-FileHash $Mine).Hash
        $smelt=Start-Client $Launcher
        $sw=$smelt.MainWindowHandle
        Select-World $sw 3
        Send-Key $sw 13 0x1c # capture; default crosshair points at the fixture workbench
        Send-Key $sw 69 0x12
        Send-Key $sw 54 0x07 # the real sixth workbench recipe
        Wait-UpdateLog "$root/start.log" 'Atomic furnace: crafted'
        $crafted=Save-And-Read $sw $Mine
        Assert-Count $crafted 'atomic:cobblestone' 0
        Assert-Count $crafted 'atomic:furnace' 1
        if ($crafted.version -ne 3 -or (Get-FileHash $backup).Hash -ne $fixtureHash) {
            throw 'Furnace inventory migrated without a byte-exact old copy'
        }
        Send-Key $sw 69 0x12
        Choose-Item $sw $crafted 'atomic:furnace'
        Send-Click $sw 0 0 -Right
        $placed=Save-And-Read $sw $Mine
        Assert-Count $placed 'atomic:furnace' 0
        if (@($placed.world.materials | Where-Object { $_[1] -eq 'furnace' }).Count -ne 1 -or $placed.furnaces.Count -ne 1) {
            throw 'Furnace did not place with its companion state'
        }
        $opens=Get-MarkerCount 'Atomic furnace: opened'
        Send-Key $sw 69 0x12
        Wait-UpdateLog "$root/start.log" 'Atomic furnace: opened' ($opens+1)
        # Exercise all five real controls. Verify the return routes before
        # both inputs are loaded together so fuel cannot ignite on the way.
        Assert-FurnaceClick $sw 0 'RawIron into=true'
        Assert-FurnaceClick $sw 3 'RawIron into=false'
        Assert-FurnaceClick $sw 1 'Coal into=true'
        Assert-FurnaceClick $sw 4 'Coal into=false'
        $returned=Save-And-Read $sw $Mine
        Assert-Count $returned 'atomic:raw_iron' 1
        Assert-Count $returned 'atomic:coal' 1
        if ($returned.furnaces[0][1].burn -ne 0) {throw 'Unused fuel burned without iron'}
        Assert-FurnaceClick $sw 0 'RawIron into=true'
        Assert-FurnaceClick $sw 1 'Coal into=true'
        $burning=Save-And-Read $sw $Mine
        if ($burning.furnaces.Count -ne 1) {throw 'F5 lost station state'}
        $f=$burning.furnaces[0][1]
        if ($f.input -ne 1 -or $f.fuel -ne 0 -or $f.output -ne 0 -or $f.cook -le 0 -or $f.cook -ge 200 -or $f.burn -le 0) {
            throw 'F5 did not capture active, partial raw-iron smelting'
        }
        $burningHash=(Get-FileHash $Mine).Hash
        Save-ClientScreenshot $sw 'Atomic-821-furnace'
        Close-Game $sw $smelt
        $resume=Start-Client $Launcher
        $rw=$resume.MainWindowHandle
        Select-World $rw 3
        if ((Get-FileHash $Mine).Hash -ne $burningHash) {throw 'Reopening reset or rewrote the world before F5'}
        $opens=Get-MarkerCount 'Atomic furnace: opened'
        Send-Key $rw 69 0x12 # available even before grabbing cursor
        Wait-UpdateLog "$root/start.log" 'Atomic furnace: opened' ($opens+1)
        Wait-UpdateLog "$root/start.log" 'Atomic furnace: produced 1'
        Assert-FurnaceClick $rw 2 'Ingot into=false'
        $done=Save-And-Read $rw $Mine
        Assert-Count $done 'atomic:iron_ingot' 1
        Assert-Count $done 'atomic:raw_iron' 0
        Assert-Count $done 'atomic:coal' 0
        if ($done.furnaces[0][1].output -ne 0 -or (Get-FileHash $backup).Hash -ne $fixtureHash) {
            throw 'Furnace duplicated output or rewrote the pre-migration backup'
        }
        Close-Game $rw $resume
        Write-Host 'Native 821 furnace: crafted with 8 cobblestones, placed, loaded via real mouse, partially saved by F5, resumed after ordinary Play, produced and returned one iron ingot; exact legacy bytes retained.'
    } finally {
        [IO.File]::WriteAllBytes($Mine,$original)
        if ((Get-FileHash $Mine).Hash -ne $MineBefore) {throw 'Furnace fixture isolated world restore failed'}
    }
}

function Grid-NativeCell([IntPtr]$Window,[int]$Ordinal,[switch]$Clear) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No grid client rectangle'}
    $k=[Math]::Max(.25,[Math]::Min(1.0,[Math]::Min(($rect.Right-16)/560,($rect.Bottom-16)/300)))
    $cx=[int][Math]::Round(($rect.Right-560*$k)/2+(48+69*($Ordinal%3))*$k)
    $cy=[int][Math]::Round(($rect.Bottom-300*$k)/2+(102+69*[Math]::Floor($Ordinal/3))*$k)
    Send-Click $Window $cx $cy -Move -Right:$Clear
}
function Grid-NativeAction([IntPtr]$Window,[double]$X,[double]$Y) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No grid client rectangle'}
    $k=[Math]::Max(.25,[Math]::Min(1.0,[Math]::Min(($rect.Right-16)/560,($rect.Bottom-16)/300)))
    Send-Click $Window ([int][Math]::Round(($rect.Right-560*$k)/2+$X*$k)) ([int][Math]::Round(($rect.Bottom-300*$k)/2+$Y*$k)) -Move
}
function Test-ReservedGrid($Launcher,[string]$Mine,[string]$MineBefore) {
    $original=[IO.File]::ReadAllBytes($Mine)
    try {
        $raw='{"version":2,"world":{"version":2,"blocks":[[0,0,2],[0,0,5]],"materials":[[[0,0,2],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":8,"wear":0},null,null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($Mine,$raw)
        $fixtureHash=(Get-FileHash $Mine).Hash
        $client=Start-Client $Launcher
        $gw=$client.MainWindowHandle
        Select-World $gw 3
        Send-Key $gw 69 0x12
        $rect=[AtomicInput+Rect]::new()
        if (![AtomicInput]::GetClientRect($gw,[ref]$rect)) {throw 'Could not position the new workbench button'}
        $w=[Math]::Min(588,[Math]::Max(140,$rect.Right-20))
        $x=($rect.Right-$w)/2
        $y=[Math]::Max(0,($rect.Bottom-285)/2)
        $opened=Get-MarkerCount 'Atomic crafting grid: opened'
        Send-Click $gw ([int]($x+[Math]::Max($w-137,95)+64)) ([int]($y+18)) -Move
        Wait-UpdateLog "$root/start.log" 'Atomic crafting grid: opened' ($opened+1)
        Send-Key $gw 57 0x0a # vacant hotbar slot must not furnish ingredients
        Send-Key $gw 32 0x39
        Send-Key $gw 49 0x02 # real hotbar ingredient selection
        Grid-NativeAction $gw 392 105 # recipe picker -> Furnace
        Send-Key $gw 32 0x39 # first cell via keyboard
        Send-Key $gw 9 0x0f # Tab changes the focused cell
        Send-Key $gw 32 0x39
        Send-Key $gw 46 0x153 # Delete clears the focused cell
        for ($c=1;$c -le 7;$c++) { Grid-NativeCell $gw $c }
        Grid-NativeCell $gw 8 # ninth unit cannot be reserved
        Grid-NativeAction $gw 390 152 # wrong pattern; no material touched
        $notCrafted=Save-And-Read $gw $Mine
        Assert-Count $notCrafted 'atomic:cobblestone' 8
        Assert-Count $notCrafted 'atomic:furnace' 0
        if ($notCrafted.version -ne 2) {throw 'Invalid grid mutated save version'}
        Send-Key $gw 27 0x01 # cancel reservation without changing inventory
        Send-Key $gw 69 0x12
        Send-Key $gw 71 0x22 # G keyboard alternate to open grid
        Wait-UpdateLog "$root/start.log" 'Atomic crafting grid: opened' ($opened+2)
        Send-Key $gw 75 0x25 # K picker, initial stone -> furnace
        foreach ($c in @(0,1,2,3,4,5,6,7)) { Grid-NativeCell $gw $c }
        Grid-NativeCell $gw 4 -Clear # real opposite-button erase
        Grid-NativeCell $gw 8
        Save-ClientScreenshot $gw 'Atomic-821-crafting-grid'
        Send-Key $gw 13 0x1c # commit, buttons can also commit through mouse
        Wait-UpdateLog "$root/start.log" 'Atomic crafting grid: crafted Furnace'
        $yes=Save-And-Read $gw $Mine
        Assert-Count $yes 'atomic:cobblestone' 0
        Assert-Count $yes 'atomic:furnace' 1
        if ($yes.version -ne 3) {throw 'Successful grid lost the new item format'}
        $backups = @(Get-ChildItem (Split-Path $Mine) -Filter 'mine-practice.pre-furnace-v3*.json' |
            Where-Object { (Get-FileHash $_.FullName).Hash -eq $fixtureHash })
        if ($backups.Count -lt 1) {throw 'Grid-crafted furnace lacked an exact reversible v2 copy'}
        Close-Game $gw $client
        Write-Host 'Native 821 grid: opened by real click and keyboard, checked a wrong pattern/overbooking and cancel, erased one cell, then consumed exactly eight cobblestones and saved a furnace.'
    } finally {
        [IO.File]::WriteAllBytes($Mine,$original)
        if ((Get-FileHash $Mine).Hash -ne $MineBefore) {throw 'Grid fixture restore failed'}
    }
}

function Practice-Open([IntPtr]$Window) {
    Open-MenuPage $Window 240 163 'Solo'
    $before=Get-MarkerCount 'Atomic crate: room ready'
    Send-MenuClick $Window 86 314 # separate visible Solo footer button
    Wait-UpdateLog "$root/start.log" 'Atomic crate: room ready' ($before+1)
    Start-Sleep -Milliseconds 600
}

function Practice-Cell([IntPtr]$Window,[int]$Ordinal,[switch]$Single) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No practice room rectangle'}
    $fit=[Math]::Min(1.,[Math]::Max(.01,[Math]::Min(($rect.Right-12)/510,($rect.Bottom-12)/320)))
    $x=($rect.Right-510*$fit)/2+$fit*(23.+52.*($Ordinal%9)+24.)
    $y=($rect.Bottom-320*$fit)/2+$fit*(65.+52.*[Math]::Floor($Ordinal/9)+24.)
    Send-Click $Window ([int][Math]::Round($x)) ([int][Math]::Round($y)) -Move -Right:$Single
}

function Practice-Stock($Doc) {
    $inChest=@($Doc.chest.slots | Where-Object { $null -ne $_ })
    $onBar=@($Doc.hotbar | Where-Object { $null -ne $_ })
    $summary=@(($inChest + $onBar) | Group-Object -Property item | Sort-Object Name |
        ForEach-Object { '{0}:{1}' -f $_.Name,($_.Group | Measure-Object -Property count -Sum).Sum })
    return ($summary -join ';')
}

function Test-ContainerPractice($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $path=Join-Path $dir 'crate-practice.json'
    if (Test-Path $path) {throw 'Test crate was already generated'}
    $others=@($world,$profile,(Join-Path $dir 'survival.json'),(Join-Path $dir 'mine-practice.json'))
    $untouched=@{}
    foreach ($other in $others) {
        $untouched[$other]=if (Test-Path $other) {(Get-FileHash $other).Hash} else {$null}
    }
    $demo=Start-Client $Launcher
    $w=$demo.MainWindowHandle
    Practice-Open $w
    if (Test-Path $path) {throw 'Opening room wrote the chest before user action'}
    Send-Key $w 69 0x12
    Wait-UpdateLog "$root/start.log" 'Atomic crate: opened first'
    $initial=Save-And-Read $w $path
    if ($initial.version -ne 1 -or $initial.chest.slots.Count -ne 27 -or $initial.hotbar.Count -ne 9) {throw 'Bad practice chest dimensions'}
    $occupied=@(0..26 | Where-Object { $initial.chest.slots[$_] })
    if (!$occupied.Count) {throw 'Practice chest unexpectedly empty'}
    $stock=Practice-Stock $initial
    if ($stock -notmatch 'minecraft:(bread|iron_ingot|iron_helmet|emerald):') {throw 'No expected Java 26.3 sample item in Atomic'}
    if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-practice-chest-ru'}
    # Click on an empty cell and verify no new transfer or save difference.
    $nil=Get-MarkerCount 'Atomic crate: took '
    $empty=@(0..26 | Where-Object { !$initial.chest.slots[$_] })[0]
    $hash=(Get-FileHash $path).Hash
    Practice-Cell $w $empty
    $null=Save-And-Read $w $path
    if ((Get-MarkerCount 'Atomic crate: took ') -ne $nil -or (Get-FileHash $path).Hash -ne $hash) {throw 'Empty chest slot transferred an item'}
    $first=$occupied[0]
    Practice-Cell $w $first -Single
    Wait-UpdateLog "$root/start.log" "Atomic crate: took 1 from slot $first via mouse"
    $partial=Save-And-Read $w $path
    if ((Practice-Stock $partial) -ne $stock -or @($partial.hotbar | Where-Object { $_ }).Count -ne 1 -or $partial.hotbar[0].count -ne 1) {throw 'Right-click did not transfer exactly one item'}
    $partialDigest=(Get-FileHash $path).Hash
    Close-Game $w $demo
    $second=Start-Client $Launcher
    if ($second.Id -eq $demo.Id) {throw 'Repeated launcher Play did not restart chest room'}
    $w=$second.MainWindowHandle
    Practice-Open $w
    Send-Key $w 69 0x12
    Wait-UpdateLog "$root/start.log" 'Atomic crate: opened existing'
    $partial=Save-And-Read $w $path
    if ((Get-FileHash $path).Hash -ne $partialDigest) {throw 'Chest was rerolled or inventory changed after a real Play/reopen'}
    $slots=@(0..26 | Where-Object { $partial.chest.slots[$_] })
    if (!$slots.Count) {throw 'Expected some remaining loot for keyboard transfer'}
    $first=$slots[0]
    $expected=$partial.chest.slots[$first].count
    Send-Key $w 13 0x1c # overlay focuses first occupied slot; transfer the entire stack
    Wait-UpdateLog "$root/start.log" "Atomic crate: took $expected from slot $first via key"
    $afterKey=Save-And-Read $w $path
    if ($afterKey.chest.slots[$first] -or (Practice-Stock $afterKey) -ne $stock) {throw 'Keyboard transfer lost or duplicated loot'}
    foreach ($i in @(0..26 | Where-Object { $afterKey.chest.slots[$_] })) { Practice-Cell $w $i }
    $emptied=Save-And-Read $w $path
    if (@($emptied.chest.slots | Where-Object { $_ }).Count -or (Practice-Stock $emptied) -ne $stock) {throw 'Remaining mouse transfers did not conserve the starting stock'}
    $final=(Get-FileHash $path).Hash
    Send-Key $w 27 0x01 # close overlay
    Send-Key $w 69 0x12 # reopen empty crate without leaving the room
    Wait-UpdateLog "$root/start.log" 'Atomic crate: opened existing' 2
    $null=Save-And-Read $w $path
    if ((Get-FileHash $path).Hash -ne $final) {throw 'Opening an empty crate generated new loot'}
    foreach ($other in $others) {
        $after=if (Test-Path $other) {(Get-FileHash $other).Hash} else {$null}
        if ($after -ne $untouched[$other]) {throw 'Practice chest changed an unrelated file'}
    }
    Close-Game $w $second
    Write-Host 'Native 821 chest: real Solo entry, initial E, empty click unchanged, right-click one, F5, repeat Play byte-identical, keyboard/remaining mouse transfers conserved loot, and empty reopen never rerolled.'
}

function Slab-Open([IntPtr]$Window) {
    Open-MenuPage $Window 240 163 'Solo'
    $before=Get-MarkerCount 'Atomic slabs: room ready'
    Send-MenuClick $Window 394 314 # visible right-hand Solo footer button
    Wait-UpdateLog "$root/start.log" 'Atomic slabs: room ready' ($before+1)
    Start-Sleep -Milliseconds 650
}
function Slab-Click([IntPtr]$Window,[switch]$Right) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No slab practice client rectangle'}
    Send-Click $Window ([int]($rect.Right/2)) ([int]($rect.Bottom/2)) -Right:$Right
}
function Slab-State($Doc,[string]$Cell) {
    if ($null -eq $Doc) {throw 'No slab save document received'}
    $property=$Doc.PSObject.Properties['slabs']
    if ($null -eq $property) {return ''} # Ordinary Survival omits an empty list.
    if ($null -eq $property.Value -or -not ($property.Value -is [array])) {
        throw 'Malformed slab list'
    }
    $seen=[Collections.Generic.HashSet[string]]::new()
    $result=''
    foreach ($row in $property.Value) {
        if (-not ($row -is [array]) -or $row.Count -ne 2 -or
            -not ($row[0] -is [array]) -or $row[0].Count -ne 3 -or
            -not ($row[1] -is [string]) -or @('bottom','top','double') -cnotcontains $row[1]) {
            throw 'Malformed slab row'
        }
        foreach ($axis in $row[0]) {
            if (-not ($axis -is [int] -or $axis -is [long])) {throw 'Invalid slab coordinate'}
        }
        $coord=$row[0] -join ','
        if (!$seen.Add($coord)) {throw "Slab was duplicated at $coord"}
        if ($coord -eq $Cell) {$result=$row[1]}
    }
    return $result
}
function Test-SlabReaderFixture {
    if ((Slab-State ('{}' | ConvertFrom-Json) '0,1,2') -ne '' -or
        (Slab-State ('{"slabs":[]}' | ConvertFrom-Json) '0,1,2') -ne '' -or
        (Slab-State ('{"slabs":[[[0,1,2],"double"]]}' | ConvertFrom-Json) '0,1,2') -ne 'double') {
        throw 'Slab reader did not preserve omitted, empty and nested save records'
    }
    foreach ($case in @('{"slabs":[null]}','{"slabs":[[[0,1,2],"double"],[[0,1,2],"top"]]}')) {
        $rejected=$false
        try { [void](Slab-State ($case | ConvertFrom-Json) '0,1,2') } catch {$rejected=$true}
        if (!$rejected) {throw 'Slab reader accepted malformed or duplicate state'}
    }
}
function Test-SlabPractice($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $path=Join-Path $dir 'slab-practice.json'
    if (Test-Path $path) {throw 'Slab exercise fixture already exists'}
    $protected=@($world,$profile,(Join-Path $dir 'survival.json'),(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'crate-practice.json'))
    $snap=@{}
    foreach ($p in $protected) {$snap[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    $client=Start-Client $Launcher
    $w=$client.MainWindowHandle
    Slab-Open $w
    if (Test-Path $path) {throw 'Slab exercise wrote a save before F5'}
    $first=Save-And-Read $w $path
    if ($first.kind -ne 'atomic:slab_practice' -or $first.version -ne 1 -or $first.slabs.Count -ne 3 -or
        (Slab-State $first '0,1,2') -ne 'bottom' -or (Slab-State $first '-2,1,2') -ne 'top' -or
        (Slab-State $first '2,1,2') -ne 'double') {throw 'Slab scene has the wrong starting shapes'}
    if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-practice-slabs-ru'}
    Send-Key $w 13 0x1c # focus the game as an ordinary player
    $n=Get-MarkerCount 'Atomic slabs: placed double at [0, 1, 2]'
    Slab-Click $w -Right
    Wait-UpdateLog "$root/start.log" 'Atomic slabs: placed double at [0, 1, 2]' ($n+1)
    $doubled=Save-And-Read $w $path
    if ((Slab-State $doubled '0,1,2') -ne 'double' -or $doubled.slabs.Count -ne 3) {throw 'Right click did not combine in the same cell'}
    $kept=(Get-FileHash $path).Hash
    Close-Game $w $client
    $again=Start-Client $Launcher
    if ($again.Id -eq $client.Id) {throw 'Replay did not start a new process'}
    $w=$again.MainWindowHandle
    Slab-Open $w
    $reopened=Save-And-Read $w $path
    if ((Get-FileHash $path).Hash -ne $kept -or (Slab-State $reopened '0,1,2') -ne 'double') {
        throw 'Game menu reopen did not preserve the slab form and bytes'
    }
    Send-Key $w 13 0x1c
    $n=Get-MarkerCount 'Atomic slabs: removed [0, 1, 2]'
    Slab-Click $w
    Wait-UpdateLog "$root/start.log" 'Atomic slabs: removed [0, 1, 2]' ($n+1)
    $emptied=Save-And-Read $w $path
    if ((Slab-State $emptied '0,1,2') -ne '' -or $emptied.slabs.Count -ne 2) {throw 'Left click did not remove the whole double slab'}
    $n=Get-MarkerCount 'Atomic client menu: returned'
    Send-Key $w 27 0x01 # release pointer
    Send-Key $w 27 0x01 # pause page
    Send-Key $w 13 0x1c # save and return to Title
    Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($n+1)
    Close-Game $w $again
    foreach ($p in $protected) {
        $current=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
        if ($current -ne $snap[$p]) {throw 'Slab practice changed an unrelated file'}
    }
    Write-Host 'Native 821 slabs: actual Solo footer click, no save on entry, initial three forms, real right-click merge and left-click break, F5, exact bytes after repeated Play, pause return and unrelated files unchanged.'
}

function Stair-Open([IntPtr]$Window) {
    Open-MenuPage $Window 240 163 'Solo'
    $before=Get-MarkerCount 'Atomic stairs: room ready'
    Send-MenuClick $Window 240 270 # actual in-game "Practice Stairs" action, separate from slabs
    Wait-UpdateLog "$root/start.log" 'Atomic stairs: room ready' ($before+1)
    Start-Sleep -Milliseconds 650
}
function Stair-State($Doc,[string]$Cell) {
    $rows=@($Doc.stairs | Where-Object { ($_[0] -join ',') -eq $Cell })
    if ($rows.Count -gt 1) {throw "Stair was duplicated at $Cell"}
    if ($rows.Count -eq 1) {return $rows[0][1]}
    return $null
}
function Test-StairPractice($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $path=Join-Path $dir 'stairs-practice.json'
    if (Test-Path $path) {throw 'Stair exercise already has a test save'}
    $protected=@($world,$profile,(Join-Path $dir 'survival.json'),(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'crate-practice.json'),(Join-Path $dir 'slab-practice.json'))
    $snap=@{}
    foreach ($p in $protected) {$snap[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    $client=Start-Client $Launcher
    $w=$client.MainWindowHandle
    Stair-Open $w
    if (Test-Path $path) {throw 'Entering stairs wrote a save without user input'}
    $start=Save-And-Read $w $path
    if ($start.kind -ne 'atomic:stair_practice' -or $start.version -ne 1 -or $start.stairs.Count -ne 3 -or
        (Stair-State $start '0,1,3').half -ne 'bottom' -or (Stair-State $start '-1,1,2').corner -ne 'inner_left' -or
        (Stair-State $start '1,1,2').corner -ne 'outer_right') {throw 'Wrong actual initial staircase scene'}
    if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-practice-stairs-ru'}
    Send-Key $w 13 0x1c
    $n=Get-MarkerCount 'Atomic stairs: placed North Top at [0, 1, 4]'
    Slab-Click $w -Right # common viewport-center click
    Wait-UpdateLog "$root/start.log" 'Atomic stairs: placed North Top at [0, 1, 4]' ($n+1)
    $placed=Save-And-Read $w $path
    $r=Stair-State $placed '0,1,4'
    if ($r.facing -ne 'north' -or $r.half -ne 'top' -or $r.corner -ne 'straight' -or $placed.stairs.Count -ne 4) {
        throw 'Real aim did not place the expected separate top stair'
    }
    $digest=(Get-FileHash $path).Hash
    Close-Game $w $client
    $again=Start-Client $Launcher
    if ($again.Id -eq $client.Id) {throw 'Ordinary Play did not reopen the game'}
    $w=$again.MainWindowHandle
    Stair-Open $w
    $persisted=Save-And-Read $w $path
    if ((Get-FileHash $path).Hash -ne $digest -or (Stair-State $persisted '0,1,4').half -ne 'top') {
        throw 'Saved stair changes did not survive launcher restart and reopen'
    }
    Send-Key $w 13 0x1c
    $n=Get-MarkerCount 'Atomic stairs: removed [0, 1, 4]'
    Slab-Click $w
    Wait-UpdateLog "$root/start.log" 'Atomic stairs: removed [0, 1, 4]' ($n+1)
    $removed=Save-And-Read $w $path
    if ((Stair-State $removed '0,1,4') -or $removed.stairs.Count -ne 3) {throw 'Real left click failed to remove the exact top stair'}
    $cleanHash=(Get-FileHash $path).Hash
    $half=Get-MarkerCount 'Atomic stairs: automatic step to Y=1.5'
    $full=Get-MarkerCount 'Atomic stairs: automatic step to Y=2.0'
    Hold-Key $w 87 0x11 1080 # W, with no Space
    Wait-UpdateLog "$root/start.log" 'Atomic stairs: automatic step to Y=1.5' ($half+1)
    Wait-UpdateLog "$root/start.log" 'Atomic stairs: automatic step to Y=2.0' ($full+1)
    $null=Save-And-Read $w $path
    if ((Get-FileHash $path).Hash -ne $cleanHash) {throw 'Walking changed saved geometry'}
    $count=Get-MarkerCount 'Atomic client menu: returned'
    Send-Key $w 27 0x01
    Send-Key $w 27 0x01
    Send-Key $w 13 0x1c
    Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($count+1)
    Close-Game $w $again
    foreach ($p in $protected) {
        $current=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
        if ($current -ne $snap[$p]) {throw 'Stair practice changed an unrelated file'}
    }
    Write-Host 'Native 821 stairs: in-game click, initial compound shapes, exact real mouse top placement/removal, F5 and repeated Play with original bytes, actual W without jumping raised feet to 1.5 and 2.0, pause return and old files intact.'
}

function Gate-State($Doc,[string]$Cell) {
    if ($null -eq $Doc.world) {throw 'Mine save has no world record'}
    $field=$Doc.world.PSObject.Properties['gates']
    # The save omits this field once the last gate is dug up.
    if ($null -eq $field) {return $null}
    if ($field.Value -isnot [Array]) {throw 'Mine gates must be an array'}
    $match=$null
    foreach ($row in $field.Value) {
        if ($row -isnot [Array] -or $row.Length -ne 2 -or
            $row[0] -isnot [Array] -or $row[0].Length -ne 3 -or $null -eq $row[1]) {
            throw 'Invalid gate record'
        }
        if (($row[0] -join ',') -eq $Cell) {
            if ($null -ne $match) {throw "Duplicate gate at $Cell"}
            $match=$row[1]
        }
    }
    return $match
}

function Test-GateReaderFixture {
    $cell='0,1,3'
    foreach ($json in @('{"world":{}}','{"world":{"gates":[]}}')) {
        if ($null -ne (Gate-State ($json | ConvertFrom-Json) $cell)) {throw 'Empty gate list is not empty'}
    }
    $view=Gate-State ('{"world":{"gates":[[[0,1,3],{"facing":"north","open":true}]]}}' | ConvertFrom-Json) $cell
    if ($view.facing -ne 'north' -or !$view.open) {throw 'Could not parse a valid open gate record'}
    foreach ($case in @(
        @('{"world":{"gates":[null]}}','Invalid gate record'),
        @('{"world":{"gates":[[[0,1,3],{}],[[0,1,3],{}]]}}','Duplicate gate at 0,1,3')
    )) {
        $caught=$null
        try {$null=Gate-State ($case[0] | ConvertFrom-Json) $cell} catch {$caught=$_.Exception.Message}
        if ($caught -ne $case[1]) {throw 'Malformed or duplicate gate did not fail as intended'}
    }
    Write-Host 'Native 821 harness: omitted/empty gates are valid; tested real JSON nested-array parsing and rejection of malformed and duplicate states.'
}

function Gate-SavePose([IntPtr]$Window,[string]$Path) {
    $marker='Atomic gate: saved feet '
    $count=Get-MarkerCount $marker
    $state=Save-And-Read $Window $Path
    Wait-UpdateLog "$root/start.log" $marker ($count+1)
    # The running child retains a write handle. Read it the same shared way
    # as Wait-UpdateLog and require a complete new pose record for this F5.
    $pattern='(?m)^Atomic gate: saved feet -?\d+\.\d{4},-?\d+\.\d{4},(?<z>-?\d+\.\d{4})\r?$'
    for ($i=0; $i -lt 8; $i++) {
        $rows=[regex]::Matches([string](Get-Content -Raw "$root/start.log"),$pattern)
        if ($rows.Count -gt $count) {break}
        Start-Sleep -Milliseconds 250
    }
    if ($rows.Count -le $count) {throw 'Could not verify the actual player pose on save'}
    $z=[double]::Parse($rows[$rows.Count-1].Groups['z'].Value,[Globalization.CultureInfo]::InvariantCulture)
    return [PSCustomObject]@{doc=$state;z=$z}
}

function Write-GateFixture([string]$Mine) {
    # Old-format world with only gathered ingredients and an existing workbench.
    $fixture='{"version":2,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2]],"materials":[[[0,1,2],"crafting_table"]]},"slots":[{"item":"atomic:stick","count":4,"wear":0},{"item":"atomic:planks","count":2,"wear":0},null,null,null,null,null,null,null],"drops":[]}'
    [IO.File]::WriteAllText($Mine,$fixture)
}

function Test-GatePractice($Launcher,[string]$Mine,[switch]$Quick) {
    $existed=Test-Path $Mine -PathType Leaf
    [byte[]]$original=@()
    if ($existed) {$original=[IO.File]::ReadAllBytes($Mine)}
    $before=if ($existed) {(Get-FileHash $Mine).Hash} else {$null}
    $dir=Split-Path $Mine
    $protected=@($world,$profile,(Join-Path $dir 'survival.json'),(Join-Path $dir 'crate-practice.json'),(Join-Path $dir 'stairs-practice.json'),(Join-Path $dir 'slab-practice.json'))
    $old=@{}
    foreach ($p in $protected) {$old[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    try {
        # Controlled 815-compatible fixture: genuinely own ingredients, no gate
        # item or gate block. An ordinary Mine initial camera is not overridden.
        Write-GateFixture $Mine
        $fixtureHash=(Get-FileHash $Mine).Hash
        $client=Start-Client $Launcher
        $w=$client.MainWindowHandle
        Select-World $w 3
        $n=Get-MarkerCount 'Atomic crafting grid: opened'
        Send-Key $w 69 0x12
        Send-Key $w 71 0x22
        Wait-UpdateLog "$root/start.log" 'Atomic crafting grid: opened' ($n+1)
        Send-Key $w 75 0x25 # Stone pickaxe -> Furnace; old action still present
        Grid-NativeAction $w 392 105 # real cyclic recipe button -> Oak gate
        Send-Key $w 49 0x02 # real item selection, slot 1 is sticks
        Grid-NativeCell $w 0
        Grid-NativeAction $w 390 152
        $wrong=Save-And-Read $w $Mine
        Assert-Count $wrong 'atomic:stick' 4
        Assert-Count $wrong 'atomic:planks' 2
        Assert-Count $wrong 'atomic:oak_fence_gate' 0
        if ($wrong.version -ne 2 -or (Get-FileHash $Mine).Hash -ne $fixtureHash) {
            throw 'Wrong gate recipe consumed inputs, changed schema, or changed the old world'
        }
        foreach ($i in @(2,3,5)) {Grid-NativeCell $w $i}
        Send-Key $w 50 0x03 # slot 2 is planks
        foreach ($i in @(1,4)) {Grid-NativeCell $w $i}
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-gate-craft'}
        $marker='Atomic crafting grid: crafted Oak fence gate'
        $count=Get-MarkerCount $marker
        Grid-NativeAction $w 390 152
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        $crafted=Save-And-Read $w $Mine
        Assert-Count $crafted 'atomic:stick' 0
        Assert-Count $crafted 'atomic:planks' 0
        Assert-Count $crafted 'atomic:oak_fence_gate' 1
        $backups=@(Get-ChildItem $dir -Filter 'mine-practice.pre-gates-v4*.json' |
            Where-Object {(Get-FileHash $_.FullName).Hash -eq $fixtureHash})
        if ($crafted.version -ne 4 -or $backups.Count -lt 1) {
            throw 'The available gate did not create an intact previous-version backup'
        }
        # Reopen the ordinary Mine with the crafted gate still in the hotbar.
        # In a free-cursor world only the mouse selects slots; enable captured
        # game controls before using the actual numeric slot shortcut.
        $craftedHash=(Get-FileHash $Mine).Hash
        Close-Game $w $client
        $oldPid=$client.Id
        $client=Start-Client $Launcher
        if ($client.Id -eq $oldPid) {throw 'Crafted gate did not survive a fresh Play'}
        $w=$client.MainWindowHandle
        Select-World $w 3
        if ((Get-FileHash $Mine).Hash -ne $craftedHash) {throw 'Reopening reset the crafted gate save'}
        Send-Key $w 13 0x1c
        Choose-Item $w $crafted 'atomic:oak_fence_gate'
        $loc='0,1,3'
        $marker='Atomic gate: placed at [0, 1, 3]'
        $count=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        $p=Gate-SavePose $w $Mine
        Assert-Count $p.doc 'atomic:oak_fence_gate' 0
        $g=Gate-State $p.doc $loc
        if (!$g -or $g.facing -ne 'north' -or $g.open -or $p.doc.world.version -ne 4) {
            throw 'Placement did not produce the closed north-facing state'
        }
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-gate-closed'}
        Hold-Key $w 87 0x11 1020 # real W, no jump
        $closed=Gate-SavePose $w $Mine
        if ([Math]::Abs($closed.z-3.925) -gt .045) {throw "Closed gate failed to stop W at its physical edge: $($closed.z)"}
        $closedHash=(Get-FileHash $Mine).Hash
        Close-Game $w $client

        $opened=Start-Client $Launcher
        if ($opened.Id -eq $client.Id) {throw 'Next Play did not reopen the game'}
        $w=$opened.MainWindowHandle
        Select-World $w 3
        if ((Get-FileHash $Mine).Hash -ne $closedHash) {throw 'Closed gate changed on local Play/reopen'}
        Send-Key $w 13 0x1c
        $marker='Atomic gate: open at [0, 1, 3]'
        $count=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        $p=Gate-SavePose $w $Mine
        $g=Gate-State $p.doc $loc
        if (!$g -or !$g.open) {throw 'Right click did not open gate'}
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-gate-open'}
        Hold-Key $w 87 0x11 1020 # same real W action; now go through gate and reach workbench
        $p=Gate-SavePose $w $Mine
        if ([Math]::Abs($p.z-3.3) -gt .045) {throw "Opening the gate did not permit real movement all the way through: $($p.z)"}
        Assert-Count $p.doc 'atomic:oak_fence_gate' 0
        $openedHash=(Get-FileHash $Mine).Hash
        Close-Game $w $opened

        $replay=Start-Client $Launcher
        $w=$replay.MainWindowHandle
        Select-World $w 3
        if ((Get-FileHash $Mine).Hash -ne $openedHash) {throw 'Opening again reset the persisted gate'}
        $p=Gate-SavePose $w $Mine
        $g=Gate-State $p.doc $loc
        if (!$g -or !$g.open) {throw 'Real restart lost the open state'}
        Send-Key $w 13 0x1c
        $marker='Atomic gate: closed at [0, 1, 3]'
        $count=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        $p=Gate-SavePose $w $Mine
        $g=Gate-State $p.doc $loc
        if (!$g -or $g.open -or (Get-FileHash $backups[0].FullName).Hash -ne $fixtureHash) {
            throw 'Closure did not stick, or the pre-gate backup changed'
        }
        # Break through normal mouse input, then walk to pick up the verified
        # default self-drop. New mode and exact old rollback stay intact.
        Hold-Mine $w 3450
        $broken=Save-And-Read $w $Mine
        # A nearby actor may collect during mouse-up/F5. Assert conservation
        # rather than racing the pickup delay; Rust separately checks ground state.
        $onGround=@($broken.drops | Where-Object {$_.item -eq 'atomic:oak_fence_gate'}).Count
        $inBar=($broken.slots | Where-Object {$_.item -eq 'atomic:oak_fence_gate'} |
            Measure-Object -Property count -Sum).Sum
        if ((Gate-State $broken $loc) -or ($onGround + [int]$inBar) -ne 1) {
            throw 'Holding left click did not break the gate and conserve exactly one item'
        }
        Hold-Key $w 87 0x11 1020
        $picked=Save-And-Read $w $Mine
        Assert-Count $picked 'atomic:oak_fence_gate' 1
        $remainingBackups=@(Get-ChildItem $dir -Filter 'mine-practice.pre-gates-v4*.json')
        if (@($picked.drops | Where-Object {$_.item -eq 'atomic:oak_fence_gate'}).Count -or
            $picked.version -ne 4 -or $remainingBackups.Count -ne 1 -or
            (Get-FileHash $remainingBackups[0].FullName).Hash -ne $fixtureHash) {
            throw 'Gate pickup lost state or created another apparent rollback copy'
        }
        Close-Game $w $replay
        Write-Host 'Native 821 gate: ordinary Mine, verified grid failed without consumption, crafted with actual buttons, placed, blocked W at 3.925 when closed and reached 3.3 after actual open, F5 and restart preserved state and exactly one old backup, closed, broke with LMB and picked up one gate.'
    } finally {
        if ($existed) {
            [IO.File]::WriteAllBytes($Mine,$original)
            if ((Get-FileHash $Mine).Hash -ne $before) {throw 'Gate fixture did not restore the prior Mine save'}
        } elseif (Test-Path $Mine -PathType Leaf) {
            Remove-Item -LiteralPath $Mine
        }
        foreach ($p in $protected) {
            $now=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($now -ne $old[$p]) {throw "Gate exercise touched unrelated profile or world $p"}
        }
    }
}

function Write-StorageFixture([string]$Mine) {
    # Exact 816 Mine shape: owned inputs, flat supported side lanes, old open
    # gate well away from the workbench, no crafted compact items.
    $fixture='{"version":4,"world":{"version":4,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2],[1,0,1],[1,0,2],[1,0,3],[1,0,4],[1,0,5],[2,0,1],[2,0,2],[2,0,3],[2,0,4],[2,0,5],[3,0,1],[3,0,2],[3,0,3],[3,0,4],[3,0,5],[3,1,2]],"materials":[[[0,1,2],"crafting_table"],[[3,1,2],"oak_fence_gate"]],"gates":[[[3,1,2],{"facing":"north","open":true}]]},"slots":[{"item":"atomic:coal","count":9,"wear":0},{"item":"atomic:iron_ingot","count":9,"wear":0},{"item":"atomic:raw_iron","count":9,"wear":0},null,null,null,null,null,null],"drops":[]}'
    [IO.File]::WriteAllText($Mine,$fixture)
}

function Test-StoragePractice($Launcher,[string]$Mine,[switch]$Quick,[string]$PriorDigest) {
    $existed=Test-Path $Mine -PathType Leaf
    [byte[]]$original=@()
    if ($existed) {$original=[IO.File]::ReadAllBytes($Mine)}
    $oldDigest=if ($existed) {(Get-FileHash $Mine).Hash} else {$null}
    $protected=@($world,$profile,(Join-Path (Split-Path $Mine) 'survival.json'))
    $old=@{}
    foreach ($p in $protected) {$old[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    try {
        if ($PriorDigest) {
            if (!$existed -or $oldDigest -ne $PriorDigest) {throw 'Exact 816 Mine before storage did not survive update'}
        } else {
            Write-StorageFixture $Mine
        }
        $fixtureHash=(Get-FileHash $Mine).Hash
        $initial=Get-Content -Raw $Mine | ConvertFrom-Json
        $oldNested=$initial.world | ConvertTo-Json -Depth 20 -Compress
        $mineDir=Split-Path $Mine
        $units=@('coal','iron_ingot','raw_iron')
        $packs=@('coal_block','iron_block','raw_iron_block')
        $packedLabels=@('Coal block','Iron block','Raw iron block')
        $unitLabels=@('Coal','Iron ingot','Raw iron')
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 3
        $m='Atomic crafting grid station: Workbench'
        $n=Get-MarkerCount $m
        Send-Key $w 69 0x12
        Send-Key $w 71 0x22
        Wait-UpdateLog "$root/start.log" $m ($n+1)
        Send-Key $w 75 0x25
        Send-Key $w 75 0x25
        Grid-NativeAction $w 392 105 # original Stone/Furnace/Gate precede the new Coal recipe
        Choose-Item $w $initial 'atomic:iron_ingot'
        Grid-NativeCell $w 0
        Grid-NativeAction $w 390 152
        $check=Save-And-Read $w $Mine
        if ($check.version -ne 4 -or (Get-FileHash $Mine).Hash -ne $fixtureHash -or
            @(Get-ChildItem $mineDir -Filter 'mine-practice.pre-storage-v5*.json').Count) {
            throw 'Wrong storage material consumed resources or migrated the world'
        }
        for ($i=0; $i -lt 3; $i++) {
            if ($i -gt 0) {Send-Key $w 75 0x25}
            Choose-Item $w $check ('atomic:'+$units[$i])
            foreach ($cell in 0..8) {Grid-NativeCell $w $cell}
            if (!$Quick -and $i -eq 0) {Save-ClientScreenshot $w 'Atomic-821-storage-pack'}
            $m='Atomic crafting grid: crafted '+$packedLabels[$i]
            $n=Get-MarkerCount $m
            Grid-NativeAction $w 390 152
            Wait-UpdateLog "$root/start.log" $m ($n+1)
            $check=Save-And-Read $w $Mine
            Assert-Count $check ('atomic:'+$units[$i]) 0
            Assert-Count $check ('atomic:'+$packs[$i]) 1
            if ($check.version -ne 5 -or ($check.world | ConvertTo-Json -Depth 20 -Compress) -ne $oldNested) {
                throw 'Compact item failed to use outer version 5 or changed world geometry'
            }
        }
        $allPackedHash=(Get-FileHash $Mine).Hash
        $rollback=@(Get-ChildItem $mineDir -Filter 'mine-practice.pre-storage-v5*.json')
        if ($rollback.Count -ne 1 -or (Get-FileHash $rollback[0].FullName).Hash -ne $fixtureHash) {
            throw 'Storage did not keep precisely one byte-identical old Mine rollback'
        }
        Close-Game $w $game

        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 3
        if ((Get-FileHash $Mine).Hash -ne $allPackedHash) {throw 'Reopening reset compacted resources'}
        Send-Key $w 13 0x1c # capture before selecting a world slot using the real key
        $same=Save-And-Read $w $Mine
        if ((Get-FileHash $Mine).Hash -ne $allPackedHash) {throw 'Capturing the cursor changed the packed inventory'}
        Hold-Key $w 68 0x20 450 # actual D onto the supported side lane, away from the workbench aim
        $m='Atomic crafting grid station: Hands'
        $n=Get-MarkerCount $m
        Send-Key $w 69 0x12
        Send-Key $w 71 0x22
        Wait-UpdateLog "$root/start.log" $m ($n+1)
        Choose-Item $w $same 'atomic:coal_block'
        Grid-NativeCell $w 2 # outside the manual 2x2, should never reserve a stack
        Grid-NativeAction $w 390 152
        $check=Save-And-Read $w $Mine
        if ((Get-FileHash $Mine).Hash -ne $allPackedHash) {throw 'Third hand-grid column unexpectedly changed inventory'}
        for ($i=0; $i -lt 3; $i++) {
            if ($i -gt 0) {Send-Key $w 75 0x25}
            Choose-Item $w $check ('atomic:'+$packs[$i])
            Grid-NativeCell $w 4
            if (!$Quick -and $i -eq 0) {Save-ClientScreenshot $w 'Atomic-821-storage-unpack'}
            $m='Atomic crafting grid: crafted '+$unitLabels[$i]
            $n=Get-MarkerCount $m
            Grid-NativeAction $w 390 152
            Wait-UpdateLog "$root/start.log" $m ($n+1)
            $check=Save-And-Read $w $Mine
            Assert-Count $check ('atomic:'+$units[$i]) 9
            Assert-Count $check ('atomic:'+$packs[$i]) 0
        }
        $unpackedHash=(Get-FileHash $Mine).Hash
        if ($check.version -ne 5 -or ($check.world | ConvertTo-Json -Depth 20 -Compress) -ne $oldNested -or
            @(Get-ChildItem $mineDir -Filter 'mine-practice.pre-storage-v5*.json').Count -ne 1 -or
            (Get-FileHash $rollback[0].FullName).Hash -ne $fixtureHash) {
            throw 'Unpacking altered world geometry, lost version 5 or made another rollback'
        }
        Close-Game $w $game
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 3
        $again=Save-And-Read $w $Mine
        if ((Get-FileHash $Mine).Hash -ne $unpackedHash) {throw 'F5 after normal repeat Play changed the unpacked storage save'}
        foreach ($u in $units) {Assert-Count $again ('atomic:'+$u) 9}
        Close-Game $w $game
        Write-Host 'Native 821 storage: three real Workbench 3x3 9-to-1 recipes, wrong grid rejected, single exact old v4 rollback, existing gate and nested world unchanged during crafting, real D to Hands, dead third column, three real 2x2 1-to-9 recipes and F5/Play preserved version 5 and all 27 units.'
    } finally {
        if ($existed) {
            [IO.File]::WriteAllBytes($Mine,$original)
            if ((Get-FileHash $Mine).Hash -ne $oldDigest) {throw 'Storage test changed the original fixture file'}
        } elseif (Test-Path $Mine -PathType Leaf) {Remove-Item -LiteralPath $Mine}
        foreach ($p in $protected) {
            $now=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($now -ne $old[$p]) {throw "Storage exercise touched unrelated profile or world $p"}
        }
    }
}

function Write-MineralFixture([string]$Mine) {
    # Exact 817-owned items in outer v5, with a different old open gate in inner v4.
    $fixture='{"version":5,"world":{"version":4,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2],[1,0,1],[1,0,2],[1,0,3],[1,0,4],[1,0,5],[2,0,1],[2,0,2],[2,0,3],[2,0,4],[2,0,5],[3,0,1],[3,0,2],[3,0,3],[3,0,4],[3,0,5],[3,1,2]],"materials":[[[0,1,2],"crafting_table"],[[3,1,2],"oak_fence_gate"]],"gates":[[[3,1,2],{"facing":"north","open":true}]]},"slots":[{"item":"atomic:coal_block","count":2,"wear":0},{"item":"atomic:iron_block","count":2,"wear":0},{"item":"atomic:raw_iron_block","count":2,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":0},{"item":"atomic:stone_pickaxe","count":1,"wear":0},null,null,null,null],"drops":[]}'
    [IO.File]::WriteAllText($Mine,$fixture)
}

function Assert-MineralCell($Doc,[string]$Expected) {
    $rows=@()
    if ($Doc.world.materials) {
        $rows=@($Doc.world.materials | Where-Object {($_[0] -join ',') -eq '0,1,3'})
    }
    $k=if ($rows.Count -eq 1) {$rows[0][1]} else {''}
    if ($rows.Count -gt 1 -or $k -ne $Expected) {throw "Expected surface material '$Expected' at 0,1,3; found '$k'"}
}

function Test-MineralPractice($Launcher,[string]$Mine,[switch]$Quick,[string]$PriorDigest) {
    $existed=Test-Path $Mine -PathType Leaf
    [byte[]]$original=@()
    if ($existed) {$original=[IO.File]::ReadAllBytes($Mine)}
    $oldDigest=if ($existed) {(Get-FileHash $Mine).Hash} else {$null}
    $protected=@($world,$profile,(Join-Path (Split-Path $Mine) 'survival.json'))
    $old=@{}
    foreach ($p in $protected) {$old[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    try {
        if ($PriorDigest) {
            if (!$existed -or $oldDigest -ne $PriorDigest) {throw 'Legacy v5 Mine from the preceding EXE did not survive update'}
        } else {
            Write-MineralFixture $Mine
        }
        $fixtureHash=(Get-FileHash $Mine).Hash
        $initial=Get-Content -Raw $Mine | ConvertFrom-Json
        $mineDir=Split-Path $Mine
        $materials=@('coal_block','iron_block','raw_iron_block')
        $check=$initial
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 3
        if ($Quick) {
            foreach ($m in $materials) {Wait-UpdateLog "$root/start.log" "Atomic game texture: block/$m.png / 32x32 / LocalPack"}
        }
        if ((Get-FileHash $Mine).Hash -ne $fixtureHash) {throw 'Opening legacy Mine migrated it before placement'}
        Send-Key $w 13 0x1c
        foreach ($kind in $materials) {
            $compact='atomic:'+$kind
            $wood=($kind -eq 'coal_block')
            $attempts=if ($wood) {@('atomic:wooden_pickaxe')} else {@('atomic:wooden_pickaxe','atomic:stone_pickaxe')}
            foreach ($tool in $attempts) {
                $current=@($check.slots | Where-Object {$_.item -eq $compact} | Select-Object -First 1)[0].count
                Choose-Item $w $check $compact
                Slab-Click $w -Right
                $placed=Save-And-Read $w $Mine
                Assert-MineralCell $placed $kind
                Assert-Count $placed $compact ($current-1)
                $oldGate=Gate-State $placed '3,1,2'
                if ($placed.version -ne 6 -or $placed.world.version -ne 5 -or !$oldGate -or !$oldGate.open) {
                    throw 'Placed cube did not adopt the scoped version or the old gate changed'
                }
                $rollback=@(Get-ChildItem $mineDir -Filter 'mine-practice.pre-minerals-v6*.json')
                if ($rollback.Count -ne 1 -or (Get-FileHash $rollback[0].FullName).Hash -ne $fixtureHash) {
                    throw 'Mineral placement did not retain exactly one original legacy v5 Mine backup'
                }
                if ($wood) {
                    if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-mineral-coal'}
                    Hold-Key $w 87 0x11 850
                    $pose=Gate-SavePose $w $Mine
                    if ([Math]::Abs($pose.z-4.3) -gt .045) {throw "Closed full cube did not stop movement at its physical face; position $($pose.z)"}
                    $placementHash=(Get-FileHash $Mine).Hash
                    Close-Game $w $game
                    $oldPid=$game.Id
                    $game=Start-Client $Launcher
                    if ($game.Id -eq $oldPid) {throw 'Second Play did not create an actual new process after placement'}
                    $w=$game.MainWindowHandle
                    Select-World $w 3
                    if ((Get-FileHash $Mine).Hash -ne $placementHash) {throw 'Opening the placed mineral changed its state'}
                    Send-Key $w 13 0x1c
                }
                Choose-Item $w $placed $tool
                $stone=($tool -eq 'atomic:stone_pickaxe')
                $ticks=if ($stone) {1950} else {2800}
                $want=if ($wood -or $stone) {$current} else {$current-1}
                Hold-Mine $w $ticks
                $mined=Save-And-Read $w $Mine
                Assert-MineralCell $mined ''
                $ground=@($mined.drops | Where-Object {$_.item -eq $compact}).Count
                $bag=($mined.slots | Where-Object {$_.item -eq $compact} | Measure-Object -Property count -Sum).Sum
                if ($ground+[int]$bag -ne $want) {throw "Incorrect tool-dependent self-drop from $kind with $tool"}
                Start-Sleep -Milliseconds 650
                $check=Save-And-Read $w $Mine
                Assert-Count $check $compact $want
                if (@($check.drops | Where-Object {$_.item -eq $compact}).Count) {throw "A recoverable $kind did not reach inventory"}
            }
        }
        $oldShape=$initial.world | ConvertTo-Json -Depth 20 -Compress
        $finalShape=$check.world | ConvertTo-Json -Depth 20 -Compress
        # All new cubes were removed. The old geometry/gate rows should be the
        # same, except for the deliberately sticky format after migration.
        if ($check.version -ne 6 -or $check.world.version -ne 5 -or
            $finalShape -ne ($oldShape -replace '^\{"version":4,','{"version":5,') -or
            @(Get-ChildItem $mineDir -Filter 'mine-practice.pre-minerals-v6*.json').Count -ne 1 -or
            (Get-FileHash $rollback[0].FullName).Hash -ne $fixtureHash) {
            throw 'Mining round trip changed an old geometry/gate cell or wrote another backup'
        }
        if (($check.slots | Where-Object {$_.item -eq 'atomic:wooden_pickaxe'}).wear -ne 3 -or
            ($check.slots | Where-Object {$_.item -eq 'atomic:stone_pickaxe'}).wear -ne 2) {
            throw 'Wooden and stone pickaxes did not wear once per actual mining'
        }
        $finalHash=(Get-FileHash $Mine).Hash
        Close-Game $w $game
        $again=Start-Client $Launcher
        $w=$again.MainWindowHandle
        Select-World $w 3
        $check=Save-And-Read $w $Mine
        if ((Get-FileHash $Mine).Hash -ne $finalHash) {throw 'Fresh Play changed the mined mineral save'}
        Assert-Count $check 'atomic:coal_block' 2
        Assert-Count $check 'atomic:iron_block' 1
        Assert-Count $check 'atomic:raw_iron_block' 1
        Close-Game $w $again
        Write-Host 'Native 821 minerals: real placement and W collision, old open gate intact and one exact pre-v6 rollback; wood harvested coal but not iron/raw, stone harvested both, counts and wear conserved, F5 and Play reopen the same geometry/state.'
    } finally {
        if ($existed) {
            [IO.File]::WriteAllBytes($Mine,$original)
            if ((Get-FileHash $Mine).Hash -ne $oldDigest) {throw 'Mineral fixture did not restore the prior Mine save'}
        } elseif (Test-Path $Mine -PathType Leaf) {Remove-Item -LiteralPath $Mine}
        foreach ($p in $protected) {
            $now=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($now -ne $old[$p]) {throw "Mineral exercise touched unrelated profile or world $p"}
        }
    }
}

function Normal-InventoryClick([IntPtr]$Window,[double]$X,[double]$Y,[switch]$Right) {
    $rect=[AtomicInput+Rect]::new()
    if (![AtomicInput]::GetClientRect($Window,[ref]$rect)) {throw 'No ordinary survival client rectangle'}
    $k=[Math]::Clamp([Math]::Min(($rect.Right-14)/320,($rect.Bottom-14)/232),.01,2.0)
    $dx=[int][Math]::Round(($rect.Right-320*$k)/2+$k*$X)
    $dy=[int][Math]::Round(($rect.Bottom-232*$k)/2+$k*$Y)
    Send-Click $Window $dx $dy -Move -Right:$Right
}

function Test-NormalSurvivalSlabs($Launcher,[switch]$Quick,[switch]$VerifyLootProgram) {
    if ($VerifyLootProgram) {Assert-LootProgramFixtureProfile264}
    $dir=Split-Path $world
    $survival=Join-Path $dir 'survival.json'
    $rollback=Join-Path $dir 'survival.pre-slab-v7.json'
    $paths=@($world,$profile,(Join-Path $dir 'mine-practice.json'),(Join-Path $dir 'slab-practice.json'))
    if ($VerifyLootProgram) {$paths+=@((Join-Path (Split-Path $dir) 'client-options.json')) + @($guardFiles.Keys)}
    $protected=@{}
    foreach ($p in $paths) {$protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}}
    if ($VerifyLootProgram) {
        foreach ($p in $guardFiles.Keys) {if ($protected[$p] -ne $guardFiles[$p]) {throw "Stable canary already changed: $p"}}
    }
    $original=if (Test-Path $survival) {[IO.File]::ReadAllBytes($survival)} else {$null}
    $originalHash=if ($null -ne $original){(Get-FileHash -LiteralPath $survival).Hash}else{$null}
    $originalStamp=if ($null -ne $original){[IO.File]::GetLastWriteTimeUtc($survival)}else{$null}
    if (@(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-slab-v7*.json').Count) {throw 'Unexpected pre-existing survival test rollback'}
    $game=$null
    try {
        # Old Survival inventory and a bench that a player could have placed in 818.
        # Neither a slab nor a pre-completed recipe is present in this fixture.
        [IO.File]::WriteAllText($survival,'{"version":1,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":5,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":0},null,null,null,null,null,null,null],"drops":[]}')
        $oldDigest=(Get-FileHash $survival).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $survival).Hash -ne $oldDigest) {throw 'Just opening old Survival modified the save'}
        $m='Atomic survival inventory: Hands'
        $count=Get-MarkerCount $m
        Send-Key $w 69 0x12
        Wait-UpdateLog "$root/start.log" $m ($count+1)
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-survival-inventory'}
        $m='Atomic survival inventory: closed'
        $count=Get-MarkerCount $m
        Send-Key $w 27 0x01
        Wait-UpdateLog "$root/start.log" $m ($count+1)
        $m='Atomic survival inventory: Workbench'
        $count=Get-MarkerCount $m
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $m ($count+1)
        Normal-InventoryClick $w 41 216
        Normal-InventoryClick $w 105 42 -Right
        Normal-InventoryClick $w 157 42 -Right
        # A hole in the occupied row is not a recipe; a real output click must fail.
        $marker='Atomic survival craft: Cobblestone Slab x6'
        $crafted=Get-MarkerCount $marker
        Normal-InventoryClick $w 222 67
        if ((Get-MarkerCount $marker) -ne $crafted) {throw 'A wrong row crafted slabs'}
        Normal-InventoryClick $w 131 42 -Right
        Normal-InventoryClick $w 41 216
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-survival-workbench'}
        Normal-InventoryClick $w 222 67
        Wait-UpdateLog "$root/start.log" $marker ($crafted+1)
        Send-Key $w 69 0x12
        $state=Save-And-Read $w $survival
        Assert-Count $state 'atomic:cobblestone' 2
        Assert-Count $state 'atomic:cobblestone_slab' 6
        if ($state.version -ne 7 -or !(Test-Path $rollback) -or (Get-FileHash $rollback).Hash -ne $oldDigest) {
            throw 'Old Survival bytes were not preserved before migration to v7'
        }

        Choose-Item $w $state 'atomic:wooden_pickaxe'
        Hold-Mine $w 4480
        $state=Save-And-Read $w $survival
        if (@($state.world.materials | Where-Object { $_ -and $_[1] -eq 'crafting_table' }).Count -ne 0) {
            throw 'Placed workbench did not break'
        }
        if ((Get-ItemStack $state 'atomic:wooden_pickaxe').wear -ne 1) {
            throw 'Nonmatching pick must wear exactly once when breaking the workbench'
        }

        Choose-Item $w $state 'atomic:cobblestone_slab'
        $marker='Atomic survival: slab placed'
        $placed=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($placed+1)
        $state=Save-And-Read $w $survival
        if ((Slab-State $state '0,1,2') -ne 'bottom') {throw 'Normal right click did not place a bottom slab'}
        Assert-Count $state 'atomic:cobblestone_slab' 5
        Hold-Key $w 87 0x11 220  # get close enough to hit the top, still outside pickup radius
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($placed+2)
        $state=Save-And-Read $w $survival
        if ((Slab-State $state '0,1,2') -ne 'double' -or @($state.slabs).Count -ne 1) {
            throw 'Normal right click did not merge into exactly one double slab'
        }
        Assert-Count $state 'atomic:cobblestone_slab' 4
        Write-Host 'Native 821 ordinary Survival: two RMB placements consumed exactly two slabs and stored one double.'

        Choose-Item $w $state 'atomic:wooden_pickaxe'
        if ($VerifyLootProgram) {
            $receipt='Atomic loot264 program: minecraft:cobblestone_slab state=16103 sha256=2f235a0d2b7c7bca5ec2097e6e3d973a7b0dc3448eb73f2317f44dc75f33dc98 drop=minecraft:cobblestone_slab count=2'
            $rolls=Get-MarkerCount $receipt
        }
        Hold-Mine $w 1770
        if ($VerifyLootProgram) {
            Wait-UpdateLog "$root/start.log" $receipt ($rolls+1)
            if ((Get-MarkerCount $receipt) -ne ($rolls+1)) {throw 'Double slab emitted multiple programs'}
        }
        $broken=Save-And-Read $w $survival
        $loot=@($broken.drops | Where-Object { $_.item -eq 'atomic:cobblestone_slab' })
        if ((Slab-State $broken '0,1,2') -ne '' -or $loot.Count -ne 1 -or $loot[0].count -ne 2) {
            throw 'Double slab did not produce exactly one loose stack of two'
        }
        Assert-Count $broken 'atomic:cobblestone_slab' 4
        Write-Host 'Native 821 ordinary Survival: breaking removed the double and left a single loose stack x2.'
        if ($VerifyLootProgram -and (($loot[0].cell -join ',') -ne '0,1,2' -or
            (($broken.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object) -join ';') -ne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5' -or
            $broken.world.materials.Count -ne 0 -or $broken.drops.Count -ne 1)) {throw 'Exact double-slab geometry/drop did not match'}
        if ((Get-ItemStack $broken 'atomic:wooden_pickaxe').wear -ne 2) {throw 'Exactly one wear for workbench and one for double slab expected'}
        Hold-Key $w 87 0x11 410
        $picked=Save-And-Read $w $survival
        Assert-Count $picked 'atomic:cobblestone_slab' 6
        if (@($picked.drops | Where-Object { $_.item -eq 'atomic:cobblestone_slab' }).Count -ne 0) {
            throw 'Collected slab stack remained in the world'
        }
        $m='Atomic client menu: returned'
        $n=Get-MarkerCount $m
        Send-Key $w 27 0x01
        Send-Key $w 13 0x1c
        Wait-UpdateLog "$root/start.log" $m ($n+1)
        Close-Game $w $game
        $last=$game.Id
        $game=Start-Client $Launcher
        if ($last -eq $game.Id) {throw 'The game process did not restart'}
        $w=$game.MainWindowHandle
        Select-World $w 2
        $saved=Save-And-Read $w $survival
        Assert-Count $saved 'atomic:cobblestone_slab' 6
        if (@(Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-slab-v7*.json').Count -ne 1 -or
            (Get-FileHash $rollback).Hash -ne $oldDigest -or $saved.version -ne 7) {
            throw 'Restart did not preserve the new inventory and exactly one old rollback'
        }
        if ($VerifyLootProgram) {
            $digest=(Get-FileHash -LiteralPath $survival).Hash
            Close-Game $w $game; $game=$null
            $game=Start-Client $Launcher; $w=$game.MainWindowHandle
            Select-World $w 2
            if ((Get-FileHash -LiteralPath $survival).Hash -ne $digest) {throw 'Double slab second reopen changed bytes'}
            $saved=Save-And-Read $w $survival
            Assert-Count $saved 'atomic:cobblestone_slab' 6
            if ((Get-FileHash -LiteralPath $survival).Hash -ne $digest -or
                $saved.drops.Count -ne 0 -or (Slab-State $saved '0,1,2') -ne '' -or
                (Get-ItemStack $saved 'atomic:wooden_pickaxe').wear -ne 2 -or
                (Get-FileHash -LiteralPath $rollback).Hash -ne $oldDigest -or
                (Get-MarkerCount $receipt) -ne ($rolls+1)) {throw 'Double slab second reopen lost geometry/loot/wear or repeated program'}
            Write-Host 'Native ordinary 26.4 double cobblestone slab: source receipt + actual one loose stack x2 + collected, two restarts.'
        }
        Close-Game $w $game
        $game=$null
        Write-Host 'Native 821 ordinary Survival: Play and Solo, E 2x2, actual RMB 3x3, failed row, six crafted slabs, same-cell double, one broken stack x2, pickup, save/return, restart and exact old bytes retained.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        if ($null -ne $original) {
            [IO.File]::WriteAllBytes($survival,[byte[]]$original)
            if ($VerifyLootProgram) {
                [IO.File]::SetLastWriteTimeUtc($survival,$originalStamp)
                if ((Get-FileHash -LiteralPath $survival).Hash -ne $originalHash -or [IO.File]::GetLastWriteTimeUtc($survival) -ne $originalStamp) {throw 'Original synthetic slab save not restored'}
            }
        }
        elseif (Test-Path $survival) {Remove-Item -LiteralPath $survival}
        Get-ChildItem -LiteralPath $dir -Filter 'survival.pre-slab-v7*.json' | Remove-Item -Force
        foreach ($p in $paths) {
            $new=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "Survival exercised a different file $p"}
        }
    }
}

function Test-NormalStoneSave($Launcher,[switch]$Quick) {
    $dir=Split-Path $world
    $path=Join-Path $dir 'survival.json'
    $original=if (Test-Path $path) {[IO.File]::ReadAllBytes($path)} else {$null}
    $protected=@{}
    foreach ($p in @($world,$profile,(Join-Path $dir 'mine-practice.json'))) {
        $protected[$p]=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
    }
    $game=$null
    try {
        # The 820 writer produced this exact legacy shape when an ordinary
        # Survival slot held a stone pickaxe, although 820 could not reopen it.
        $affected='{"version":1,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":3,"wear":0},{"item":"atomic:stick","count":2,"wear":0},{"item":"atomic:stone_pickaxe","count":1,"wear":37},null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($path,$affected)
        $before=(Get-FileHash $path).Hash
        $game=Start-Client $Launcher
        $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $path).Hash -ne $before) {throw 'Loading the affected save rewrote its original bytes'}
        $marker='Atomic survival inventory: Workbench'
        $count=Get-MarkerCount $marker
        Slab-Click $w -Right
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        Normal-InventoryClick $w 41 216
        foreach ($x in @(105,131,157)) {Normal-InventoryClick $w $x 42 -Right}
        Normal-InventoryClick $w 70 216
        Normal-InventoryClick $w 131 68 -Right
        Normal-InventoryClick $w 131 94 -Right
        if (!$Quick) {Save-ClientScreenshot $w 'Atomic-821-survival-stone-recipe'}
        Normal-InventoryClick $w 222 67
        Normal-InventoryClick $w 128 216
        Send-Key $w 27 0x01 # close the inventory
        $m='Atomic client menu: returned'
        $n=Get-MarkerCount $m
        Send-Key $w 27 0x01
        Send-Key $w 13 0x1c # normal Save and return, not F5
        Wait-UpdateLog "$root/start.log" $m ($n+1)
        $saved=Get-Content -Raw $path | ConvertFrom-Json
        $a=$affected | ConvertFrom-Json
        if ($saved.version -ne 1 -or $saved.slots[2].item -ne 'atomic:stone_pickaxe' -or
            $saved.slots[2].count -ne 1 -or $saved.slots[2].wear -ne 37 -or
            $saved.slots[3].item -ne 'atomic:stone_pickaxe' -or $saved.slots[3].count -ne 1 -or
            $saved.slots[3].wear -ne 0 -or $saved.slots[0] -or $saved.slots[1] -or
            ($saved.world | ConvertTo-Json -Depth 8 -Compress) -ne ($a.world | ConvertTo-Json -Depth 8 -Compress)) {
            throw 'The regular craft/save changed the old wear, lost the new pick or touched saved geometry'
        }
        $digest=(Get-FileHash $path).Hash
        $pid1=$game.Id
        Close-Game $w $game
        $game=Start-Client $Launcher
        if ($game.Id -eq $pid1) {throw 'Game did not restart after the affected save test'}
        $w=$game.MainWindowHandle
        Select-World $w 2
        if ((Get-FileHash $path).Hash -ne $digest) {throw 'Reopening rewrote the current save before any action'}
        $loaded=Save-And-Read $w $path
        if ((Get-FileHash $path).Hash -ne $digest -or $loaded.slots[2].wear -ne 37 -or $loaded.slots[3].wear -ne 0) {
            throw 'Normal reopen lost stone pickaxe identity or wear'
        }
        Close-Game $w $game
        $game=$null
        Write-Host 'Native 821: opened the historical 819 stone-pickaxe fixture unchanged, crafted another stone pickaxe in ordinary 3x3, saved via pause, both IDs and wear 37/0 round-tripped across Play, exact geometry intact.'
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue}
        if ($null -ne $original) {[IO.File]::WriteAllBytes($path,[byte[]]$original)}
        elseif (Test-Path $path) {Remove-Item -LiteralPath $path}
        foreach ($p in $protected.Keys) {
            $new=if (Test-Path $p) {(Get-FileHash $p).Hash} else {$null}
            if ($new -ne $protected[$p]) {throw "The stone pickaxe check altered unrelated file $p"}
        }
    }
}

. (Join-Path $PSScriptRoot "creative-shared-821.ps1")
. (Join-Path $PSScriptRoot "preview-update-gate.ps1")

function Assert-HorizontalLog($Doc,[string]$Cell) {
    $axes = @($Doc.wood_axes | Where-Object { ($_[0] -join ',') -eq $Cell -and $_[1] -eq 'z' })
    if ($Doc.version -ne 3 -or $axes.Count -ne 1) {
        throw "Expected Z log at ${Cell}: $($Doc | ConvertTo-Json -Depth 6 -Compress)"
    }
}

try {
    Test-GateReaderFixture
    Test-SlabReaderFixture
    if ($VerifyUpdate) {
        curl.exe -q -fsSL --retry 2 --max-time 90 -o $starterPath 'https://github.com/RebelGun222/minecraft-for-rust/releases/download/atomic-standalone-win-820/Atomic.exe'
        if ($LASTEXITCODE -or (Get-FileHash $starterPath).Hash -ne '4a684c83fcc50ae37c4a0c2455f0a547245323624e8e0044081e65b85a6760c0') {
            throw 'The previously published 820 EXE failed verification'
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

    if ($VerifyUpdate) {
        $retainedPackDir=Join-Path $env:LOCALAPPDATA "$profileDir/standalone/resourcepacks"
        python tools/synthetic_pack_810.py $retainedPackDir full --minerals --shared | Out-Host
        if ($LASTEXITCODE) {throw 'Could not seed the live update fixture'}
        $retainedPack=Join-Path $retainedPackDir 'Faithful 32x - 26.3.zip'
        $retainedHash=(Get-FileHash $retainedPack).Hash

        $legacyMine=Join-Path (Split-Path $world) 'mine-practice.json'
        Write-MineralFixture $legacyMine
        $originalMineDigest=(Get-FileHash $legacyMine).Hash
        # Open the actual digest-verified 820 game before the update and
        # exercise its own title, Mine route and F5 on this identical file.
        $candidatePath=$active
        $active=[IO.Path]::GetFullPath($starterPath)
        $starter=Start-Process $starterPath -ArgumentList '--atomic-menu' -WorkingDirectory $root -PassThru -RedirectStandardError "$root/start.log"
        try {
            $oldGame=Wait-AtomicWindow 'Atomic Client · Main menu'
            Select-World $oldGame.MainWindowHandle 3
            $oldMine=Save-And-Read $oldGame.MainWindowHandle $legacyMine
            foreach ($unit in @('coal_block','iron_block','raw_iron_block')) {Assert-Count $oldMine ('atomic:'+$unit) 2}
            $gate=Gate-State $oldMine '3,1,2'
            $prior820MineDigest=(Get-FileHash $legacyMine).Hash
            if ($oldMine.version -ne 5 -or !$gate -or !$gate.open -or $prior820MineDigest -ne $originalMineDigest) {
                throw '820 did not preserve the original Mine data with its open gate and compact resources'
            }
            Post-Input $oldGame.MainWindowHandle 0x10 0 0
            if (!$oldGame.WaitForExit(8000)) {throw 'Original 820 game did not close before the live update'}
            Write-Host 'The exact public 820 opened its Title and Mine using real input and saved the unchanged Mine file before downloading 821.'
        } finally {
            $active=$candidatePath
        }
    }
    $starter = Start-Process $starterPath -WorkingDirectory $root -PassThru -RedirectStandardError "$root/start.log"
    $launcher = Wait-AtomicWindow $launcherTitle
    if ((Get-FileHash $active).Hash -ne $env:EXPECTED_HASH) { throw 'Running EXE differs' }
    if ($VerifyUpdate -and (Get-Content -Raw (Join-Path $store selection.json) | ConvertFrom-Json).active.build -ne 821) {
        throw 'Running update was not selected'
    }
    Start-Sleep 3
    $game = Start-Client $launcher
    Wait-UpdateLog "$root/start.log" 'Atomic client entry: --atomic-menu'
    $priorStamp = (Get-Item $world).LastWriteTimeUtc
    Send-Key $game.MainWindowHandle 116 0x3f
    if ((Get-Item $world).LastWriteTimeUtc -ne $priorStamp) { throw 'Play opened or wrote a world before selection' }
    if (!$VerifyUpdate) {
        # Fail fast on the new native feature and still run every old check on this EXE.
        Close-Game $game.MainWindowHandle $game
        $candidateMine=Join-Path (Split-Path $world) 'mine-practice.json'
        $creativePackDir=Join-Path $env:LOCALAPPDATA "$profileDir/standalone/resourcepacks"
        New-Item -ItemType Directory -Force $creativePackDir | Out-Null
        if (@(Get-ChildItem -LiteralPath $creativePackDir -Filter '*.zip').Count) {throw 'Expected empty isolated pack directory before Creative test'}
        python tools/synthetic_pack_810.py $creativePackDir full --shared | Out-Host
        if ($LASTEXITCODE) {throw 'Could not seed independent Creative fixture pixels'}
        try {
            Test-CreativeShared821 $launcher -CheckWorldPixels {param($w) Save-ClientScreenshot $w 'Atomic-821-creative-world' -RequireSyntheticCube}
        } finally {
            foreach ($name in @('Faithful 32x - 26.3.zip','Faithful 32x - 26.3 (2).zip')) {
                $file=Join-Path $creativePackDir $name
                if (Test-Path -LiteralPath $file) {Remove-Item -LiteralPath $file}
            }
        }
        if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
            . "$PSScriptRoot/atomic-loot-program264.ps1"
            . "$PSScriptRoot/atomic-independent-fixture264.ps1"
            . "$PSScriptRoot/atomic-fresh-geology264.ps1"
            Test-NormalFreshGeology264 $launcher
        }
        Test-NormalStoneSave $launcher
        if ($env:ATOMIC_VERIFY_LOOT264 -eq '1') {
            . "$PSScriptRoot/atomic-loot-program264.ps1"
            Test-NormalSurvivalSlabs $launcher -VerifyLootProgram
            . "$PSScriptRoot/atomic-independent-fixture264.ps1"
            Invoke-LootProgramFixtureGroup264 $launcher
        } else {
            Test-NormalSurvivalSlabs $launcher
        }
        if ($env:ATOMIC_VERIFY_REGISTRY264 -eq '1') {
            . "$PSScriptRoot/atomic-registry264.ps1"
            Test-Registry264Craft $launcher
            . "$PSScriptRoot/atomic-honey264.ps1"
            Test-NormalHoney264 $launcher -WithFullRejection
            . "$PSScriptRoot/atomic-padded-craft264.ps1"
            Test-NormalPaddedCraft264 $launcher
            . "$PSScriptRoot/creative-expansion264.ps1"
            Test-CreativeExpansion264 $launcher
            . "$PSScriptRoot/creative-masonry264.ps1"
            Test-CreativeMasonry264 $launcher
            . "$PSScriptRoot/atomic-furnace264.ps1"
            Test-NormalFurnace264 $launcher -Quick
            . "$PSScriptRoot/atomic-iron264.ps1"
            Test-NormalIron264 $launcher -Quick
            . "$PSScriptRoot/atomic-stations264.ps1"
            Test-NormalFastStations264 $launcher -Quick
            . "$PSScriptRoot/atomic-thermal-break264.ps1"
            Test-NormalThermalBreak264 $launcher -Quick
            . "$PSScriptRoot/atomic-stone-bricks264.ps1"
            Test-NormalStoneBricks264 $launcher -Quick
            if ($env:ATOMIC_VERIFY_SHARED13_264 -eq '1') {
                . "$PSScriptRoot/atomic-return-stone264.ps1"
                Test-NormalReturnStone264 $launcher
                . "$PSScriptRoot/atomic-shared-v13-264.ps1"
                Test-NormalSharedV13264 $launcher -Quick
            }
        }
        Test-MineralPractice $launcher $candidateMine
        Test-StoragePractice $launcher $candidateMine
        $game=Start-Client $launcher
        $game=Test-NewMenu $game $launcher
        $game=Test-LocalPacks $game $launcher
    } else {
        Wait-UpdateLog "$root/start.log" 'Atomic resources: Active 12/12 rejected=0'
    }
    Select-World $game.MainWindowHandle 1
    Start-Sleep 1
    if ($game.HasExited -or $launcher.HasExited) { throw 'Early exit' }
    if ((Get-FileHash $world).Hash -ne $worldBefore -or (Get-FileHash $profile).Hash -ne $profileBefore) {
        throw 'Starting the game modified the world or profile'
    }
    if ($VerifyUpdate) {
        Close-Game $game.MainWindowHandle $game
        $afterUpdate=Start-Client $launcher
        if ($afterUpdate.Id -eq $game.Id) {throw 'Play after closing the updated game did not open a new process'}
        Select-World $afterUpdate.MainWindowHandle 1
        if ((Get-FileHash $world).Hash -ne $worldBefore -or (Get-FileHash $profile).Hash -ne $profileBefore) {
            throw 'Repeated Play after update modified the world or profile'
        }
        if ((Get-FileHash $retainedPack).Hash -ne $retainedHash) {throw 'Live update rewrote the synthetic user pack'}
        Wait-UpdateLog "$root/start.log" 'Atomic game texture: block/coal_ore.png / 32x32 / LocalPack'
        Write-Host 'The exact released 820 EXE downloaded 821, restarted, and played the existing world twice. Existing world, profile and local synthetic pack bytes match; the new game opened the pack automatically.'
        Close-Game $afterUpdate.MainWindowHandle $afterUpdate
        Test-CreativeShared821 $launcher -Quick
        Test-NormalStoneSave $launcher -Quick
        Test-NormalSurvivalSlabs $launcher -Quick
        Test-ContainerPractice $launcher -Quick
        Test-SlabPractice $launcher -Quick
        Test-StairPractice $launcher -Quick
        Test-MineralPractice $launcher $legacyMine -Quick -PriorDigest $prior820MineDigest
        Test-StoragePractice $launcher $legacyMine -Quick
        Test-GatePractice $launcher $legacyMine -Quick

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

        if ($integration) {
            Test-PreviewHomeUpdate $launcher $game "$root/start.log"
        } else {
            # Stable distribution retains the original strict online check.
            Wait-UpdateLog "$root/start.log" 'Atomic update: up-to-date'
            Send-Click $launcher.MainWindowHandle 530 585 -Move
            Wait-UpdateLog "$root/start.log" 'Atomic update: manual check started'
            Wait-UpdateLog "$root/start.log" 'Atomic update: up-to-date' 2
            if ($launcher.HasExited -or $game.HasExited) { throw 'Checking an up-to-date build closed a window' }
            Write-Host 'The Home update button started a second check and confirmed the current build.'
        }


        # Use the same on-screen Play button, after switching the scenario mode.
        Send-Key $window 27 0x01 # free cursor
        Send-Key $window 27 0x01 # show leave confirmation
        Send-Key $window 27 0x01 # cancel leave
        Assert-Material (Save-And-Read $window) 'dirt'
        Write-Host 'Escape released the cursor, opened the in-game back dialog, and cancelling kept the current world.'
        Close-Game $window $game

        # Separate scratch fixture for a side click from the standard Play path.
        Set-Content -Path $world -Value '{"version":2,"blocks":[[0,0,5],[0,1,2]],"materials":[[[0,1,2],"wood"]]}'
        $preCreativeHash = (Get-FileHash $world).Hash
        $oriented = Start-Client $launcher
        Select-World $oriented.MainWindowHandle 1
        Start-Sleep 2
        Send-Key $oriented.MainWindowHandle 13 0x1c
        Send-Key $oriented.MainWindowHandle 52 0x05
        Send-Click $oriented.MainWindowHandle 0 0 -Right
        Assert-HorizontalLog (Save-And-Read $oriented.MainWindowHandle) '0,1,3'
        $creativeBackup = Join-Path (Split-Path $world) 'default.pre-v3.json'
        if ((Get-FileHash $creativeBackup).Hash -ne $preCreativeHash) { throw 'Creative backup is not byte exact' }
        Send-Key $oriented.MainWindowHandle 27 0x01
        Close-Game $oriented.MainWindowHandle $oriented
        $oriented = Start-Client $launcher
        Select-World $oriented.MainWindowHandle 1
        Start-Sleep 1
        Assert-HorizontalLog (Save-And-Read $oriented.MainWindowHandle) '0,1,3'
        Close-Game $oriented.MainWindowHandle $oriented
        Write-Host 'Creative mode placed a Z log from a face click, saved it, and reopened it. Pre-v3 file bytes match.'
        $oldWorld = (Get-FileHash $world).Hash
        Start-Sleep 1
        $survivalPath = Join-Path (Split-Path $world) 'survival.json'
        $frozenV10Hash=$null
        if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
            # The separate actual fresh v16 scenario checked the old 800ms
            # short-hit behavior against the new generated world. Preserve
            # the entire existing v10→inner-v3 rollback route using a real
            # prior Atomic writer's exact output, not reinterpret v16 as v10.
            if (Test-Path -LiteralPath $survivalPath) {throw 'Expected empty synthetic legacy survival location'}
            $frozen=Join-Path $PSScriptRoot 'fixtures/frozen-v10-starter-65046de0.json'
            $frozenV10Hash='B2E8943F7BD5726CB05E79EDA7AB577F249BC0FEBE8F9E7B4D717A3561E0B2A7'
            if ((Get-FileHash -LiteralPath $frozen).Hash -cne $frozenV10Hash) {throw 'Frozen v10 original writer fixture changed'}
            [IO.File]::WriteAllBytes($survivalPath,[IO.File]::ReadAllBytes($frozen))
        }
        $survival = Start-Client $launcher
        Select-World $survival.MainWindowHandle 2
        if ($frozenV10Hash -and (Get-FileHash -LiteralPath $survivalPath).Hash -cne $frozenV10Hash) {throw 'Opening legacy v10 changed original writer bytes'}
        $sw = $survival.MainWindowHandle
        Start-Sleep 2
        Send-Key $sw 13 0x1c

        # Baseline the actual production world BEFORE touching the mouse. Neither
        # a new side log nor a dropped (but uncollected) item can hide a regression.
        $baseline = Save-And-Read $sw $survivalPath
        $baselineHash = (Get-FileHash -LiteralPath $survivalPath).Hash
        if ($frozenV10Hash -and $baselineHash -cne $frozenV10Hash) {throw 'F5 silently rewrote unchanged frozen v10 before the rollback test'}
        $expectedLogs = '0,1,2;0,1,3;0,2,4;4,1,1;5,1,1'
        $orderedLogs = @($baseline.world.materials | Where-Object { $_[1] -eq 'wood' } |
            ForEach-Object { $_[0] -join ',' } | Sort-Object) -join ';'
        if ($baseline.version -ne 10 -or $orderedLogs -cne $expectedLogs -or
            (Get-ItemStack $baseline 'atomic:wood') -or @($baseline.drops | Where-Object {$_}).Count) {
            throw 'Unexpected fresh v10 starter coordinate, inventory or drop baseline'
        }
        Hold-Mine $sw 800
        $start = Save-And-Read $sw $survivalPath
        $afterLogs=@($start.world.materials | Where-Object { $_[1] -eq 'wood' } |
            ForEach-Object { $_[0] -join ',' } | Sort-Object) -join ';'
        if ((Get-FileHash -LiteralPath $survivalPath).Hash -cne $baselineHash -or
            $afterLogs -cne $expectedLogs -or (Get-ItemStack $start 'atomic:wood') -or
            @($start.drops | Where-Object {$_}).Count) {
            throw 'Short press changed the exact v10 starter, inventory or loose drops'
        }
        Write-Host '800ms short press: exact before/after v10 save SHA, all five expected coordinates, no inventory wood and no loose drops.'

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

        # Keep the entire old wood → table → pick → stone regression, but
        # exercise the new, ordinary cursor controls instead of removed shortcuts.
        $marker='Atomic survival inventory: Hands'
        $count=Get-MarkerCount $marker
        Send-Key $sw 69 0x12
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 131 42 # all three logs, one stack
        for ($j=0; $j -lt 3; $j++) {Normal-InventoryClick $sw 222 67} # 3 x 4 planks
        Normal-InventoryClick $sw 41 216

        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 131 42 -Right
        Normal-InventoryClick $sw 131 68 -Right
        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 222 67
        Normal-InventoryClick $sw 70 216 # four sticks, second hotbar slot

        Normal-InventoryClick $sw 41 216
        foreach ($y in @(42,68)) {
            foreach ($x in @(131,157)) {Normal-InventoryClick $sw $x $y -Right}
        }
        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 222 67
        Normal-InventoryClick $sw 99 216

        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 131 42 -Right
        Normal-InventoryClick $sw 157 42 -Right
        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 70 216
        Normal-InventoryClick $sw 131 68 -Right
        Normal-InventoryClick $sw 70 216
        Normal-InventoryClick $sw 222 67 # incomplete tool shape must stay empty
        Send-Key $sw 27 0x01 # close and return untouched ingredients before Save
        $hand = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $hand 'atomic:wooden_pickaxe') -or
            (Get-ItemStack $hand 'atomic:crafting_table').count -ne 1 -or
            (Get-ItemStack $hand 'atomic:planks').count -ne 6 -or
            (Get-ItemStack $hand 'atomic:stick').count -ne 4) {
            throw 'Hand crafting/table requirement mismatch'
        }
        Choose-Item $sw $hand 'atomic:crafting_table'
        Send-Click $sw 0 0 -Right
        $placed = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $placed 'atomic:crafting_table') -or
            @($placed.world.materials | Where-Object { $_[1] -eq 'crafting_table' }).Count -ne 1) {
            throw 'Crafting table was not placed from inventory'
        }
        $marker='Atomic survival inventory: Workbench'
        $count=Get-MarkerCount $marker
        Send-Click $sw 0 0 -Right # interact with the just-placed bench
        Wait-UpdateLog "$root/start.log" $marker ($count+1)
        Normal-InventoryClick $sw 41 216
        foreach ($x in @(105,131,157)) {Normal-InventoryClick $sw $x 42 -Right}
        Normal-InventoryClick $sw 41 216
        Normal-InventoryClick $sw 70 216
        Normal-InventoryClick $sw 131 68 -Right
        Normal-InventoryClick $sw 131 94 -Right
        Normal-InventoryClick $sw 70 216
        Normal-InventoryClick $sw 222 67
        Normal-InventoryClick $sw 99 216
        Send-Key $sw 27 0x01
        $tool = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $tool 'atomic:wooden_pickaxe').count -ne 1 -or
            (Get-ItemStack $tool 'atomic:wooden_pickaxe').wear -ne 0 -or
            (Get-ItemStack $tool 'atomic:planks').count -ne 3 -or
            (Get-ItemStack $tool 'atomic:stick').count -ne 2) {
            throw 'Workbench did not craft the pickaxe with the expected ingredients'
        }
        Send-Key $sw 57 0x0a # empty hand
        Hold-Mine $sw 4200
        Start-Sleep 1
        $recovered = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $recovered 'atomic:crafting_table').count -ne 1) {
            throw 'Crafting table did not drop or was not picked up'
        }
        Choose-Item $sw $recovered 'atomic:wooden_pickaxe'
        Hold-Mine $sw 1600
        Start-Sleep 1
        $mined = Save-And-Read $sw $survivalPath
        if ((Get-ItemStack $mined 'atomic:cobblestone').count -ne 1 -or
            (Get-ItemStack $mined 'atomic:wooden_pickaxe').wear -ne 1) {
            throw 'Stone drop or pickaxe wear mismatch'
        }
        $survivalHash = (Get-FileHash $survivalPath).Hash
        Send-Key $sw 27 0x01
        Close-Game $sw $survival
        $again = Start-Client $launcher
        Select-World $again.MainWindowHandle 2
        Start-Sleep 1
        $reopened = Save-And-Read $again.MainWindowHandle $survivalPath
        if ((Get-FileHash $survivalPath).Hash -ne $survivalHash -or
            (Get-ItemStack $reopened 'atomic:wooden_pickaxe').wear -ne 1 -or
            (Get-FileHash $world).Hash -ne $oldWorld -or
            (Get-FileHash $profile).Hash -ne $profileBefore) {
            throw 'Reopen failed or survival affected creative world/profile'
        }
        $returnBase=Get-MarkerCount 'Atomic client menu: returned'
        # This reopened world has a free cursor. Navigate from it visibly back to the
        # client main menu rather than racing launcher re-enable on a fresh Play click.
        Send-Key $again.MainWindowHandle 27 0x01
        Send-Key $again.MainWindowHandle 13 0x1c # Save and return
        Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($returnBase+1)
        if ($again.HasExited -or (Get-FileHash $survivalPath).Hash -ne $survivalHash) {
            throw 'Saving and returning from reopened survival lost its world or closed the client'
        }
        Write-Host 'Play in survival: held mining, sideways log placement and unchanged drop, hand recipes, table placement, pickaxe craft, cobblestone drop, one wear and F5/reopen passed; creative file unchanged.'

        # Open the ore scenario the same way a player does: in-game settings, then a world.
        $practice = $again
        $pw = $practice.MainWindowHandle
        Open-MenuPage $pw 187 280 'Settings'
        Open-MenuPage $pw 136 267 'LocalRules'
        Send-Key $pw 76 0x26 # L, deliberately missing local pack
        Wait-UpdateLog "$root/start.log" 'Atomic client rules: rejected, previous rules preserved'
        $resourceDir = Join-Path (Split-Path (Split-Path $world)) 'resources'
        $rulePath = Join-Path $resourceDir 'rules-26.3.json'
        Copy-Item 'atomic-client/assets/rules-practice-26.3.json' $rulePath
        Send-Key $pw 76 0x26
        Wait-UpdateLog "$root/start.log" 'Atomic client rules: loaded 1 recipes, 2 tables'
        Set-Content -Path $rulePath -Value '{"schema":999}'
        $invalidHash = (Get-FileHash $rulePath).Hash
        Send-Key $pw 76 0x26
        Wait-UpdateLog "$root/start.log" 'Atomic client rules: rejected, previous rules preserved' 2
        if ((Get-FileHash $rulePath).Hash -ne $invalidHash) { throw 'Rejected import rewrote local rules' }
        Send-Key $pw 27 0x01 # Back to settings, keep the loaded package
        Send-Key $pw 27 0x01 # Back to title
        Select-World $pw 3
        $minePath = Join-Path (Split-Path $world) 'mine-practice.json'
        $newMine = Save-And-Read $pw $minePath
        $resourceKinds = @($newMine.world.materials | ForEach-Object { $_[1] })
        if ($newMine.version -ne 2 -or $resourceKinds -notcontains 'coal_ore' -or $resourceKinds -notcontains 'iron_ore') {
            throw 'The practice world should contain coal and iron without injecting either into old survival'
        }
        Send-Key $pw 13 0x1c
        Hold-Mine $pw 11400
        Start-Sleep 1
        $practiceLogs = Save-And-Read $pw $minePath
        Assert-Count $practiceLogs 'atomic:wood' 3
        Send-Key $pw 69 0x12
        for ($j=0; $j -lt 3; $j++) { Send-Key $pw 49 0x02 }
        Send-Key $pw 50 0x03
        Send-Key $pw 51 0x04
        Send-Key $pw 69 0x12
        $build = Save-And-Read $pw $minePath
        Choose-Item $pw $build 'atomic:crafting_table'
        Send-Click $pw 0 0 -Right
        Send-Key $pw 69 0x12
        Send-Key $pw 52 0x05
        Send-Key $pw 53 0x06 # insufficient ingredients for stone pickaxe
        $woodPick = Save-And-Read $pw $minePath
        Assert-Count $woodPick 'atomic:wooden_pickaxe' 1
        Assert-Count $woodPick 'atomic:stone_pickaxe' 0
        Send-Key $pw 69 0x12
        Send-Key $pw 57 0x0a
        Hold-Mine $pw 4400
        Start-Sleep 1
        Choose-Item $pw (Save-And-Read $pw $minePath) 'atomic:wooden_pickaxe'
        Hold-Mine $pw 1650
        Hold-Key $pw 68 0x20 235 # D, next stone lane
        Hold-Mine $pw 1650
        Hold-Key $pw 68 0x20 235
        Hold-Mine $pw 1650
        Start-Sleep 1
        $stones = Save-And-Read $pw $minePath
        Assert-Count $stones 'atomic:cobblestone' 3
        if ((Get-ItemStack $stones 'atomic:wooden_pickaxe').wear -ne 3) { throw 'Wood pick wear before ore mismatch' }
        Choose-Item $pw $stones 'atomic:crafting_table'
        Send-Click $pw 0 0 -Right
        Send-Key $pw 69 0x12
        Send-Key $pw 53 0x06 # actual recipe through the imported loader
        $stonePick = Save-And-Read $pw $minePath
        Assert-Count $stonePick 'atomic:cobblestone' 0
        Assert-Count $stonePick 'atomic:stone_pickaxe' 1
        Assert-Count $stonePick 'atomic:stick' 0
        # Four sticks were crafted, two were consumed per pickaxe.
        Send-Key $pw 69 0x12
        Send-Key $pw 57 0x0a
        Hold-Mine $pw 4400
        Start-Sleep 1
        Choose-Item $pw (Save-And-Read $pw $minePath) 'atomic:wooden_pickaxe'
        Hold-Mine $pw 8300 # can break iron, no iron drop with wood
        $failedIron = Save-And-Read $pw $minePath
        Assert-Count $failedIron 'atomic:raw_iron' 0
        if (@($failedIron.drops | Where-Object { $_.item -eq 'atomic:raw_iron' }).Count -ne 0 -or
            (Get-ItemStack $failedIron 'atomic:wooden_pickaxe').wear -ne 4) { throw 'Wrong tool incorrectly yielded iron or did not wear' }
        Hold-Key $pw 68 0x20 235 # D, another sample of iron with stone in front
        Choose-Item $pw $failedIron 'atomic:stone_pickaxe'
        Hold-Mine $pw 2600
        Hold-Key $pw 87 0x11 230 # W, within range to pick up the ore drop
        Start-Sleep 1
        $iron = Save-And-Read $pw $minePath
        Assert-Count $iron 'atomic:raw_iron' 1
        if ((Get-ItemStack $iron 'atomic:stone_pickaxe').wear -ne 2) { throw 'Unexpected stone pick wear' }
        Hold-Key $pw 65 0x1e 720 # A, coal side
        Choose-Item $pw $iron 'atomic:wooden_pickaxe'
        if ($env:ATOMIC_GUI_PROBE -eq '1') {
            # Timing a strafe alone is not proof of what is under the actual rendered crosshair.
            # Steer using only normal keys; never move blocks/player or grant the missing item.
            $found=$false
            for ($attempt=0;$attempt -lt 15;$attempt++) {
                $marker='Atomic GUI mine ray: ';$seen=Get-MarkerCount $marker
                $null=Save-And-Read $pw $minePath
                Wait-UpdateLog "$root/start.log" $marker ($seen+1)
                $line=(Select-String -LiteralPath "$root/start.log" -SimpleMatch $marker | Select-Object -Last 1).Line
                if ($line -notmatch 'Atomic GUI mine ray: (\S+) feet (-?[0-9.]+),(-?[0-9.]+),(-?[0-9.]+)') {throw "Invalid game observation: $line"}
                $mat=$Matches[1];$x=[double]::Parse($Matches[2],[cultureinfo]::InvariantCulture);$z=[double]::Parse($Matches[4],[cultureinfo]::InvariantCulture)
                if ($mat -eq 'atomic:coal_ore' -and [math]::Abs($x-.5) -lt .45 -and [math]::Abs($z-4.14) -lt .28) {$found=$true;break}
                $dx=.5-$x;$dz=4.14-$z
                if ([math]::Abs($dx) -gt .15) {
                    $ms=[int][math]::Clamp([math]::Abs($dx)*222.,35.,180.)
                    if ($dx -lt 0) {Hold-Key $pw 65 0x1e $ms} else {Hold-Key $pw 68 0x20 $ms}
                } elseif ([math]::Abs($dz) -gt .08) {
                    $ms=[int][math]::Clamp([math]::Abs($dz)*222.,30.,150.)
                    if ($dz -lt 0) {Hold-Key $pw 87 0x11 $ms} else {Hold-Key $pw 83 0x1f $ms}
                } else {throw "Actual game ray diverges at the intended coal sightline: $line"}
            }
            if (!$found) {throw "Native keyboard navigation did not aim at coal: $line"}
        }
        Hold-Mine $pw 3200
        Start-Sleep 1
        $coal = Save-And-Read $pw $minePath
        Assert-Count $coal 'atomic:coal' 1
        $mineHash=(Get-FileHash $minePath).Hash
        Send-Key $pw 27 0x01 # release
        Send-Key $pw 27 0x01 # return confirmation
        Send-Key $pw 13 0x1c # Save and return to in-game menu
        Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($returnBase+2)
        Select-World $pw 3
        $againMine=Save-And-Read $pw $minePath
        Assert-Count $againMine 'atomic:coal' 1
        Assert-Count $againMine 'atomic:raw_iron' 1
        if ((Get-FileHash $minePath).Hash -ne $mineHash -or (Get-FileHash $world).Hash -ne $oldWorld -or
            (Get-FileHash $survivalPath).Hash -ne $survivalHash -or (Get-FileHash $profile).Hash -ne $profileBefore) {
            throw 'Practice reopen or existing profile/world preservation failed'
        }
        Write-Host 'Ordinary Play → in-game menu/rules settings → Ore practice: verified all steps to wooden pick, three mined stones, stone pick, rejected iron drop with wood, iron with stone, coal with wood, F5 and reopening.'
        $readyMarker = 'Atomic launcher: game process ended; Play ready'
        $readyBefore = [regex]::Matches((Get-Content -Raw "$root/start.log"), [regex]::Escape($readyMarker)).Count
        Post-Input $pw 0x10 0 0
        if (!$practice.WaitForExit(8000)) {throw 'Practice window did not close'}
        Wait-UpdateLog "$root/start.log" $readyMarker ($readyBefore+1)
        $launcher.Refresh()
        $launcherRect = [AtomicInput+Rect]::new()
        if ($launcher.HasExited -or !$launcher.MainWindowHandle -or
            ![AtomicInput]::GetClientRect($launcher.MainWindowHandle, [ref]$launcherRect) -or $launcherRect.Right -lt 400) {
            throw 'Launcher reported Play ready but has no usable window'
        }
        Start-Sleep -Milliseconds 500
        $replay = Start-Client $launcher
        if ($replay.Id -eq $practice.Id) { throw 'Repeated Play did not create a new client' }
        Select-World $replay.MainWindowHandle 3
        $fromReclick = Save-And-Read $replay.MainWindowHandle $minePath
        Assert-Count $fromReclick 'atomic:raw_iron' 1
        Assert-Count $fromReclick 'atomic:coal' 1
        if ((Get-FileHash $minePath).Hash -ne $mineHash) { throw 'Repeated Play reset the selected practice world' }
        Close-Game $replay.MainWindowHandle $replay
        Write-Host 'After the child actually exited and Play was ready, another genuine launcher click opened a fresh menu process and its existing world.'
        Test-NewFurnace $launcher $minePath $mineHash
        Test-ReservedGrid $launcher $minePath $mineHash
        Test-ContainerPractice $launcher
        Test-SlabPractice $launcher
        Test-StairPractice $launcher
        Test-GatePractice $launcher $minePath

        # Keep the directly callable legacy entries genuinely working: they must open
        # their own worlds, not merely leave static strings in the executable.
        $directCases = @(
            @{Flag='--atomic-game';Title='Atomic Client · prototype';Path=$world;Digest=$oldWorld},
            @{Flag='--atomic-survival';Title='Atomic Client · survival trial';Path=$survivalPath;Digest=$survivalHash}
        )
        foreach ($case in $directCases) {
            $directLog = Join-Path $root ("legacy"+$case.Flag+".log")
            $direct = Start-Process $active -ArgumentList $case.Flag -WorkingDirectory $root -RedirectStandardError $directLog -PassThru
            $native = Wait-AtomicWindow $case.Title
            if ($native.Id -ne $direct.Id) { throw 'A legacy entry matched the wrong process' }
            Wait-UpdateLog $directLog ('Atomic client entry: '+$case.Flag)
            Start-Sleep 1
            $actual = Save-And-Read $native.MainWindowHandle $case.Path
            if ((Get-FileHash $case.Path).Hash -ne $case.Digest) { throw ('Legacy entry changed the wrong world: '+$case.Flag) }
            if ($case.Flag -eq '--atomic-game') { Assert-HorizontalLog $actual '0,1,3' }
            else { Assert-Count $actual 'atomic:cobblestone' 1 }
            Post-Input $native.MainWindowHandle 0x10 0 0
            if (!$direct.WaitForExit(8000)) { throw ('Legacy window did not close: '+$case.Flag) }
        }
        Write-Host 'The exact same candidate entered the game menu through ordinary Play and both native legacy worlds through their direct CLI flags.'

        # Explorer is intentionally separate from the repeated process and GPU
        # tests. Verify the genuine command, then navigate and play in the same
        # client after explicitly returning to it from the shell foreground.
        # The direct legacy processes above were not launcher children. Bring
        # the same existing launcher forward as a user would before clicking.
        $launcher.Refresh()
        $lh=$launcher.MainWindowHandle
        $rect=[AtomicInput+Rect]::new()
        if ($launcher.HasExited -or !$lh -or ![AtomicInput]::GetClientRect($lh,[ref]$rect) -or $rect.Right -lt 400) {
            throw 'Launcher no longer has a usable window after native legacy entry checks'
        }
        $shell=New-Object -ComObject WScript.Shell
        if ([AtomicInput]::GetForegroundWindow() -ne $lh -and !$shell.AppActivate($launcher.Id)) {
            throw 'Could not activate the existing launcher after closing direct legacy clients'
        }
        for ($i=0; $i -lt 12 -and [AtomicInput]::GetForegroundWindow() -ne $lh; $i++) {
            Start-Sleep -Milliseconds 250
        }
        if ([AtomicInput]::GetForegroundWindow() -ne $lh) {throw 'Launcher never returned to the foreground before Play'}
        Start-Sleep -Milliseconds 350
        Write-Host 'The existing launcher is foreground and has a usable window before clicking Home Play after both direct clients.'
        $entry=Get-MarkerCount 'Atomic client entry: --atomic-menu'
        $folderGame=Start-Client $launcher
        Wait-UpdateLog "$root/start.log" 'Atomic client entry: --atomic-menu' ($entry+1)
        $fw=$folderGame.MainWindowHandle
        Open-Resources $fw
        $opened=Get-MarkerCount 'Atomic resources: folder open requested'
        Send-MenuClick $fw 136 92
        Wait-UpdateLog "$root/start.log" 'Atomic resources: folder open requested' ($opened+1)
        $shell=New-Object -ComObject WScript.Shell
        $focused=$shell.AppActivate($folderGame.Id)
        Write-Host "Returned focus after the shell folder request: $focused"
        Start-Sleep -Milliseconds 750
        $t=Get-MarkerCount 'Atomic client menu screen: Title'
        Send-Key $fw 27 0x01
        Send-Key $fw 27 0x01
        Wait-UpdateLog "$root/start.log" 'Atomic client menu screen: Title' ($t+1)
        Select-World $fw 1
        if ((Get-FileHash $world).Hash -ne $oldWorld) {throw 'Returning after opening the pack folder touched the world'}
        Close-Game $fw $folderGame
        Write-Host 'The visible native folder button sent a successful Windows shell request and returned through Title to the unchanged world.'
        Post-Input $launcher.MainWindowHandle 0x10 0 0
        if (!$launcher.WaitForExit(8000)) { throw 'Launcher did not close before offline test' }

        # A separate candidate process inherits this unreachable loopback proxy only.
        # Nothing changes on the runner or in the real updater configuration.
        $offlineDir = Join-Path $root offline
        New-Item -ItemType Directory $offlineDir | Out-Null
        $active = Join-Path $offlineDir $exeName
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
        $offline = Wait-AtomicWindow $launcherTitle
        Wait-UpdateLog "$root/offline.log" 'Atomic update: unavailable'
        # The window title can exist before the first rendered frame.
        Start-Sleep -Seconds 3
        Send-Click $offline.MainWindowHandle 530 585 -Move
        Wait-UpdateLog "$root/offline.log" 'Atomic update: manual check started'
        Wait-UpdateLog "$root/offline.log" 'Atomic update: unavailable' 2
        if ($offline.HasExited) { throw 'Offline update check closed launcher' }
        Write-Host 'The Home update button completed a real retry when offline (independent of the preceding online result).'
    }
    if ($integration) {
        foreach ($p in $guardFiles.Keys) {if ((Get-FileHash -LiteralPath $p).Hash -ne $guardFiles[$p]) {throw "Stable profile modified: $p"}}
        if (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/survival.pre-registry-v8.json')) {throw 'Preview migrated a stable world'}
        Write-Host "Preview real GUI kept $($guardFiles.Count) stable/Minecraft canaries byte-identical; separate play, save, update button and restart all tested."
    }
} finally {
    Get-Process -Name $script:AtomicProcessName -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith("$root\") } | Stop-Process -Force
}
