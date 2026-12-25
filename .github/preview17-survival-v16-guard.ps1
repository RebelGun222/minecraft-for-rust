# Standalone historical #17 -> fresh v16 refusal, not an updater operation.
# Dot-source for pure contract tests; run in a fresh Windows CI PowerShell.
param([string]$HistoricalExe,[string]$Candidate=$env:ATOMIC_TEST_EXE,[string]$ExpectedHash=$env:EXPECTED_HASH,[string]$ExportDir=$env:ATOMIC_V16_GUARD_DIR)

function Assert-Preview17V15Fresh($d) {
    if ($d.version -ne 15 -or $d.world.version -ne 12 -or $d.world.survival_format -cne 'atomic-survival-geology-v15-u5-u6-seed42' -or
        $d.PSObject.Properties.Name -contains 'stochastic_ore_rng' -or $d.world.blocks.Count -ne 74762 -or
        $d.slots.Count -ne 9 -or @($d.slots|Where-Object {$_}).Count -or @($d.storage|Where-Object {$_}).Count -or
        $d.drops.Count -or $d.furnaces.Count -or $d.thermal.Count -or $d.experience_total -or $d.slabs.Count -or $d.world.gates.Count -or $d.world.wood_axes.Count) {throw 'Expected actual old fresh v15/world12 with empty inventory and exact geometry count'}
    $cells=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach($c in $d.world.blocks){if($c.Count -ne 3 -or !$cells.Add(($c -join ','))){throw 'Duplicate/invalid old v15 occupancy'}}
    $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $counts=@{}
    foreach($r in @($d.world.materials)+@($d.world.shared_cubes)) {
        $k=$r[0] -join ',';$v=[string]$r[1]
        if (!$cells.Contains($k) -or !$seen.Add($k) -or $v -cnotin @('wood','stone','iron_ore','coal_ore','atomic:granite','atomic:diorite','atomic:andesite','atomic:tuff','atomic:gold_ore') -or ($r[0][1] -lt 0 -and $v -ceq 'stone')){throw 'Invalid/noncompact old v15 companion'}
        $counts[$v]=1+[int]$counts[$v]
    }
    $expected=@{'wood'=5;'stone'=11;'iron_ore'=66;'coal_ore'=4;'atomic:granite'=965;'atomic:diorite'=1183;'atomic:andesite'=1628;'atomic:tuff'=197;'atomic:gold_ore'=4}
    if($counts.Count -ne $expected.Count){throw 'Unexpected old v15 companion identities'}
    foreach($k in $expected.Keys){if($counts[$k] -ne $expected[$k]){throw "Old v15 companion count mismatch $k"}}
    foreach($k in @('0,0,5','0,-1,5','-16,-96,-16','15,-64,15','15,-32,15')){if(!$cells.Contains($k)){throw "Old v15 missing known source cell $k"}}
}
function Assert-Preview17V16Export($d) {
    if ($d.version -ne 16 -or $d.world.version -ne 13 -or $d.world.survival_format -cne 'atomic-survival-geology-v16-u5-u6-copper-lapis-seed42-ore-rng-v1' -or
        $d.stochastic_ore_rng.lo -cne '5d9fa095462ac77a' -or $d.stochastic_ore_rng.hi -cne '23bd3d16f45d2f73' -or
        $d.world.blocks.Count -ne 74760 -or $d.slots.Count -ne 9 -or @($d.slots|Where-Object {$_}).Count -ne 1 -or
        $d.slots[0].item -cne 'minecraft:dirt' -or $d.slots[0].count -ne 1 -or $d.slots[0].wear -ne 0 -or
        @($d.storage|Where-Object {$_}).Count -or $d.drops.Count -or $d.thermal.Count -or $d.furnaces.Count -or $d.experience_total -or $d.slabs.Count -or $d.world.gates.Count -or $d.world.wood_axes.Count) {throw 'Expected native post-excavation v16 export, one earned dirt, untouched RNG'}
    $cells=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach($c in $d.world.blocks){if($c.Count -ne 3 -or !$cells.Add(($c -join ','))){throw 'Duplicate/invalid v16 occupancy'}}
    if($cells.Contains('0,0,5') -or $cells.Contains('0,-1,5')){throw 'Expected actual excavated cells absent from export'}
    $copper=@($d.world.shared_cubes|Where-Object {$_[1] -ceq 'atomic:copper_ore'})
    if($copper.Count -ne 71 -or @($d.world.shared_cubes|Where-Object {$_[1] -in @('atomic:lapis_ore','atomic:deepslate_lapis_ore')}).Count){throw 'Expected actual 71 copper source cells, no natural lapis in this seed'}
}
function New-Preview17UnknownRngControl([string]$HealthyRaw,$Rng) {
    # Exact old source denies unknown fields before outer version decoding.
    # Keep every v15 byte except inserting only the new v16 root field.
    $d=$HealthyRaw|ConvertFrom-Json;Assert-Preview17V15Fresh $d
    if ($Rng.lo -cne '5d9fa095462ac77a' -or $Rng.hi -cne '23bd3d16f45d2f73') {throw 'Expected actual native v16 initial RNG'}
    if (!$HealthyRaw.EndsWith('}',[StringComparison]::Ordinal)) {throw 'Expected canonical old writer JSON'}
    return ($HealthyRaw.Substring(0,$HealthyRaw.Length-1)+',"stochastic_ore_rng":{"lo":"'+$Rng.lo+'","hi":"'+$Rng.hi+'"}}')
}
function Test-Preview17RenderedRefusal($Healthy,$Control,$Actual,$After) {
    if (!$Healthy -or !$Control -or !$Actual -or !$After -or !$Healthy.Prefix -or !$Control.Prefix -or !$Actual.Prefix -or !$Actual.Full -or !$After.Prefix -or !$After.Full -or
        $Healthy.Prefix -ceq $Control.Prefix -or $Actual.Prefix -ceq $Healthy.Prefix -or
        $Actual.Prefix -cne $Control.Prefix -or $After.Prefix -cne $Actual.Prefix -or $After.Full -cne $Actual.Full) {throw 'Historical #17 refusal not witnessed against exact known-negative prefix or stable after F5'}
}
function Invoke-Preview17SurvivalV16Guard($HistoricalExe,$Candidate,$ExpectedHash,$ExportDir) {
    $ErrorActionPreference='Stop'
    if (!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -cne 'true') {throw 'Windows GitHub CI only'}
    $pin=Get-Content -LiteralPath (Join-Path (Split-Path $PSScriptRoot -Parent) 'tools/preview17-baseline-pin.json') -Raw|ConvertFrom-Json
    if ($pin.status -cne 'green' -or $pin.build -ne 17 -or $pin.repository -cne 'RebelGun222/minecraft-for-rust' -or $pin.repository_id -ne 1502503760 -or $pin.commit -cne '84632924c6750d13157ffa6acd511766f436a7da' -or $pin.tree -cne '6b83f946430953084831edbbf932ec6fc471d255' -or $pin.run -ne 51832202104 -or $pin.workflow -cne '.github/workflows/atomic-integration.yml' -or $pin.artifact -ne 17868325825 -or $pin.pe_size -ne 7995904 -or $pin.pe_sha256 -cne '1e210c686f0dc6563afddcccf49ef2f17a8c328b061c37c577be3d2a69c5a8cf' -or $pin.zip_size -ne 2502235 -or $pin.zip_sha256 -cne '2bb4fb727f2b44cde45d48168ec88919dfdf8ef09b62160da8d725f71d4b653a'){throw 'Exact successful #17 CI artifact not pinned; no execution'}
    $runner=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')
    function H17-Digest($p){(Get-FileHash -LiteralPath $p -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()}
    function H17-NoReparse([string]$p){
        $e=Get-Item -LiteralPath $p -Force -ErrorAction Stop
        while($e -and ($e.FullName -eq $runner -or $e.FullName.StartsWith($runner+'\',[StringComparison]::OrdinalIgnoreCase))){
            if($e.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Reparse point denied: $($e.FullName)"}
            $e=if($e.PSIsContainer){$e.Parent}else{$e.Directory}
        }
    }
    $HistoricalExe=[IO.Path]::GetFullPath($HistoricalExe)
    if($HistoricalExe -ne (Join-Path $runner 'history-17/Atomic-26.4-Preview.exe')){throw 'Only dedicated history-17 artifact path admitted'}
    H17-NoReparse $HistoricalExe
    if((Get-Item -LiteralPath $HistoricalExe).Length -ne $pin.pe_size -or (H17-Digest $HistoricalExe) -cne $pin.pe_sha256){throw 'Historic #17 PE digest/size differs'}
    $Candidate=[IO.Path]::GetFullPath($Candidate)
    $expectedCandidate=[IO.Path]::GetFullPath((Join-Path (Split-Path $PSScriptRoot -Parent) 'rebel-launcher/target/release/Atomic-26.4-Preview.exe'))
    if($Candidate -ne $expectedCandidate -or $ExpectedHash -cnotmatch '^[0-9a-f]{64}$' -or $ExpectedHash -ceq $pin.pe_sha256 -or (H17-Digest $Candidate) -cne $ExpectedHash){throw 'Expected separate actual current tested candidate'}
    $ExportDir=[IO.Path]::GetFullPath($ExportDir)
    if((Split-Path $ExportDir -Parent) -ne $runner -or (Split-Path $ExportDir -Leaf) -notmatch '^preview12-geology-v16-guard-input-[0-9a-f]{32}$'){throw 'Expected actual native current writer export directory'}
    H17-NoReparse $ExportDir
    $source=Join-Path $ExportDir 'survival.json'
    . "$PSScriptRoot/preview12-survival-v13-guard.ps1" # reuse proven exclusive-lock witness only
    function H17-ExportWitness {
        $members=@(Get-ChildItem -LiteralPath $ExportDir -Force)
        if($members.Count -ne 1 -or $members[0].PSIsContainer -or $members[0].FullName -ne $source -or $members[0].Length -gt 2MB){throw 'Unexpected actual v16 export members or size'}
        H17-NoReparse $ExportDir;H17-NoReparse $source
        return "$([int](Get-Item -LiteralPath $ExportDir -Force).Attributes)|$(Get-Preview12GuardFileWitness $source (Join-Path $ExportDir 'survival.lock') $false)"
    }
    $sourceWitness=H17-ExportWitness
    $v16=Get-Content -LiteralPath $source -Raw|ConvertFrom-Json;Assert-Preview17V16Export $v16
    # The current native suite already proved the full v16 oracle; reuse its
    # checked pure roster and hashes, not a second hand-authored terrain map.
    . "$PSScriptRoot/atomic-fresh-geology264.ps1"
    $map=Get-FreshGeologyRoster264 $v16 -Excavated
    if(!$map.TryAdd('0,0,5','atomic:grass') -or !$map.TryAdd('0,-1,5','atomic:stone')){throw 'Current writer missing excavation proof'}
    Assert-InitialGeologyRoster264 $map
    $Root=Join-Path $runner ('atomic-preview17-v16-guard-'+[guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($Root)|Out-Null;H17-NoReparse $Root
    $starter=Join-Path $Root 'Atomic-26.4-Preview.exe';[IO.File]::Copy($HistoricalExe,$starter,$false)
    if((H17-Digest $starter) -cne $pin.pe_sha256){throw 'Historical starter copy differs'}
    $saved=@{};foreach($k in @('APPDATA','LOCALAPPDATA','ATOMIC_GUI_PROBE','ATOMIC_READY_TOKEN','ATOMIC_CI_READ_TOKEN','GALLIUM_DRIVER','LIBGL_ALWAYS_SOFTWARE','HTTPS_PROXY','HTTP_PROXY','ALL_PROXY','NO_PROXY')){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
    $launcher=$null;$client=$null
    try {
        $mesa=Join-Path $runner 'mesa.7z';H17-NoReparse $mesa
        if((H17-Digest $mesa) -cne 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08'){throw 'Already verified CI Mesa archive required'}
        7z e $mesa "-o$Root" 'x64/opengl32.dll' 'x64/libgallium_wgl.dll' 'x64/libglapi.dll' -y|Out-Host
        if($LASTEXITCODE -or !(Test-Path -LiteralPath (Join-Path $Root 'opengl32.dll') -PathType Leaf)){throw 'CI Mesa extraction failed'}
        $env:LOCALAPPDATA=Join-Path $Root 'local';$env:APPDATA=Join-Path $Root 'roaming'
        $env:ATOMIC_GUI_PROBE='1';$env:ATOMIC_READY_TOKEN=$null;$env:ATOMIC_CI_READ_TOKEN=$null
        $env:GALLIUM_DRIVER='llvmpipe';$env:LIBGL_ALWAYS_SOFTWARE='true'
        $env:HTTPS_PROXY='http://127.0.0.1:1';$env:HTTP_PROXY=$env:HTTPS_PROXY;$env:ALL_PROXY=$env:HTTPS_PROXY;$env:NO_PROXY=''
        function H17-Canary($p,$content){[IO.Directory]::CreateDirectory((Split-Path $p -Parent))|Out-Null;[IO.File]::WriteAllText($p,$content)}
        $stableRoots=@((Join-Path $env:APPDATA 'Atomic'),(Join-Path $env:LOCALAPPDATA 'Atomic'),(Join-Path $env:APPDATA '.minecraft'),(Join-Path $env:LOCALAPPDATA '.minecraft'),(Join-Path $Root '.atomic-standalone-updates'))
        H17-Canary (Join-Path $stableRoots[0] 'settings.json') '{"Nickname":"KeepStable"}'
        foreach($leaf in @('standalone/worlds/default.json','standalone/worlds/survival.json','standalone/client-options.json')){H17-Canary (Join-Path $stableRoots[1] $leaf) "stable:$leaf"}
        H17-Canary (Join-Path $stableRoots[2] 'saves/test/level.dat') 'vanilla roaming sentinel'
        H17-Canary (Join-Path $stableRoots[3] 'saves/test/level.dat') 'vanilla local sentinel'
        H17-Canary (Join-Path $stableRoots[4] 'selection.json') 'stable updater sentinel'
        $dir=Join-Path $env:LOCALAPPDATA 'AtomicIntegration26.4/standalone/worlds';$save=Join-Path $dir 'survival.json';$lock=[IO.Path]::ChangeExtension($save,'.lock')
        $profile=Join-Path $env:APPDATA 'AtomicIntegration26.4/settings.json'
        H17-Canary $profile '{"Nickname":"Preview17Control","RAM":4096}'
        $default=Join-Path $dir 'default.json'
        H17-Canary $default '{"version":1,"blocks":[[0,0,2],[0,0,5]]}'
        $previewStore=Join-Path $Root '.atomic-integration-26.4-updates';[IO.Directory]::CreateDirectory($previewStore)|Out-Null
        $previewControls=@{}
        foreach($p in @($profile,$default)){$previewControls[$p]=Get-Preview12GuardFileWitness $p $lock $false}
        $oldSourceDir=Join-Path $Root 'actual-v15-writer';[IO.Directory]::CreateDirectory($oldSourceDir)|Out-Null
        $oldSource=Join-Path $oldSourceDir 'survival.json';$backup=Join-Path $dir 'survival.pre-v16.json'
        function H17-Snapshot($roots,[switch]$WithoutSave) {
            $lines=foreach($base in $roots){
                H17-NoReparse $base
                "$base|directory|$([int](Get-Item -LiteralPath $base -Force).Attributes)"
                foreach($e in @(Get-ChildItem -LiteralPath $base -Recurse -Force)){
                    H17-NoReparse $e.FullName
                    if($e.PSIsContainer){"$($e.FullName)|directory|$([int]$e.Attributes)";continue}
                    if($WithoutSave -and $e.FullName -eq $save){continue}
                    $alive=$null -ne $client -and !$client.HasExited -and $client.Path -eq $starter
                    "$($e.FullName)|$(Get-Preview12GuardFileWitness $e.FullName $lock $alive)"
                }
            };return (($lines|Sort-Object)-join "`n")
        }
        $stable=H17-Snapshot $stableRoots
        $previewStoreBefore=H17-Snapshot @($previewStore)
        function H17-InitialControls {
            if((H17-Snapshot $stableRoots) -cne $stable -or (H17-Snapshot @($previewStore)) -cne $previewStoreBefore){throw 'Historical #17 changed stable controls or preview update store'}
            foreach($p in $previewControls.Keys){if((Get-Preview12GuardFileWitness $p $lock $false) -cne $previewControls[$p]){throw 'Historical #17 changed existing preview profile or Creative world'}}
        }
        $protectedRoots=@($env:LOCALAPPDATA,$env:APPDATA,$stableRoots[4],$previewStore,$oldSourceDir)
        $log=Join-Path $Root 'prior17.log'
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AtomicGuard17Input {
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int Left,Top,Right,Bottom;}
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w,uint m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w,ref Rect r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w,IntPtr dc,uint flags);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w,ref Point p);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
'@
        function H17-Post([IntPtr]$w,[uint32]$m,[long]$a,[long]$b){if(![AtomicGuard17Input]::PostMessageW($w,$m,[IntPtr]::new($a),[IntPtr]::new($b))){throw 'Native input failed'}}
        function H17-Click([IntPtr]$w,[int]$x,[int]$y){$xy=($y -shl 16)-bor $x;H17-Post $w 0x200 0 $xy;H17-Post $w 0x201 1 $xy;Start-Sleep -Milliseconds 250;H17-Post $w 0x202 0 $xy;Start-Sleep -Milliseconds 250}
        function H17-Key([IntPtr]$w,[int]$vk,[int]$scan){$down=($scan -shl 16)-bor 1;H17-Post $w 0x100 $vk $down;Start-Sleep -Milliseconds 250;H17-Post $w 0x101 $vk ($down -bor 0xc0000000L);Start-Sleep -Milliseconds 250}
        function H17-Count($m){[regex]::Matches([string](Get-Content -LiteralPath $log -Raw),[regex]::Escape($m)).Count}
        function H17-Wait($m,[int]$n=1){for($i=0;$i -lt 45;$i++){if((Test-Path -LiteralPath $log) -and (H17-Count $m) -ge $n){return};Start-Sleep -Seconds 1};throw "Missing historical marker $m x$n"}
        function H17-Window($title){for($i=0;$i -lt 80;$i++){$p=@(Get-Process -Name 'Atomic-26.4-Preview' -ErrorAction SilentlyContinue|Where-Object {$_.Path -eq $starter -and $_.MainWindowTitle -ceq $title -and $_.MainWindowHandle});if($p.Count -gt 1){throw 'Ambiguous historical window'};if($p.Count -eq 1){return $p[0]};Start-Sleep -Seconds 1};throw "Missing historical window $title"}
        function H17-Menu([IntPtr]$w,[double]$x,[double]$y){$r=[AtomicGuard17Input+Rect]::new();if(![AtomicGuard17Input]::GetClientRect($w,[ref]$r)){throw 'Missing native client bounds'};$k=[Math]::Min(1.95,[Math]::Max(.01,[Math]::Min(($r.Right-12)/480,($r.Bottom-12)/340))*.865);H17-Click $w ([int][Math]::Round(($r.Right-480*$k)/2+$k*$x)) ([int][Math]::Round(($r.Bottom-340*$k)/2+$k*$y))}
        function H17-Open {
            $entry='Atomic client entry: --atomic-menu';$a=H17-Count $entry;$title='Atomic client menu screen: Title';$b=H17-Count $title;$solo='Atomic client menu screen: Solo';$c=H17-Count $solo;$mode='Atomic client world: Survival';$d=H17-Count $mode
            $launcher.Refresh();if($launcher.HasExited -or !$launcher.MainWindowHandle){throw 'Historical launcher unavailable'}
            Start-Sleep -Milliseconds 350;H17-Click $launcher.MainWindowHandle 314 337
            $p=H17-Window 'Atomic Client · Main menu';Set-Variable -Name client -Value $p -Scope 1
            $os=@(Get-CimInstance Win32_Process -Filter "ProcessId = $($p.Id)" -ErrorAction Stop)
            if($p.Id -eq $launcher.Id -or $p.Path -ne $starter -or $os.Count -ne 1 -or $os[0].ParentProcessId -ne $launcher.Id -or $os[0].ExecutablePath -ne $starter){throw 'Not exact child of historical launcher'}
            H17-Wait $entry ($a+1);H17-Wait $title ($b+1);Start-Sleep -Milliseconds 500
            H17-Menu $p.MainWindowHandle 240 163;H17-Wait $solo ($c+1);H17-Menu $p.MainWindowHandle 344 92;H17-Wait $mode ($d+1)
        }
        function H17-Close($p){$p.Refresh();if($p.HasExited -or !$p.MainWindowHandle){throw 'Historical window vanished'};H17-Post $p.MainWindowHandle 0x10 0 0;if(!$p.WaitForExit(10000)){throw 'Historical window did not close normally'}}
        function H17-CloseChild { $ready='Atomic launcher: game process ended; Play ready';$n=H17-Count $ready;H17-Close $client;Set-Variable -Name client -Value $null -Scope 1;H17-Wait $ready ($n+1) }
        Add-Type -AssemblyName System.Drawing
        function H17-Screen([IntPtr]$w,[string]$label,[switch]$Healthy){
            $r=[AtomicGuard17Input+Rect]::new();if(!$w -or ![AtomicGuard17Input]::GetClientRect($w,[ref]$r) -or $r.Right -lt 440 -or $r.Bottom -lt 160){throw 'Inadequate refusal screen bounds'}
            $bmp=[Drawing.Bitmap]::new($r.Right,$r.Bottom);$g=[Drawing.Graphics]::FromImage($bmp)
            try {
                $dc=$g.GetHdc();try{$painted=[AtomicGuard17Input]::PrintWindow($w,$dc,3)}finally{$g.ReleaseHdc($dc)}
                $bg=$bmp.GetPixel(5,5);$diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bmp.GetPixel([int]($r.Right*$i/5),[int]($r.Bottom*$j/5)).ToArgb()}})|Sort-Object -Unique).Count
                if(!$painted -or ($Healthy -and $diversity -lt 2) -or (!$Healthy -and ([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3))){
                    if([AtomicGuard17Input]::GetForegroundWindow() -ne $w){throw 'Cannot safely capture nonforeground historical client'}
                    $pt=[AtomicGuard17Input+Point]::new();if(![AtomicGuard17Input]::ClientToScreen($w,[ref]$pt)){throw 'Missing client bounds'};$g.CopyFromScreen($pt.X,$pt.Y,0,0,$bmp.Size)
                    if([AtomicGuard17Input]::GetForegroundWindow() -ne $w){throw 'Foreground changed during capture'}
                }
                if($Healthy){$diversity=@(@(foreach($i in 1..4){foreach($j in 1..4){$bmp.GetPixel([int]($r.Right*$i/5),[int]($r.Bottom*$j/5)).ToArgb()}})|Sort-Object -Unique).Count;if($diversity -lt 2){throw 'Healthy control screen blank'}}
                else{foreach($pt in @(@(5,5),@(($r.Right-5),($r.Bottom-5)))){$bg=$bmp.GetPixel($pt[0],$pt[1]);if([Math]::Abs($bg.R-24) -gt 3 -or [Math]::Abs($bg.G-27) -gt 3 -or [Math]::Abs($bg.B-38) -gt 3){throw 'Source-authored refusal background missing'}}}
                $fullWidth=[Math]::Min(780,$r.Right-20)
                # Prefix detail excludes the trailing serde byte/column number;
                # title and Esc are exact, and F5 on same file checks full band.
                $regions=@(@(18,13,$fullWidth,41),@(18,62,360,29),@(18,98,125,32),@(18,62,$fullWidth,29))
                $digests=@();$ink=@()
                foreach($q in $regions){$bytes=[Collections.Generic.List[byte]]::new();$n=0;for($y=$q[1];$y -lt ($q[1]+$q[3]);$y++){for($x=$q[0];$x -lt ($q[0]+$q[2]);$x++){$px=$bmp.GetPixel($x,$y);$bytes.Add($px.R);$bytes.Add($px.G);$bytes.Add($px.B);if([Math]::Abs($px.R-24) -gt 15 -or [Math]::Abs($px.G-27) -gt 15 -or [Math]::Abs($px.B-38) -gt 15){$n++}}};$digests+=([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes.ToArray())).ToLowerInvariant());$ink+=$n}
                if(!$Healthy -and ($ink[0] -lt 100 -or $ink[1] -lt 40 -or $ink[2] -lt 20)){throw 'Refusal heading/detail/Esc text band blank'}
                $path=Join-Path $Root "historical17-$label.png";$bmp.Save($path,[Drawing.Imaging.ImageFormat]::Png)
                Write-Host "Actual #17 client screenshot $label SHA $(H17-Digest $path); text ink $($ink -join ',')"
                return @{Prefix=($digests[0..2]-join ':');Full=($digests-join ':')}
            }finally{$g.Dispose();$bmp.Dispose()}
        }
        $launcher=Start-Process $starter -WorkingDirectory $Root -RedirectStandardError $log -PassThru
        $window=H17-Window 'Atomic Preview 26.4 #17';if($window.Id -ne $launcher.Id){throw 'Unexpected historical launcher'}
        H17-Wait 'Atomic update: unavailable'
        # Genuine positive fixture: the exact old executable creates a fresh
        # supported v15 via actual Play/Solo/Survival/F5, then opens it again.
        if(Test-Path -LiteralPath $save){throw 'Expected absent old synthetic world'}
        $ready='Atomic GUI ordinary frame ready: geology v15';$n=H17-Count $ready
        H17-Open;H17-Wait $ready ($n+1);H17-Key $client.MainWindowHandle 116 0x3f
        for($i=0;$i -lt 60 -and !(Test-Path -LiteralPath $save -PathType Leaf);$i++){Start-Sleep -Milliseconds 250}
        if(!(Test-Path -LiteralPath $save -PathType Leaf)){throw 'Old #17 first F5 did not create its v15'}
        Assert-Preview17V15Fresh (Get-Content -LiteralPath $save -Raw|ConvertFrom-Json)
        $healthyHash=H17-Digest $save;H17-CloseChild
        if(!(Test-Path -LiteralPath $lock -PathType Leaf) -or (Get-Item -LiteralPath $lock).Length -ne 0){throw 'Expected actual old empty engine lock after healthy close'}
        $null=Get-Preview12GuardFileWitness $lock $lock $false
        H17-InitialControls
        [IO.File]::Copy($save,$oldSource,$false);[IO.File]::Copy($save,$backup,$false)
        if((H17-Digest $oldSource) -cne $healthyHash -or (H17-Digest $backup) -cne $healthyHash){throw 'Old actual writer copies differ'}
        $neighbor=H17-Snapshot $protectedRoots -WithoutSave
        $oldSourceWitness=Get-Preview12GuardFileWitness $oldSource $lock $false
        $n=H17-Count $ready;H17-Open;H17-Wait $ready ($n+1)
        $past=[DateTime]::UtcNow.AddDays(-1);[IO.File]::SetLastWriteTimeUtc($save,$past);H17-Key $client.MainWindowHandle 116 0x3f
        for($i=0;$i -lt 60 -and [IO.File]::GetLastWriteTimeUtc($save) -le $past.AddSeconds(1);$i++){Start-Sleep -Milliseconds 250}
        if([IO.File]::GetLastWriteTimeUtc($save) -le $past.AddSeconds(1) -or (H17-Digest $save) -cne $healthyHash -or (H17-Snapshot $protectedRoots -WithoutSave) -cne $neighbor){throw 'Historical #17 did not actually F5 the genuine prior v15 byte-identically'}
        $healthy=H17-Screen $client.MainWindowHandle 'healthy-v15' -Healthy;H17-CloseChild
        if((H17-Snapshot $protectedRoots -WithoutSave) -cne $neighbor){throw 'Healthy old close changed neighbors'}
        $negative=New-Preview17UnknownRngControl ([IO.File]::ReadAllText($oldSource)) $v16.stochastic_ore_rng
        [IO.File]::WriteAllText($save,$negative)
        function H17-Verify($installed){if((H17-Snapshot $protectedRoots) -cne $installed -or (H17-ExportWitness) -cne $sourceWitness -or (Get-Preview12GuardFileWitness $oldSource $lock $false) -cne $oldSourceWitness -or (H17-Digest $starter) -cne $pin.pe_sha256 -or (H17-Digest $HistoricalExe) -cne $pin.pe_sha256 -or (H17-Digest $Candidate) -cne $ExpectedHash){throw 'Historical #17 modified source/copy/neighbor/PE bytes, roster, attrs or mtime'}}
        $returned='Atomic client menu: returned';$title='Atomic client menu screen: Title'
        $controlInstalled=H17-Snapshot $protectedRoots;$rt=H17-Count $returned;$tt=H17-Count $title;$n=H17-Count $ready
        H17-Open;Start-Sleep -Milliseconds 500;$control=H17-Screen $client.MainWindowHandle 'known-unknown-rng';H17-Verify $controlInstalled
        if($control.Prefix -ceq $healthy.Prefix -or (H17-Count $ready) -ne $n){throw 'Unknown-field control entered gameplay or lacks distinct refusal'}
        H17-Key $client.MainWindowHandle 116 0x3f;$controlAfter=H17-Screen $client.MainWindowHandle 'known-unknown-rng-after-f5';H17-Verify $controlInstalled
        Test-Preview17RenderedRefusal $healthy $control $control $controlAfter
        if((H17-Count $returned) -ne $rt){throw 'F5 unexpectedly dismissed known refusal'}
        H17-Key $client.MainWindowHandle 27 0x01;H17-Wait $returned ($rt+1);H17-Wait $title ($tt+2);H17-Verify $controlInstalled;H17-CloseChild;H17-Verify $controlInstalled
        Remove-Item -LiteralPath $save;[IO.File]::Copy($source,$save,$false)
        if((H17-Digest $save) -cne (H17-Digest $source) -or (H17-Snapshot $protectedRoots -WithoutSave) -cne $neighbor){throw 'Actual v16 copy differs or neighbors changed'}
        $installed=H17-Snapshot $protectedRoots;$rt=H17-Count $returned;$tt=H17-Count $title;$n=H17-Count $ready
        H17-Open;Start-Sleep -Milliseconds 500;$actual=H17-Screen $client.MainWindowHandle 'actual-v16';H17-Verify $installed
        if((H17-Count $ready) -ne $n){throw 'Old #17 unexpectedly entered actual v16 gameplay'}
        H17-Key $client.MainWindowHandle 116 0x3f;$after=H17-Screen $client.MainWindowHandle 'actual-v16-after-f5';H17-Verify $installed
        Test-Preview17RenderedRefusal $healthy $control $actual $after
        if((H17-Count $returned) -ne $rt){throw 'F5 unexpectedly dismissed refusal'}
        H17-Key $client.MainWindowHandle 27 0x01;H17-Wait $returned ($rt+1);H17-Wait $title ($tt+2);H17-Verify $installed;H17-CloseChild;H17-Verify $installed
        H17-Close $launcher;$launcher=$null;H17-Verify $installed
        if(@(Get-Process -Name 'Atomic-26.4-Preview' -ErrorAction SilentlyContinue|Where-Object {$_.Path -eq $starter}).Count){throw 'Historical temporary executable still has a process after normal close'}
        H17-InitialControls
        Write-Host 'Actual archived #17 opens its genuine v15 and F5 round-trips it; visibly rejects actual fresh v16 against known unknown-RNG control. F5/Esc/exit retain all source/copy/neighbor bytes, mtime, attrs and directory roster.'
    } finally {
        foreach($p in @($client,$launcher)){if($p -and !$p.HasExited){Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue;$null=$p.WaitForExit(10000)}}
        foreach($k in $saved.Keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
    }
}
if($MyInvocation.InvocationName -ne '.'){Invoke-Preview17SurvivalV16Guard $HistoricalExe $Candidate $ExpectedHash $ExportDir}
