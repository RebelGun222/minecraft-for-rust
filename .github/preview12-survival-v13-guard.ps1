# Dot-source ONLY in fresh independent -Historical12Guard invocation.
# Source #12 admits v12 and rejects v13 in Save::decode with the exact
# "Unsupported survival save version or inventory" screen, not an unknown field.
# Source files are actual separately exported current native writer outputs.
# Exact prior build has NO Survival error log; verify the rendered refusal.
# Pure fixture contract; independently synthetic dry-tested without any native actions.
function Assert-Preview12V13FixtureContract($v13,$pre) {
    $newRows=@($v13.world.shared_cubes | Where-Object {$_ -is [array]})
    $oldRows=@($pre.world.shared_cubes | Where-Object {$_ -is [array]})
    $birchBefore=@($pre.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:birch_planks'})
    $birchAfter=@($v13.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:birch_planks'})
    $axe=@($pre.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:wooden_axe'})
    $axeAfter=@($v13.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:wooden_axe'})
    if ($v13.version -ne 13 -or $v13.world.version -ne 10 -or $v13.world.survival_format -cne 'atomic-survival-shared-v13' -or
        $newRows.Count -ne 2 -or @($newRows | Where-Object {$_[1] -ceq 'atomic:birch_planks' -and ($_[0] -join ',') -ceq '0,1,2'}).Count -ne 1 -or
        @($newRows | Where-Object {$_[1] -ceq 'atomic:stone_bricks' -and ($_[0] -join ',') -ceq '2,1,4'}).Count -ne 1 -or
        $pre.version -ne 12 -or $pre.world.version -ne 9 -or $pre.world.survival_format -cne 'atomic-survival-shared-v12' -or
        $oldRows.Count -ne 1 -or $oldRows[0][1] -cne 'atomic:stone_bricks' -or ($oldRows[0][0] -join ',') -cne '2,1,4' -or
        $birchBefore.Count -ne 1 -or $birchBefore[0].count -ne 2 -or $birchAfter.Count -ne 1 -or $birchAfter[0].count -ne 1 -or
        $axe.Count -ne 1 -or $axe[0].wear -ne 5 -or $axeAfter.Count -ne 1 -or $axeAfter[0].wear -ne 5) {throw 'Files do not represent exact GUI-produced v13 and pre-v13 writer migration'}
    $oldCells=@($pre.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
    $newCells=@($v13.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
    if (($oldCells -join ';') -cne '0,0,1;0,0,2;0,0,3;0,0,4;0,0,5;2,0,4;2,1,4' -or ($newCells -join ';') -cne ((@($oldCells)+@('0,1,2') | Sort-Object) -join ';')) {throw 'Expected exact old floor and brick plus one real birch placement compared to v12'}
}
function New-Preview12NegativeControl([string]$healthyRaw) {
    if ($healthyRaw -notmatch '^\s*\{\s*"version"\s*:\s*12(?=\s*,)') {throw 'Expected canonical v12 predecessor outer version'}
    $before=$healthyRaw | ConvertFrom-Json
    if ($before.version -ne 12 -or $before.world.version -ne 9 -or $before.world.survival_format -cne 'atomic-survival-shared-v12') {throw 'Expected accepted v12 control'}
    $negative=[regex]::new('^(\s*\{\s*"version"\s*:\s*)12(?=\s*,)').Replace($healthyRaw,'${1}13',1)
    if (($negative | ConvertFrom-Json).version -ne 13) {throw 'Negative version mutation failed'}
    return $negative
}
# The v16 writer adds a root RNG field. Frozen #12's strict serde Save
# rejects it *before* version decode; a version-only v13 control does not
# have the same source-defined error. This independent control changes only
# the real healthy v12 copy by adding that one unknown field.
function New-Preview12RngFieldNegativeControl([string]$HealthyRaw) {
    $before=$HealthyRaw | ConvertFrom-Json
    if($before.version -ne 12 -or $before.world.version -ne 9 -or $before.world.survival_format -cne 'atomic-survival-shared-v12' -or
        $before.PSObject.Properties.Name -ccontains 'stochastic_ore_rng'){throw 'Expected accepted v12 source before independent unknown-field control'}
    $r=[regex]::new('(\}\s*)$')
    if($r.Matches($HealthyRaw).Count -ne 1){throw 'Ambiguous canonical v12 end brace'}
    $negative=$r.Replace($HealthyRaw,',"stochastic_ore_rng":{"lo":"5d9fa095462ac77a","hi":"23bd3d16f45d2f73"}${1}',1)
    $d=$negative|ConvertFrom-Json
    if($d.version -ne 12 -or $d.world.version -ne 9 -or $d.stochastic_ore_rng.lo -cne '5d9fa095462ac77a' -or $d.stochastic_ore_rng.hi -cne '23bd3d16f45d2f73'){throw 'Unknown-field control mutation failed'}
    return $negative
}
# Only an actively owned, empty, exactly named lock is represented by its
# metadata during a live Windows handle. No save/other .lock is exempt from
# opening and hashing. On process exit the same witness is read from disk;
# the complete directory snapshot must match (including the lock mtime).
function Get-Preview12GuardFileWitness([string]$Path,[string]$ExpectedEngineLock,[bool]$EngineAlive) {
    $f=Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw 'Expected regular file witness'}
    $size=$f.Length;$stamp=$f.LastWriteTimeUtc.Ticks;$attrs=[int]$f.Attributes
    $isLock=[string]::Equals($f.FullName,[IO.Path]::GetFullPath($ExpectedEngineLock),[StringComparison]::OrdinalIgnoreCase)
    if ($isLock -and (!$f.Name.Equals('survival.lock',[StringComparison]::OrdinalIgnoreCase) -or $size -ne 0)) {throw 'Invalid named empty engine lock'}
    if ($isLock -and $EngineAlive) {
        # The SHA-256 of exactly zero bytes is fixed. Do not retry opening
        # Win32's live exclusive file with different permissions or sharing.
        $hash='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
    } else {
        $hash=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
    }
    $f.Refresh()
    if (!$f.Exists -or $f.Length -ne $size -or $f.LastWriteTimeUtc.Ticks -ne $stamp -or [int]$f.Attributes -ne $attrs) {throw 'File changed during historical guard hash'}
    return "$size|$stamp|$attrs|$hash"
}
function Test-Preview12SurvivalV13Guard {
    param(
        [Parameter(Mandatory)]$Launcher,
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string]$World,
        [Parameter(Mandatory)][string]$HistoricalPath,
        [Parameter(Mandatory)][string]$Log,
        [Parameter(Mandatory)][string]$V13Fixture,
        [Parameter(Mandatory)][string]$PreV13Fixture
    )
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -ne 'true') {throw 'Historical Survival safety test requires Windows GitHub CI'}
    $Root=[IO.Path]::GetFullPath($Root)
    $runner=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')+'\'
    $expectedRoot=$runner+'atomic-preview12-guard-'
    $expectedProfile=Join-Path $Root 'local/AtomicIntegration26.4/standalone/worlds/default.json'
    if (!$Root.StartsWith($expectedRoot,[StringComparison]::OrdinalIgnoreCase) -or $Root.Substring($expectedRoot.Length) -notmatch '^[0-9a-f]{32}$' -or
        [IO.Path]::GetFullPath($World) -ne [IO.Path]::GetFullPath($expectedProfile) -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne (Join-Path $Root 'local') -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne (Join-Path $Root 'roaming')) {throw 'Refusing work outside the updater synthetic profile'}
    $World=(Resolve-Path -LiteralPath $World).Path
    $HistoricalPath=(Resolve-Path -LiteralPath $HistoricalPath).Path
    $V13Fixture=(Resolve-Path -LiteralPath $V13Fixture).Path
    $PreV13Fixture=(Resolve-Path -LiteralPath $PreV13Fixture).Path
    $Log=(Resolve-Path -LiteralPath $Log).Path
    $exportRoot=$runner+'preview12-survival-guard-input-'
    if (!$V13Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        !$PreV13Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        (Split-Path $V13Fixture -Parent) -ne (Split-Path $PreV13Fixture -Parent) -or
        (Split-Path (Split-Path $V13Fixture -Parent) -Leaf) -notmatch '^preview12-survival-guard-input-[0-9a-f]{32}$' -or
        (Split-Path (Split-Path $V13Fixture -Parent) -Parent) -ne $runner.TrimEnd('\') -or
        (Split-Path $V13Fixture -Leaf) -ne 'survival.json' -or
        (Split-Path $PreV13Fixture -Leaf) -ne 'survival.pre-v13.json' -or
        !$Log.StartsWith($Root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Expected separately exported actual native Survival v13 and rollback copies'}
    function V13Guard-NoReparse([string]$p) {
        $i=Get-Item -LiteralPath $p -Force
        while ($i -and $i.FullName.StartsWith($runner,[StringComparison]::OrdinalIgnoreCase)) {
            if ($i.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Reparse point not permitted: $($i.FullName)"}
            $i=if ($i.PSIsContainer) {$i.Parent} else {$i.Directory}
        }
    }
    foreach($p in @($World,$HistoricalPath,$Log,$V13Fixture,$PreV13Fixture)) {V13Guard-NoReparse $p}
    function V13Guard-ExportPair {
        $members=@(Get-ChildItem -LiteralPath (Split-Path $V13Fixture -Parent) -Force)
        if ($members.Count -ne 2 -or @($members | Where-Object {$_.PSIsContainer}).Count -or
            (($members.Name | Sort-Object) -join ';') -cne 'survival.json;survival.pre-v13.json') {throw 'Unexpected neighbor in exported synthetic writer pair'}
        foreach($member in $members){V13Guard-NoReparse $member.FullName}
    }
    V13Guard-ExportPair
    $hash12='6635f4a84397c769862c371fbafc777b147afad8aa4756addfe8adcf61fcce57'
    $Launcher.Refresh()
    if ($Launcher.HasExited -or !$Launcher.MainWindowHandle -or $HistoricalPath -ne (Join-Path $Root 'Atomic-26.4-Preview.exe') -or
        $Launcher.Path -ne $HistoricalPath -or $Launcher.MainWindowTitle -ne 'Atomic Preview 26.4 #12' -or
        (Get-Item -LiteralPath $HistoricalPath).Length -ne 7800320 -or (Digest $HistoricalPath) -ne $hash12) {throw 'Not exact distributed Preview #12 executable'}
    $v13=Get-Content -LiteralPath $V13Fixture -Raw | ConvertFrom-Json
    $pre=Get-Content -LiteralPath $PreV13Fixture -Raw | ConvertFrom-Json
    Assert-Preview12V13FixtureContract $v13 $pre
    $dir=Split-Path $World -Parent
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-shared-v13.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
    # This updater has never opened Survival. Refuse rather than overwrite any existing save.
    foreach($p in @($save,$backup,$lock)) {if (Test-Path -LiteralPath $p) {throw "Unexpected pre-existing synthetic Survival path: $p"}}
    $profilePath=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
    V13Guard-NoReparse $profilePath
    function V13Guard-Snapshot([switch]$WithoutSave) {
        $lines=foreach($base in @((Join-Path $Root 'local'),(Join-Path $Root 'roaming'),(Join-Path $Root '.atomic-standalone-updates'))) {
            foreach($f in @(Get-ChildItem -LiteralPath $base -Recurse -Force)) {
                V13Guard-NoReparse $f.FullName
                if ($f.PSIsContainer) {
                    # The stock historical client prepares this exact initially absent
                    # empty resources directory on Play; it must never gain children.
                    $resources=Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/resources'
                    if ($f.FullName -eq $resources) {
                        if (@(Get-ChildItem -LiteralPath $resources -Force).Count) {throw 'Unexpected files in the exact empty historical resource root'}
                    } else { "$($f.FullName)|directory|$([int]$f.Attributes)" }
                    continue # directory mtime reflects a normal F5 atomic file replacement
                }
                if ($WithoutSave -and $f.FullName -eq $save) {continue}
                "$($f.FullName)|$(V13Guard-FileWitness $f.FullName)"
            }
        }
        return (($lines | Sort-Object) -join "`n")
    }
    function V13Guard-FileWitness([string]$p) {
        V13Guard-NoReparse $p
        $activeHistorical=($null -ne $client -and !$client.HasExited -and $client.Path -ceq $HistoricalPath)
        return (Get-Preview12GuardFileWitness $p $lock $activeHistorical)
    }
    $client=$null # prevent inherited outer Play process from authorizing a transient lock witness
    $sourceA=V13Guard-FileWitness $V13Fixture
    $sourceB=V13Guard-FileWitness $PreV13Fixture
    $before=V13Guard-Snapshot
    $ownSave=$false; $ownBackup=$false
    function V13Guard-Count([string]$m) {return [regex]::Matches([string](Get-Content -LiteralPath $Log -Raw),[regex]::Escape($m)).Count}
    function V13Guard-MenuClick([IntPtr]$w,[double]$X,[double]$Y) {
        $cr=[AtomicPreviewInput+Rect]::new()
        if (!$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$cr)) {throw 'Missing native client rectangle'}
        $fit=[Math]::Max(.01,[Math]::Min(($cr.Right-12)/480,($cr.Bottom-12)/340));$k=[Math]::Min(1.95,$fit*.865)
        Click-Native $w ([int][Math]::Round(($cr.Right-480*$k)/2+$k*$X)) ([int][Math]::Round(($cr.Bottom-340*$k)/2+$k*$Y))
    }
    function V13Guard-Key([IntPtr]$w,[int]$VK,[int]$Scan) {
        $down=($Scan -shl 16) -bor 1; Post-Native $w 0x100 $VK $down; Start-Sleep -Milliseconds 250
        Post-Native $w 0x101 $VK ($down -bor 0xc0000000L); Start-Sleep -Milliseconds 250
    }
    function V13Guard-Open {
        $entry='Atomic client entry: --atomic-menu';$a=V13Guard-Count $entry
        $title='Atomic client menu screen: Title';$b=V13Guard-Count $title
        $solo='Atomic client menu screen: Solo';$c=V13Guard-Count $solo
        $mode='Atomic client world: Survival';$d=V13Guard-Count $mode
        # Caller observed actual prior client-ready marker; allow its next rendered Home frame.
        Start-Sleep -Milliseconds 350
        Click-Native $Launcher.MainWindowHandle 314 337
        $p=Wait-Window $HistoricalPath 'Atomic Client · Main menu'
        if ($p.Id -eq $Launcher.Id -or $p.Path -ne $HistoricalPath) {throw 'Play did not launch independent historical client'}
        # Assign in caller scope so a failure during menu navigation still closes this exact process.
        Set-Variable -Name client -Value $p -Scope 1
        Wait-Log $Log $entry ($a+1); Wait-Log $Log $title ($b+1); Start-Sleep -Milliseconds 500
        V13Guard-MenuClick $p.MainWindowHandle 240 163; Wait-Log $Log $solo ($c+1)
        V13Guard-MenuClick $p.MainWindowHandle 344 92; Wait-Log $Log $mode ($d+1)
    }
    # PrintWindow client-only first; if GL does not paint it, capture only verified
    # foreground client bounds. Never capture the desktop or any other HWND.
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AtomicV13GuardCapture {
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w,IntPtr dc,uint flags);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w,ref Point p);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
'@
    Add-Type -AssemblyName System.Drawing
    # Windows PowerShell 5.1 has .NET Framework WinRT Task interop. Run this
    # bundled scriptblock in the local OS executable only; no downloads.
    $ocrScript=@'
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.IRandomAccessStreamWithContentType,Windows.Storage.Streams,ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Ocr.OcrEngine,Windows.Media.Ocr,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Ocr.OcrResult,Windows.Media.Ocr,ContentType=WindowsRuntime] | Out-Null
[Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime] | Out-Null
$method=@([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {$_.Name -eq 'AsTask' -and $_.IsGenericMethodDefinition -and $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})
if ($method.Count -ne 1) {throw 'WinRT async method unavailable'}
function Await($operation,[Type]$resultType) {
 $task=$method[0].MakeGenericMethod($resultType).Invoke($null,@($operation));$task.GetAwaiter().GetResult()
}
$file=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:ATOMIC_GUARD12_OCR_FILE)) ([Windows.Storage.StorageFile])
$stream=Await ($file.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
try {
 $decoder=Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
 $bitmap=Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
 try {
  $lang=[Windows.Globalization.Language]::new('en-US')
  $engine=[Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($lang)
  if (!$engine) {throw 'Windows English OCR not installed'}
  $result=Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
  [Console]::WriteLine($result.Text)
 } finally {$bitmap.Dispose()}
} finally {$stream.Dispose()}
'@
    $ocrEncoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($ocrScript))
    function V13Guard-ReadScreen([IntPtr]$w,[string]$label,[switch]$Healthy,[switch]$UnknownRng) {
        $cr=[AtomicPreviewInput+Rect]::new()
        if (!$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$cr) -or $cr.Right -lt 420 -or $cr.Bottom -lt 160) {throw 'No adequate native client rectangle for refusal'}
        $bitmap=[Drawing.Bitmap]::new($cr.Right,$cr.Bottom)
        $gfx=[Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc=$gfx.GetHdc();try {$painted=[AtomicV13GuardCapture]::PrintWindow($w,$dc,3)} finally {$gfx.ReleaseHdc($dc)}
            $bg=$bitmap.GetPixel(5,5)
            $diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bitmap.GetPixel([int]($cr.Right*$i/5),[int]($cr.Bottom*$j/5)).ToArgb()}}) | Sort-Object -Unique).Count
            if (!$painted -or ($Healthy -and $diversity -lt 2) -or (!$Healthy -and ([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3))) {
                if ([AtomicV13GuardCapture]::GetForegroundWindow() -ne $w) {throw 'Client PrintWindow did not paint; cannot safely capture nonforeground client'}
                $pos=[AtomicV13GuardCapture+Point]::new()
                if (![AtomicV13GuardCapture]::ClientToScreen($w,[ref]$pos)) {throw 'Unable to obtain actual client bounds'}
                $gfx.CopyFromScreen($pos.X,$pos.Y,0,0,$bitmap.Size)
                if ([AtomicV13GuardCapture]::GetForegroundWindow() -ne $w) {throw 'Foreground changed during capture'}
            }
            if ($Healthy) {
                $diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bitmap.GetPixel([int]($cr.Right*$i/5),[int]($cr.Bottom*$j/5)).ToArgb()}}) | Sort-Object -Unique).Count
                if ($diversity -lt 2) {throw 'Healthy control capture is uniformly blank'}
            }
            if (!$Healthy) { foreach ($point in @(@(5,5),@(($cr.Right-5),($cr.Bottom-5)))) {
                $bg=$bitmap.GetPixel($point[0],$point[1])
                if ([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3) {throw 'Historical rendered refusal background is absent'}
            }}
            $full=Join-Path $Root ("historical-survival-v13-$label.png")
            $bitmap.Save($full,[Drawing.Imaging.ImageFormat]::Png)
            # Fingerprint source-authored rendered text bands, not an arbitrary
            # dark screen. Detail crop covers the source-authored error; negative and real files must render the same denial.
            # Unknown-field detail ends with byte-dependent column number far
            # beyond this bounded prefix; compare the source-authored error
            # prefix, never demand equal column numbers from two file sizes.
            $detailWidth=if($UnknownRng){[Math]::Min(420,$cr.Right-20)}else{[Math]::Min(780,$cr.Right-20)}
            $regions=@(@(18,13,([Math]::Min(780,$cr.Right-20)),41),@(18,62,$detailWidth,29),@(18,98,125,32))
            $fingerprints=@();$ink=@()
            foreach($rect in $regions) {
                $bytes=[Collections.Generic.List[byte]]::new();$n=0
                for($y=$rect[1];$y -lt ($rect[1]+$rect[3]);$y++) {
                    for($x=$rect[0];$x -lt ($rect[0]+$rect[2]);$x++) {
                        $pixel=$bitmap.GetPixel($x,$y)
                        $bytes.Add($pixel.R);$bytes.Add($pixel.G);$bytes.Add($pixel.B)
                        if ([Math]::Abs($pixel.R-24) -gt 15 -or [Math]::Abs($pixel.G-27) -gt 15 -or [Math]::Abs($pixel.B-38) -gt 15) {$n++}
                    }
                }
                $fingerprints+=([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes.ToArray())).ToLowerInvariant())
                $ink+=$n
            }
            $fingerprint=($fingerprints -join ':')
            if ($Healthy) {return @{Signature=$fingerprint; Ink=$ink; Ocr=$false}}
            if ($ink[0] -lt 100 -or $ink[1] -lt 40 -or $ink[2] -lt 20) {throw 'Refusal heading, detail or Esc text band is blank'}
            # Crop/enlarge the three source-authored text lines; OCR only this native HWND image.
            $width=[Math]::Min(1200,$cr.Right);$height=145
            $crop=[Drawing.Bitmap]::new($width*2,$height*2);$cg=[Drawing.Graphics]::FromImage($crop)
            try {
                $cg.InterpolationMode=[Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $cg.DrawImage($bitmap,[Drawing.Rectangle]::new(0,0,$width*2,$height*2),[Drawing.Rectangle]::new(0,0,$width,$height),[Drawing.GraphicsUnit]::Pixel)
                $file=Join-Path $Root ("historical-survival-v13-$label-ocr.png");$crop.Save($file,[Drawing.Imaging.ImageFormat]::Png)
            } finally {$cg.Dispose();$crop.Dispose()}
            $old=$env:ATOMIC_GUARD12_OCR_FILE;$env:ATOMIC_GUARD12_OCR_FILE=$file
            $readable=$false
            try {
                $stdout=Join-Path $Root ("historical-survival-v13-$label-ocr.out")
                $stderr=Join-Path $Root ("historical-survival-v13-$label-ocr.err")
                $ocr=Start-Process -FilePath "$env:WINDIR/System32/WindowsPowerShell/v1.0/powershell.exe" -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$ocrEncoded) -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
                if (!$ocr.WaitForExit(12000)) {Stop-Process -Id $ocr.Id -Force;$null=$ocr.WaitForExit(3000);throw 'Local OCR timed out'}
                $text=Get-Content -LiteralPath $stdout -Raw
                $compact=([string]$text).ToLowerInvariant() -replace '[^a-z0-9]',''
                $detail=if($UnknownRng){'unknownfieldstochasticorerng'}else{'unsupportedsurvivalsaveversionorinventory'}
                $readable=$ocr.ExitCode -eq 0 -and $compact.Contains('atomicclientcouldnotopentheworld') -and $compact.Contains($detail) -and $compact.Contains('escexit')
                if ($readable) {Write-Host "Actual #12 refusal OCR ($label): $text; screenshot SHA $(Digest $full)"}
                else {Write-Host "OCR unavailable/unreadable in $label; strict negative-control pixel signature required."}
            } catch {Write-Host "Local OCR unavailable in ${label}: $($_.Exception.Message); strict control signature required."} finally {$env:ATOMIC_GUARD12_OCR_FILE=$old}
            Write-Host "Actual #12 text-band signature ($label): $fingerprint; ink $($ink -join ','); screenshot SHA $(Digest $full)"
            return @{Signature=$fingerprint;Ink=$ink;Ocr=$readable}

        } finally {$gfx.Dispose();$bitmap.Dispose()}
    }
    function V13Guard-Verify {
        V13Guard-ExportPair
        if ((V13Guard-Snapshot) -cne $installed -or (V13Guard-FileWitness $V13Fixture) -cne $sourceA -or (V13Guard-FileWitness $PreV13Fixture) -cne $sourceB -or
            (Digest $HistoricalPath) -ne $hash12) {throw 'Historical #12 changed Survival/rollback/neighbor file bytes or timestamps'}
    }
    try {
        # Healthy contrast uses the very same actual exported v12 predecessor,
        # never a synthetic healthy file. Force observable F5 (mtime changes),
        # then require the exact writer bytes and one old brick remain.
        $ownSave=$true; Copy-Item -LiteralPath $PreV13Fixture -Destination $save
        if ((Digest $save) -ne (Digest $PreV13Fixture)) {throw 'Healthy v12 copy failed'}
        $ready='Atomic launcher: game process ended; Play ready';$readyBefore=V13Guard-Count $ready
        V13Guard-Open;Start-Sleep -Milliseconds 500
        if (!(Test-Path -LiteralPath $lock -PathType Leaf) -or (Get-Item -LiteralPath $lock).Length -ne 0) {throw 'Historical Survival did not acquire expected empty world lock'}
        # Keep this actual lock file through negative/real refusal; its own
        # hash and mtime then become part of the full protected neighbor set.
        $neighbor=V13Guard-Snapshot -WithoutSave
        $oldLines=@(($before -split "`n")|Where-Object {$_})
        $newLines=@(($neighbor -split "`n")|Where-Object {$_ -and !$_.StartsWith($lock+'|',[StringComparison]::OrdinalIgnoreCase)})
        if (($oldLines -join "`n") -cne ($newLines -join "`n")) {throw 'Healthy v12 opening changed files except its expected empty lock'}
        $past=[DateTime]::UtcNow.AddDays(-1);[IO.File]::SetLastWriteTimeUtc($save,$past)
        V13Guard-Key $client.MainWindowHandle 116 0x3f
        for($i=0;$i -lt 20 -and [IO.File]::GetLastWriteTimeUtc($save) -le $past.AddSeconds(1);$i++){Start-Sleep -Milliseconds 250}
        if ([IO.File]::GetLastWriteTimeUtc($save) -le $past.AddSeconds(1) -or (Digest $save) -ne (Digest $PreV13Fixture)) {throw 'Historical #12 did not actually F5 round-trip the real v12 predecessor byte-identically'}
        if ((V13Guard-Snapshot -WithoutSave) -cne $neighbor -or (V13Guard-FileWitness $V13Fixture) -cne $sourceA -or (V13Guard-FileWitness $PreV13Fixture) -cne $sourceB) {throw 'Healthy v12 opening/F5 changed neighbor or source files'}
        $healthyScreen=V13Guard-ReadScreen $client.MainWindowHandle 'healthy-v12-control' -Healthy
        $healthySaved=V13Guard-Snapshot
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        if ((V13Guard-Snapshot) -cne $healthySaved) {throw 'Healthy v12 exit changed saved bytes or mtime'}
        # Known synthetic negative: valid actual predecessor copy changing ONLY
        # the outer version to an unsupported version 13. #12 Save::decode
        # must render the same exact error as the actual v13 writer output.
        $healthyRaw=[IO.File]::ReadAllText($save)
        $negative=New-Preview12NegativeControl $healthyRaw
        [IO.File]::WriteAllText($save,$negative)
        $negativeBefore=V13Guard-Snapshot
        $returned='Atomic client menu: returned';$ret=V13Guard-Count $returned
        $title='Atomic client menu screen: Title';$tit=V13Guard-Count $title
        $readyBefore=V13Guard-Count $ready
        V13Guard-Open;Start-Sleep -Milliseconds 500
        $controlScreen=V13Guard-ReadScreen $client.MainWindowHandle 'known-negative-control'
        if ($controlScreen.Signature -ceq $healthyScreen.Signature) {throw 'Healthy and known refusal frames are indistinguishable'}
        V13Guard-Key $client.MainWindowHandle 116 0x3f
        $controlAfter=V13Guard-ReadScreen $client.MainWindowHandle 'known-negative-after-f5'
        if ($controlAfter.Signature -cne $controlScreen.Signature -or (V13Guard-Snapshot) -cne $negativeBefore) {throw 'Known refusal changed after F5'}
        V13Guard-Key $client.MainWindowHandle 27 0x01
        Wait-Log $Log $returned ($ret+1);Wait-Log $Log $title ($tit+2)
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        if ((V13Guard-Snapshot) -cne $negativeBefore) {throw 'Known invalid control changed on historical exit'}
        Remove-Item -LiteralPath $save
        if ((V13Guard-Snapshot -WithoutSave) -cne $neighbor) {throw 'Known invalid control changed neighboring files'}
        # Write disposable copies ONLY; source exports are never opened for writing.
        Copy-Item -LiteralPath $V13Fixture -Destination $save;$ownSave=$true
         $ownBackup=$true;Copy-Item -LiteralPath $PreV13Fixture -Destination $backup
        if ((Digest $save) -ne (Digest $V13Fixture) -or (Digest $backup) -ne (Digest $PreV13Fixture)) {throw 'Fixture copy failed'}
        $installed=V13Guard-Snapshot;V13Guard-Verify
        $returned='Atomic client menu: returned';$returnedBefore=V13Guard-Count $returned
        $title='Atomic client menu screen: Title';$titleBefore=V13Guard-Count $title
        $readyBefore=V13Guard-Count $ready
        V13Guard-Open
        Start-Sleep -Milliseconds 500
        $actual=V13Guard-ReadScreen $client.MainWindowHandle 'opened';V13Guard-Verify
        if (!$actual.Ocr -and $actual.Signature -cne $controlScreen.Signature) {throw 'Actual v13 refusal is neither OCR-proven nor identical to source-defined negative control'}
        if ($actual.Signature -ceq $healthyScreen.Signature) {throw 'Actual refusal indistinguishable from healthy control'}
        V13Guard-Key $client.MainWindowHandle 116 0x3f # F5 while rejected
        $after=V13Guard-ReadScreen $client.MainWindowHandle 'after-f5';V13Guard-Verify
        if ($after.Signature -cne $actual.Signature -or (!$after.Ocr -and $after.Signature -cne $controlScreen.Signature)) {throw 'F5 did not preserve the independently witnessed refusal screen'}
        if ((V13Guard-Count $returned) -ne $returnedBefore) {throw 'F5 unexpectedly dismissed refusal'}
        V13Guard-Key $client.MainWindowHandle 27 0x01
        Wait-Log $Log $returned ($returnedBefore+1);Wait-Log $Log $title ($titleBefore+2)
        V13Guard-Verify
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        V13Guard-Verify
        Write-Host 'Historical Preview #12 F5 round-tripped the real healthy v12, then visibly refused actual v13 writer output; F5, Esc and normal close preserved v13/pre-v13 copies and all neighboring file bytes and timestamps.'
        if ($env:ATOMIC_VERIFY_FRESH_GEOLOGY264 -eq '1') {
            # Reuse the already attested exact historical PE, actual client,
            # healthy control and a new source-defined unknown-RNG pixel control.
            # No additional update activation, network or historical binary.
            if (!$env:ATOMIC_V16_GUARD_DIR) {throw 'Actual fresh v16 native writer export absent; old #12 downgrade not verified'}
            $v16Dir=[IO.Path]::GetFullPath($env:ATOMIC_V16_GUARD_DIR)
            if ((Split-Path $v16Dir -Parent) -ne $runner.TrimEnd('\') -or (Split-Path $v16Dir -Leaf) -notmatch '^preview12-geology-v16-guard-input-[0-9a-f]{32}$') {throw 'Unexpected v16 synthetic export path'}
            $v16=Join-Path $v16Dir 'survival.json'
            V13Guard-NoReparse $v16Dir;V13Guard-NoReparse $v16
            function V16Guard-ExportWitness {
                $members=@(Get-ChildItem -LiteralPath $v16Dir -Force)
                if ($members.Count -ne 1 -or $members[0].PSIsContainer -or $members[0].FullName -cne $v16 -or $members[0].Length -gt 2MB) {throw 'Unexpected v16 export roster or bounded acceptance size'}
                return (V13Guard-FileWitness $v16)
            }
            $v16Source=V16Guard-ExportWitness
            . "$PSScriptRoot/atomic-fresh-geology264.ps1"
            $r=Get-FreshGeologyRoster264 (Get-Content -LiteralPath $v16 -Raw | ConvertFrom-Json) -Excavated
            if ($r.ContainsKey('0,0,5') -or $r.ContainsKey('0,-1,5') -or !$r.TryAdd('0,0,5','atomic:grass') -or !$r.TryAdd('0,-1,5','atomic:stone')) {throw 'Expected actual post-excavation v16 writer output'}
            Assert-InitialGeologyRoster264 $r
            V13Guard-Verify
            $neighbors=V13Guard-Snapshot -WithoutSave
            # Independent #12 strict-deserializer control: not v16 itself.
            $rngControl=New-Preview12RngFieldNegativeControl $healthyRaw
            [IO.File]::WriteAllText($save,$rngControl,[Text.UTF8Encoding]::new($false))
            if((V13Guard-Snapshot -WithoutSave) -cne $neighbors){throw 'Unknown-RNG historical control changed a neighbor'}
            $installed=V13Guard-Snapshot
            function V16Guard-Verify {
                V13Guard-Verify
                if ((V16Guard-ExportWitness) -cne $v16Source) {throw 'Historical #12 changed actual v16 writer export'}
            }
            V16Guard-Verify
            $returnedBefore=V13Guard-Count $returned;$titleBefore=V13Guard-Count $title;$readyBefore=V13Guard-Count $ready
            V13Guard-Open;Start-Sleep -Milliseconds 500
            $rngScreen=V13Guard-ReadScreen $client.MainWindowHandle 'unknown-rng-control' -UnknownRng;V16Guard-Verify
            if($rngScreen.Signature -ceq $healthyScreen.Signature -or $rngScreen.Signature -ceq $controlScreen.Signature){throw 'Unknown-RNG control did not independently render a distinguishable denial'}
            V13Guard-Key $client.MainWindowHandle 116 0x3f
            $rngAfter=V13Guard-ReadScreen $client.MainWindowHandle 'unknown-rng-control-after-f5' -UnknownRng;V16Guard-Verify
            if($rngAfter.Signature -cne $rngScreen.Signature -or (V13Guard-Count $returned) -ne $returnedBefore){throw 'F5 changed historical unknown-field control'}
            V13Guard-Key $client.MainWindowHandle 27 0x01
            Wait-Log $Log $returned ($returnedBefore+1);Wait-Log $Log $title ($titleBefore+2)
            V16Guard-Verify
            Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
            V16Guard-Verify
            # Only replace our own disposable previously verified control copy.
            # Its independently exported source and v12 rollback stay guarded.
            Remove-Item -LiteralPath $save
            [IO.File]::Copy($v16,$save,$false)
            if ((Digest $save) -cne (Digest $v16) -or (V13Guard-Snapshot -WithoutSave) -cne $neighbors) {throw 'v16 copy changed a neighbor'}
            $installed=V13Guard-Snapshot
            V16Guard-Verify
            $returnedBefore=V13Guard-Count $returned;$titleBefore=V13Guard-Count $title;$readyBefore=V13Guard-Count $ready
            V13Guard-Open;Start-Sleep -Milliseconds 500
            $geo=V13Guard-ReadScreen $client.MainWindowHandle 'actual-v16-opened' -UnknownRng;V16Guard-Verify
            if ($geo.Signature -ceq $healthyScreen.Signature -or (!$geo.Ocr -and $geo.Signature -cne $rngScreen.Signature)) {throw 'Actual v16 refusal not independently witnessed'}
            V13Guard-Key $client.MainWindowHandle 116 0x3f
            $geoAfter=V13Guard-ReadScreen $client.MainWindowHandle 'actual-v16-after-f5' -UnknownRng;V16Guard-Verify
            if ($geoAfter.Signature -cne $geo.Signature -or (V13Guard-Count $returned) -ne $returnedBefore) {throw 'Actual v16 refusal changed after F5'}
            V13Guard-Key $client.MainWindowHandle 27 0x01
            Wait-Log $Log $returned ($returnedBefore+1);Wait-Log $Log $title ($titleBefore+2)
            V16Guard-Verify
            Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
            V16Guard-Verify
            Write-Host 'Historical Preview #12 visibly refused the actual native fresh v16/world13 excavation save; F5/Esc/exit preserved its source/copy and all neighboring files, including actual v12 backup and v13 source exports.'
        }
    } finally {
        if ($client -and !$client.HasExited) {Stop-Process -Id $client.Id -Force -ErrorAction SilentlyContinue;$null=$client.WaitForExit(10000)}
        foreach($p in @($(if($ownSave){$save}),$(if($ownBackup){$backup}),$lock)) {
            if ($p -and (Test-Path -LiteralPath $p)) {V13Guard-NoReparse $p;Remove-Item -LiteralPath $p}
        }
        if ((V13Guard-Snapshot) -cne $before) {throw 'Synthetic profile did not return to exact pre-guard file hashes/timestamps'}
    }
}
