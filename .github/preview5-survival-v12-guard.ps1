# Dot-source ONLY after Test-Preview5SaveGuard, in atomic-preview-update.ps1.
# Source files are actual separately exported current native writer outputs.
# Exact prior build has NO Survival error log; verify the rendered refusal.
function Test-Preview5SurvivalV12Guard {
    param(
        [Parameter(Mandatory)]$Launcher,
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string]$World,
        [Parameter(Mandatory)][string]$HistoricalPath,
        [Parameter(Mandatory)][string]$Log,
        [Parameter(Mandatory)][string]$V12Fixture,
        [Parameter(Mandatory)][string]$PreV12Fixture
    )
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -ne 'true') {throw 'Historical Survival safety test requires Windows GitHub CI'}
    $Root=[IO.Path]::GetFullPath($Root)
    $runner=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')+'\'
    $expectedRoot=$runner+'atomic-preview-update-'
    $expectedProfile=Join-Path $Root 'local/AtomicIntegration26.4/standalone/worlds/default.json'
    if (!$Root.StartsWith($expectedRoot,[StringComparison]::OrdinalIgnoreCase) -or $Root.Substring($expectedRoot.Length) -notmatch '^[0-9a-f]{32}$' -or
        [IO.Path]::GetFullPath($World) -ne [IO.Path]::GetFullPath($expectedProfile) -or
        [IO.Path]::GetFullPath($env:LOCALAPPDATA) -ne (Join-Path $Root 'local') -or
        [IO.Path]::GetFullPath($env:APPDATA) -ne (Join-Path $Root 'roaming')) {throw 'Refusing work outside the updater synthetic profile'}
    $World=(Resolve-Path -LiteralPath $World).Path
    $HistoricalPath=(Resolve-Path -LiteralPath $HistoricalPath).Path
    $V12Fixture=(Resolve-Path -LiteralPath $V12Fixture).Path
    $PreV12Fixture=(Resolve-Path -LiteralPath $PreV12Fixture).Path
    $Log=(Resolve-Path -LiteralPath $Log).Path
    $exportRoot=$runner+'preview5-survival-guard-input-'
    if (!$V12Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        !$PreV12Fixture.StartsWith($exportRoot,[StringComparison]::OrdinalIgnoreCase) -or
        (Split-Path $V12Fixture -Parent) -ne (Split-Path $PreV12Fixture -Parent) -or
        (Split-Path (Split-Path $V12Fixture -Parent) -Leaf) -notmatch '^preview5-survival-guard-input-[0-9a-f]{32}$' -or
        (Split-Path (Split-Path $V12Fixture -Parent) -Parent) -ne $runner.TrimEnd('\') -or
        (Split-Path $V12Fixture -Leaf) -ne 'survival.json' -or
        (Split-Path $PreV12Fixture -Leaf) -ne 'survival.pre-v12.json' -or
        !$Log.StartsWith($Root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Expected separately exported actual native Survival v12 and rollback copies'}
    function V12Guard-NoReparse([string]$p) {
        $i=Get-Item -LiteralPath $p -Force
        while ($i -and $i.FullName.StartsWith($runner,[StringComparison]::OrdinalIgnoreCase)) {
            if ($i.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Reparse point not permitted: $($i.FullName)"}
            $i=if ($i.PSIsContainer) {$i.Parent} else {$i.Directory}
        }
    }
    foreach($p in @($World,$HistoricalPath,$Log,$V12Fixture,$PreV12Fixture)) {V12Guard-NoReparse $p}
    $hash5='e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef'
    $Launcher.Refresh()
    if ($Launcher.HasExited -or !$Launcher.MainWindowHandle -or $HistoricalPath -ne (Join-Path $Root 'Atomic-26.4-Preview.exe') -or
        $Launcher.Path -ne $HistoricalPath -or $Launcher.MainWindowTitle -ne 'Atomic Preview 26.4 #5' -or
        (Get-Item -LiteralPath $HistoricalPath).Length -ne 6068224 -or (Digest $HistoricalPath) -ne $hash5) {throw 'Not exact distributed Preview #5 executable'}
    $v12=Get-Content -LiteralPath $V12Fixture -Raw | ConvertFrom-Json
    $pre=Get-Content -LiteralPath $PreV12Fixture -Raw | ConvertFrom-Json
    $newRows=@($v12.world.shared_cubes | Where-Object {$_ -is [array]})
    $beforeBricks=@($pre.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:stone_bricks'})
    $afterBricks=@($v12.slots | Where-Object {$_ -and $_.item -ceq 'minecraft:stone_bricks'})
    $pick=@($pre.slots | Where-Object {$_ -and $_.item -ceq 'atomic:wooden_pickaxe'})
    if ($v12.version -ne 12 -or $v12.world.version -ne 9 -or $v12.world.survival_format -cne 'atomic-survival-shared-v12' -or
        $newRows.Count -ne 1 -or $newRows[0][1] -cne 'atomic:stone_bricks' -or ($newRows[0][0] -join ',') -ne '0,1,2' -or
        $pre.version -ne 10 -or $pre.world.version -ne 1 -or $pre.world.PSObject.Properties.Name -contains 'survival_format' -or $pre.world.shared_cubes.Count -or
        $beforeBricks.Count -ne 1 -or $beforeBricks[0].count -ne 4 -or $afterBricks.Count -ne 1 -or $afterBricks[0].count -ne 3 -or
        $pick.Count -ne 1 -or $pick[0].wear -ne 5) {throw 'Files do not represent exact GUI-produced v12 and pre-v12 writer migration'}
    $oldCells=@($pre.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
    $newCells=@($v12.world.blocks | ForEach-Object {$_ -join ','} | Sort-Object)
    if ('0,1,2' -in $oldCells -or ($newCells -join ';') -cne ((@($oldCells)+@('0,1,2') | Sort-Object) -join ';')) {throw 'Expected exactly the one real placed stone brick compared to pre-v12'}
    $dir=Split-Path $World -Parent
    $save=Join-Path $dir 'survival.json'
    $backup=Join-Path $dir 'survival.pre-shared-v12.json'
    $lock=[IO.Path]::ChangeExtension($save,'.lock')
    # This updater has never opened Survival. Refuse rather than overwrite any existing save.
    foreach($p in @($save,$backup,$lock)) {if (Test-Path -LiteralPath $p) {throw "Unexpected pre-existing synthetic Survival path: $p"}}
    $profilePath=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
    V12Guard-NoReparse $profilePath
    function V12Guard-Snapshot {
        # Protect all relevant JSON files recursively in the redirected profile, not only the pair.
        $lines=foreach($base in @((Join-Path $Root 'local'),(Join-Path $Root 'roaming'))) {
            foreach($f in @(Get-ChildItem -LiteralPath $base -Recurse -Force -File -Filter '*.json')) {
                V12Guard-NoReparse $f.FullName
                "$($f.FullName)|$($f.Length)|$($f.LastWriteTimeUtc.Ticks)|$(Digest $f.FullName)"
            }
        }
        return (($lines | Sort-Object) -join "`n")
    }
    function V12Guard-FileWitness([string]$p) {
        V12Guard-NoReparse $p
        $f=Get-Item -LiteralPath $p -Force
        return "$($f.Length)|$($f.LastWriteTimeUtc.Ticks)|$(Digest $p)"
    }
    $sourceA=V12Guard-FileWitness $V12Fixture
    $sourceB=V12Guard-FileWitness $PreV12Fixture
    $before=V12Guard-Snapshot
    $client=$null
    $ownSave=$false; $ownBackup=$false
    function V12Guard-Count([string]$m) {return [regex]::Matches([string](Get-Content -LiteralPath $Log -Raw),[regex]::Escape($m)).Count}
    function V12Guard-MenuClick([IntPtr]$w,[double]$X,[double]$Y) {
        $cr=[AtomicPreviewInput+Rect]::new()
        if (!$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$cr)) {throw 'Missing native client rectangle'}
        $fit=[Math]::Max(.01,[Math]::Min(($cr.Right-12)/480,($cr.Bottom-12)/340));$k=[Math]::Min(1.95,$fit*.865)
        Click-Native $w ([int][Math]::Round(($cr.Right-480*$k)/2+$k*$X)) ([int][Math]::Round(($cr.Bottom-340*$k)/2+$k*$Y))
    }
    function V12Guard-Key([IntPtr]$w,[int]$VK,[int]$Scan) {
        $down=($Scan -shl 16) -bor 1; Post-Native $w 0x100 $VK $down; Start-Sleep -Milliseconds 250
        Post-Native $w 0x101 $VK ($down -bor 0xc0000000L); Start-Sleep -Milliseconds 250
    }
    function V12Guard-Open {
        $entry='Atomic client entry: --atomic-menu';$a=V12Guard-Count $entry
        $title='Atomic client menu screen: Title';$b=V12Guard-Count $title
        $solo='Atomic client menu screen: Solo';$c=V12Guard-Count $solo
        $mode='Atomic client world: Survival';$d=V12Guard-Count $mode
        Click-Native $Launcher.MainWindowHandle 314 337
        $p=Wait-Window $HistoricalPath 'Atomic Client · Main menu'
        if ($p.Id -eq $Launcher.Id -or $p.Path -ne $HistoricalPath) {throw 'Play did not launch independent historical client'}
        # Assign in caller scope so a failure during menu navigation still closes this exact process.
        Set-Variable -Name client -Value $p -Scope 1
        Wait-Log $Log $entry ($a+1); Wait-Log $Log $title ($b+1); Start-Sleep -Milliseconds 500
        V12Guard-MenuClick $p.MainWindowHandle 240 163; Wait-Log $Log $solo ($c+1)
        V12Guard-MenuClick $p.MainWindowHandle 344 92; Wait-Log $Log $mode ($d+1)
    }
    # PrintWindow client-only first; if GL does not paint it, capture only verified
    # foreground client bounds. Never capture the desktop or any other HWND.
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AtomicV12GuardCapture {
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
$file=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:ATOMIC_GUARD5_OCR_FILE)) ([Windows.Storage.StorageFile])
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
    function V12Guard-ReadScreen([IntPtr]$w,[string]$label,[switch]$Healthy) {
        $cr=[AtomicPreviewInput+Rect]::new()
        if (!$w -or ![AtomicPreviewInput]::GetClientRect($w,[ref]$cr) -or $cr.Right -lt 420 -or $cr.Bottom -lt 160) {throw 'No adequate native client rectangle for refusal'}
        $bitmap=[Drawing.Bitmap]::new($cr.Right,$cr.Bottom)
        $gfx=[Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc=$gfx.GetHdc();try {$painted=[AtomicV12GuardCapture]::PrintWindow($w,$dc,3)} finally {$gfx.ReleaseHdc($dc)}
            $bg=$bitmap.GetPixel(5,5)
            $diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bitmap.GetPixel([int]($cr.Right*$i/5),[int]($cr.Bottom*$j/5)).ToArgb()}}) | Sort-Object -Unique).Count
            if (!$painted -or ($Healthy -and $diversity -lt 2) -or (!$Healthy -and ([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3))) {
                if ([AtomicV12GuardCapture]::GetForegroundWindow() -ne $w) {throw 'Client PrintWindow did not paint; cannot safely capture nonforeground client'}
                $pos=[AtomicV12GuardCapture+Point]::new()
                if (![AtomicV12GuardCapture]::ClientToScreen($w,[ref]$pos)) {throw 'Unable to obtain actual client bounds'}
                $gfx.CopyFromScreen($pos.X,$pos.Y,0,0,$bitmap.Size)
                if ([AtomicV12GuardCapture]::GetForegroundWindow() -ne $w) {throw 'Foreground changed during capture'}
            }
            if ($Healthy) {
                $diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bitmap.GetPixel([int]($cr.Right*$i/5),[int]($cr.Bottom*$j/5)).ToArgb()}}) | Sort-Object -Unique).Count
                if ($diversity -lt 2) {throw 'Healthy control capture is uniformly blank'}
            }
            if (!$Healthy) { foreach ($point in @(@(5,5),@(($cr.Right-5),($cr.Bottom-5)))) {
                $bg=$bitmap.GetPixel($point[0],$point[1])
                if ([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3) {throw 'Historical rendered refusal background is absent'}
            }}
            $full=Join-Path $Root ("historical-survival-v12-$label.png")
            $bitmap.Save($full,[Drawing.Imaging.ImageFormat]::Png)
            # Fingerprint source-authored rendered text bands, not an arbitrary
            # dark screen. Error-prefix crop deliberately excludes serde's suffix.
            $regions=@(@(18,13,([Math]::Min(780,$cr.Right-20)),41),@(18,62,282,29),@(18,98,125,32))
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
                $file=Join-Path $Root ("historical-survival-v12-$label-ocr.png");$crop.Save($file,[Drawing.Imaging.ImageFormat]::Png)
            } finally {$cg.Dispose();$crop.Dispose()}
            $old=$env:ATOMIC_GUARD5_OCR_FILE;$env:ATOMIC_GUARD5_OCR_FILE=$file
            $readable=$false
            try {
                $stdout=Join-Path $Root ("historical-survival-v12-$label-ocr.out")
                $stderr=Join-Path $Root ("historical-survival-v12-$label-ocr.err")
                $ocr=Start-Process -FilePath "$env:WINDIR/System32/WindowsPowerShell/v1.0/powershell.exe" -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$ocrEncoded) -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
                if (!$ocr.WaitForExit(12000)) {Stop-Process -Id $ocr.Id -Force;$null=$ocr.WaitForExit(3000);throw 'Local OCR timed out'}
                $text=Get-Content -LiteralPath $stdout -Raw
                $compact=([string]$text).ToLowerInvariant() -replace '[^a-z0-9]',''
                $readable=$ocr.ExitCode -eq 0 -and $compact.Contains('atomicclientcouldnotopentheworld') -and $compact.Contains('unknownfieldsurvivalformat') -and $compact.Contains('escexit')
                if ($readable) {Write-Host "Actual #5 refusal OCR ($label): $text; screenshot SHA $(Digest $full)"}
                else {Write-Host "OCR unavailable/unreadable in $label; strict negative-control pixel signature required."}
            } catch {Write-Host "Local OCR unavailable in ${label}: $($_.Exception.Message); strict control signature required."} finally {$env:ATOMIC_GUARD5_OCR_FILE=$old}
            Write-Host "Actual #5 text-band signature ($label): $fingerprint; ink $($ink -join ','); screenshot SHA $(Digest $full)"
            return @{Signature=$fingerprint;Ink=$ink;Ocr=$readable}

        } finally {$gfx.Dispose();$bitmap.Dispose()}
    }
    function V12Guard-Verify {
        if ((V12Guard-Snapshot) -cne $installed -or (V12Guard-FileWitness $V12Fixture) -cne $sourceA -or (V12Guard-FileWitness $PreV12Fixture) -cne $sourceB -or
            (Digest $HistoricalPath) -ne $hash5) {throw 'Historical #5 changed Survival/rollback/neighbor JSON bytes or timestamps'}
    }
    try {
        # Healthy contrast: exact historical release creates its own ordinary save.
        # No prior file here. If no actual save appears, the native test must fail.
        $ownSave=$true; V12Guard-Open
        $ready='Atomic launcher: game process ended; Play ready';$readyBefore=V12Guard-Count $ready
        V12Guard-Key $client.MainWindowHandle 116 0x3f
        for($i=0;$i -lt 20 -and !(Test-Path -LiteralPath $save);$i++){Start-Sleep -Milliseconds 250}
        if (!(Test-Path -LiteralPath $save)) {throw 'Historical healthy Survival F5 did not save'}
        V12Guard-NoReparse $save
        $healthy=Get-Content -LiteralPath $save -Raw | ConvertFrom-Json
        if ($healthy.version -notin @(1,7,8) -or !$healthy.world.blocks.Count -or $healthy.slots.Count -ne 9) {throw 'Historical healthy control did not author an ordinary save'}
        $healthyScreen=V12Guard-ReadScreen $client.MainWindowHandle 'healthy-control' -Healthy
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        Remove-Item -LiteralPath $save
        if ((V12Guard-Snapshot) -cne $before) {throw 'Historical healthy control changed neighboring JSON'}
        # Independently known invalid old-format synthetic negative control:
        # historical WorldDoc deny_unknown_fields rejects survival_format before
        # decoding. Captured title/error-prefix/Esc text bands must exactly
        # match the real v12 refusal if local English OCR is absent or unreadable.
        $negative='{"version":8,"world":{"version":1,"survival_format":"negative-control","blocks":[[0,0,5]]},"slots":[null,null,null,null,null,null,null,null,null],"drops":[]}'
        [IO.File]::WriteAllText($save,$negative)
        $negativeBefore=V12Guard-Snapshot
        $returned='Atomic client menu: returned';$ret=V12Guard-Count $returned
        $title='Atomic client menu screen: Title';$tit=V12Guard-Count $title
        $readyBefore=V12Guard-Count $ready
        V12Guard-Open;Start-Sleep -Milliseconds 500
        $controlScreen=V12Guard-ReadScreen $client.MainWindowHandle 'known-negative-control'
        if ($controlScreen.Signature -ceq $healthyScreen.Signature) {throw 'Healthy and known refusal frames are indistinguishable'}
        V12Guard-Key $client.MainWindowHandle 116 0x3f
        $controlAfter=V12Guard-ReadScreen $client.MainWindowHandle 'known-negative-after-f5'
        if ($controlAfter.Signature -cne $controlScreen.Signature -or (V12Guard-Snapshot) -cne $negativeBefore) {throw 'Known refusal changed after F5'}
        V12Guard-Key $client.MainWindowHandle 27 0x01
        Wait-Log $Log $returned ($ret+1);Wait-Log $Log $title ($tit+2)
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        if ((V12Guard-Snapshot) -cne $negativeBefore) {throw 'Known invalid control changed on historical exit'}
        Remove-Item -LiteralPath $save
        if ((V12Guard-Snapshot) -cne $before) {throw 'Known invalid control changed neighboring JSON'}
        # Write disposable copies ONLY; source exports are never opened for writing.
        Copy-Item -LiteralPath $V12Fixture -Destination $save;$ownSave=$true
         $ownBackup=$true;Copy-Item -LiteralPath $PreV12Fixture -Destination $backup
        if ((Digest $save) -ne (Digest $V12Fixture) -or (Digest $backup) -ne (Digest $PreV12Fixture)) {throw 'Fixture copy failed'}
        $installed=V12Guard-Snapshot;V12Guard-Verify
        $returned='Atomic client menu: returned';$returnedBefore=V12Guard-Count $returned
        $title='Atomic client menu screen: Title';$titleBefore=V12Guard-Count $title
        $readyBefore=V12Guard-Count $ready
        V12Guard-Open
        Start-Sleep -Milliseconds 500
        $actual=V12Guard-ReadScreen $client.MainWindowHandle 'opened';V12Guard-Verify
        if (!$actual.Ocr -and $actual.Signature -cne $controlScreen.Signature) {throw 'Actual v12 refusal is neither OCR-proven nor identical to source-defined negative control'}
        if ($actual.Signature -ceq $healthyScreen.Signature) {throw 'Actual refusal indistinguishable from healthy control'}
        V12Guard-Key $client.MainWindowHandle 116 0x3f # F5 while rejected
        $after=V12Guard-ReadScreen $client.MainWindowHandle 'after-f5';V12Guard-Verify
        if ($after.Signature -cne $actual.Signature -or (!$after.Ocr -and $after.Signature -cne $controlScreen.Signature)) {throw 'F5 did not preserve the independently witnessed refusal screen'}
        if ((V12Guard-Count $returned) -ne $returnedBefore) {throw 'F5 unexpectedly dismissed refusal'}
        V12Guard-Key $client.MainWindowHandle 27 0x01
        Wait-Log $Log $returned ($returnedBefore+1);Wait-Log $Log $title ($titleBefore+2)
        V12Guard-Verify
        Close-Native $client;$client=$null;Wait-Log $Log $ready ($readyBefore+1)
        V12Guard-Verify
        Write-Host 'Historical Preview #5 authored healthy Survival, then visibly refused actual v12 writer output; F5, Esc and normal close preserved v12/pre-v12 copies and all neighboring JSON bytes and timestamps.'
    } finally {
        if ($client -and !$client.HasExited) {Stop-Process -Id $client.Id -Force -ErrorAction SilentlyContinue;$null=$client.WaitForExit(10000)}
        foreach($p in @($(if($ownSave){$save}),$(if($ownBackup){$backup}),$lock)) {
            if ($p -and (Test-Path -LiteralPath $p)) {V12Guard-NoReparse $p;Remove-Item -LiteralPath $p}
        }
        if ((V12Guard-Snapshot) -cne $before) {throw 'Synthetic profile did not return to exact pre-guard JSON hashes/timestamps'}
    }
}
