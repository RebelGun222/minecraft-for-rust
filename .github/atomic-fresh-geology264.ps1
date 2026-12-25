# Real brand-new ordinary Survival. No injected world, items or player state.
# Only called from live.ps1's disposable Windows preview profile.
function Assert-FreshGeologyIdentity264($d,[switch]$Excavated) {
    if ($d.version -ne 16 -or $d.world.version -ne 13 -or
        $d.world.survival_format -cne 'atomic-survival-geology-v16-u5-u6-copper-lapis-seed42-ore-rng-v1' -or
        !$d.stochastic_ore_rng -or @($d.stochastic_ore_rng.PSObject.Properties).Count -ne 2 -or
        $d.stochastic_ore_rng.lo -cne '5d9fa095462ac77a' -or $d.stochastic_ore_rng.hi -cne '23bd3d16f45d2f73' -or
        $d.world.creative_format -or $d.slots.Count -ne 9 -or
        @($d.storage | Where-Object {$_}).Count -or $d.drops.Count -or $d.furnaces.Count -or $d.thermal.Count -or $d.experience_total -or $d.world.gates.Count -or $d.world.wood_axes.Count -or $d.slabs.Count) {
        throw 'Fresh geology v16 identity, unchanged seed/RNG, companion or drops differ'
    }
    $used=@($d.slots | Where-Object {$_})
    if ($Excavated) {
        if ($used.Count -ne 1 -or $d.slots[0].item -cne 'minecraft:dirt' -or $d.slots[0].count -ne 1 -or $d.slots[0].wear -ne 0) {throw 'Expected exactly one earned dirt in first hotbar slot, no other items'}
    } elseif ($used.Count) {throw 'Fresh geology must begin with completely empty inventory'}
}
function Get-FreshGeologyRoster264($d,[switch]$Excavated) {
    Assert-FreshGeologyIdentity264 $d -Excavated:$Excavated
    $map=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    foreach($c in $d.world.blocks) {
        if ($c.Count -ne 3) {throw 'Bad fresh geology cell'}
        # The checked v16 format owns implicit subsurface stone (as v15 did). No default
        # outside this checked format and no unknown-ID fallback.
        $implicit=if ($c[1] -lt 0) {'atomic:stone'} else {'atomic:grass'}
        if (!$map.TryAdd(($c -join ','),$implicit)) {throw 'Duplicate fresh geology cell'}
    }
    $used=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach($entry in $d.world.materials) {
        $k=$entry[0] -join ','
        if (!$map.ContainsKey($k) -or !$used.Add($k) -or $entry[1] -cnotin @('stone','wood','iron_ore','coal_ore')) {throw 'Unexpected legacy geology companion'}
        if ($entry[0][1] -lt 0 -and $entry[1] -ceq 'stone') {throw 'v16 writer retained an explicit underground stone companion'}
        $map[$k]='atomic:'+$entry[1]
    }
    foreach($entry in $d.world.shared_cubes) {
        $k=$entry[0] -join ','
        if (!$map.ContainsKey($k) -or !$used.Add($k) -or $entry[1] -cnotin @('atomic:granite','atomic:diorite','atomic:andesite','atomic:tuff','atomic:gold_ore','atomic:diamond_ore','atomic:emerald_ore','atomic:deepslate_coal_ore','atomic:deepslate_iron_ore','atomic:deepslate_gold_ore','atomic:deepslate_diamond_ore','atomic:deepslate_emerald_ore','atomic:copper_ore','atomic:deepslate_copper_ore','atomic:lapis_ore','atomic:deepslate_lapis_ore')) {throw 'Unexpected shared geology companion'}
        $map[$k]=[string]$entry[1]
    }
    return ,$map
}
function Assert-GeologyRosterEqual264($Expected,$Actual) {
    if ($Actual.Count -ne $Expected.Count) {throw 'Fresh geology occupancy changed unexpectedly'}
    foreach($k in $Expected.Keys) {
        if (!$Actual.ContainsKey($k) -or $Actual[$k] -cne $Expected[$k]) {throw "Fresh geology changed unrelated cell [$k]"}
    }
}
function Get-FreshGeologyRay264([IntPtr]$Window,[string]$Save) {
    $prefix='Atomic GUI ordinary ray:';$n=Get-MarkerCount $prefix
    $d=Save-And-Read $Window $Save
    Wait-UpdateLog "$root/start.log" $prefix ($n+1)
    if ((Get-MarkerCount $prefix) -ne ($n+1)) {throw 'F5 emitted ambiguous fresh geology ray'}
    $line=@(Get-Content -LiteralPath "$root/start.log" | Where-Object { $_.StartsWith($prefix,[StringComparison]::Ordinal) })[-1]
    return @{Doc=$d;Ray=$line}
}
function Assert-FreshGeologyRay264($Witness,[string]$Key,[string]$Cell) {
    $expected='Atomic GUI ordinary ray: '+$Key+' target Some(('+ $Cell+','
    if (!$Witness.Ray.StartsWith($expected,[StringComparison]::Ordinal)) {throw "Actual fresh geology ray differed: expected $expected, saw $($Witness.Ray)"}
}
function Break-FreshGeology264([IntPtr]$Window,[string]$Key,[string]$Cell,[ValidateSet(0,1)][int]$ExpectedPickup) {
    $all='Atomic GUI ordinary broken:';$event="$all $Key at $Cell";$pickup='Atomic GUI ordinary pickup:'
    $n=Get-MarkerCount $all;$m=Get-MarkerCount $event;$p=Get-MarkerCount $pickup
    $one=@(Get-Content -LiteralPath "$root/start.log" | Where-Object {$_ -ceq "$pickup 1"}).Count
    $clock=[Diagnostics.Stopwatch]::StartNew();$seen=$false
    Post-Input $Window 0x201 1 0
    try {
        while ($clock.ElapsedMilliseconds -lt 30000) {
            if ((Get-MarkerCount $all) -gt $n) {$seen=(Get-MarkerCount $event) -eq ($m+1);break}
            Start-Sleep -Milliseconds 10
        }
    } finally {Post-Input $Window 0x202 0 0}
    if (!$seen -or (Get-MarkerCount $all) -ne ($n+1)) {throw "Actual break not observed once: $event"}
    # Wait for the real age-gated pickup event only when ground grass drops
    # one dirt. Never sleep to fabricate an inventory receipt, never retry LMB.
    if ($ExpectedPickup -eq 1) {Wait-UpdateLog "$root/start.log" "$pickup 1" ($one+1)}
    if ((Get-MarkerCount $all) -ne ($n+1) -or (Get-MarkerCount $pickup) -ne ($p+$ExpectedPickup) -or (@(Get-Content -LiteralPath "$root/start.log" | Where-Object {$_ -ceq "$pickup 1"}).Count) -ne ($one+$ExpectedPickup)) {throw "Unexpected collateral break/pickup: $event"}
    return @{Milliseconds=$clock.ElapsedMilliseconds;Breaks=$n+1;Pickups=$p+$ExpectedPickup}
}
# Captured macroquad mouse uses WM_INPUT, NOT WM_MOUSEMOVE. Use real relative
# Windows mouse input after proving the intended disposable client has focus.
# F5 below proves the actual resulting ray; this is never a simulated camera.
function Set-FreshGeologyDown264([IntPtr]$Window) {
    if ([AtomicInput]::GetForegroundWindow() -ne $Window) {throw 'Fresh geology client is not foreground; refusing native mouse movement'}
    if (!('AtomicFreshMouse264' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AtomicFreshMouse264 {
    [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, flags, time; public UIntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public MOUSEINPUT mouse; }
    [DllImport("user32.dll", SetLastError=true)] static extern uint SendInput(uint count, INPUT[] input, int size);
    public static bool Down() { var e = new INPUT { type=0, mouse=new MOUSEINPUT { dy=640, flags=0x2001 } }; return SendInput(1,new[]{e},Marshal.SizeOf(typeof(INPUT)))==1; }
}
'@
    }
    if (![AtomicFreshMouse264]::Down()) {throw 'Native relative mouse motion was not sent'}
}
function Get-GeologyMask264($map,[int]$MinX,[int]$MinY,[int]$MinZ,[int]$Width,[int]$Depth,[string]$Name,[string]$ExpectedSHA,[string]$ExpectedCounts,[switch]$NormalizeUpperOre) {
    # Independent upstream oracle ordinal, x+width*y+width*32*z.
    $classes=@{'atomic:stone'=0;'atomic:granite'=1;'atomic:diorite'=2;'atomic:andesite'=3;'atomic:tuff'=4;'atomic:coal_ore'=5;'atomic:iron_ore'=6;'atomic:gold_ore'=7;'atomic:diamond_ore'=8;'atomic:emerald_ore'=9;'atomic:deepslate_coal_ore'=10;'atomic:deepslate_iron_ore'=11;'atomic:deepslate_gold_ore'=12;'atomic:deepslate_diamond_ore'=13;'atomic:deepslate_emerald_ore'=14;'atomic:copper_ore'=15;'atomic:deepslate_copper_ore'=16;'atomic:lapis_ore'=17;'atomic:deepslate_lapis_ore'=18}
    $mask=[byte[]]::new($Width*32*$Depth);$counts=[int[]]::new(19)
    $baseMask=$null
    if ($NormalizeUpperOre) {$baseMask=[byte[]]::new($mask.Length)}
    for ($z=0;$z -lt $Depth;$z++) {for($y=0;$y -lt 32;$y++){for($x=0;$x -lt $Width;$x++){
        $k=($x+$MinX).ToString()+','+($y+$MinY).ToString()+','+($z+$MinZ).ToString()
        if (!$map.ContainsKey($k) -or !$classes.ContainsKey($map[$k])) {throw "Missing/unknown generated rock [$k] in $Name"}
        $c=$classes[$map[$k]];$index=$x+$Width*$y+$Width*32*$z;$mask[$index]=$c;$counts[$c]++
        if ($NormalizeUpperOre) {$baseMask[$index]=if ($c -ge 5 -and $c -le 18) {0} else {$c}}
    }}}
    $sha=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($mask)).ToLowerInvariant()
    if ($sha -cne $ExpectedSHA -or ($counts -join ',') -cne $ExpectedCounts) {throw "Fresh generated $Name mask differs: $sha ($($counts -join ','))"}
    if ($NormalizeUpperOre) {
        # The old upstream U5-only mask is also preserved at every non-ore
        # cell. Only explicitly whitelisted ore classes may normalize to STONE.
        $baseSHA=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($baseMask)).ToLowerInvariant()
        if ($baseSHA -cne 'db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13') {throw "Original upper U5 geology changed: $baseSHA"}
    }
}
function Assert-InitialGeologyRoster264($map) {
    Get-GeologyMask264 $map -16 -32 -16 32 32 'upper U5+U6' '944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983' '30889,828,667,380,0,4,0,0,0,0,0,0,0,0,0,0,0,0,0' -NormalizeUpperOre
    foreach($k in @('-5,-2,11','-4,-3,11','-5,-3,11','-5,-4,11')) {if(!$map.ContainsKey($k) -or $map[$k] -cne 'atomic:coal_ore'){throw "Original upper U6 coal vein differs at [$k]"}}
    Get-GeologyMask264 $map -16 -64 -16 32 32 'middle U5+U6' '9f4d311d2ab52f02106c36513a927a25720f6c1d469e696c13d6690cb4bbf4c9' '31179,137,516,831,0,0,30,4,0,0,0,0,0,0,0,71,0,0,0'
    Get-GeologyMask264 $map -16 -96 -16 16 16 'deep quarter U5+U6' '5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f' '7547,0,0,417,197,0,31,0,0,0,0,0,0,0,0,0,0,0,0'
    $stones=@('0,0,2','-1,0,2','1,0,2','3,0,2','3,0,3','3,0,4','4,0,2','4,0,3','5,0,2','5,0,3','5,0,4')
    for($z=-16;$z -lt 16;$z++){for($x=-16;$x -lt 16;$x++){
        $k="$x,0,$z";$v=if($k -cin $stones){'atomic:stone'}else{'atomic:grass'}
        if(!$map.ContainsKey($k) -or $map[$k] -cne $v){throw "Original surface control differs at [$k]"}
    }}
    foreach($k in @('0,2,4','0,1,3','0,1,2','4,1,1','5,1,1')){if(!$map.ContainsKey($k) -or $map[$k] -cne 'atomic:wood'){throw "Original log control differs at [$k]"}}
    foreach($z in 1..5){$k="6,1,$z";if(!$map.ContainsKey($k) -or $map[$k] -cne 'atomic:iron_ore'){throw "Original ore control differs at [$k]"}}
    if($map.Count -ne 74762){throw "Unexpected fresh world cell count $($map.Count)"}
}
# Construct two independently invalid copies of genuine writer bytes. The
# RNG negative is all-zero, not merely a different valid consumed stream.
# Neither mutator opens a file or writes/replaces the genuine export.
function New-FreshGeologyNegative264([string]$Raw,[ValidateSet('zero-rng','unknown-copper')][string]$Kind) {
    $doc=$Raw | ConvertFrom-Json
    $restored=Get-FreshGeologyRoster264 $doc -Excavated
    if ($restored.ContainsKey('0,0,5') -or $restored.ContainsKey('0,-1,5') -or
        !$restored.TryAdd('0,0,5','atomic:grass') -or !$restored.TryAdd('0,-1,5','atomic:stone')) {throw 'Expected actual post-excavation source for negative controls'}
    Assert-InitialGeologyRoster264 $restored
    if ($Kind -ceq 'zero-rng') {
        $lo=[regex]::new('("lo"\s*:\s*")5d9fa095462ac77a(")')
        $hi=[regex]::new('("hi"\s*:\s*")23bd3d16f45d2f73(")')
        if($lo.Matches($Raw).Count -ne 1 -or $hi.Matches($Raw).Count -ne 1){throw 'Ambiguous genuine RNG fields'}
        $bad=$lo.Replace($Raw,'${1}0000000000000000${2}',1)
        $bad=$hi.Replace($bad,'${1}0000000000000000${2}',1)
        $check=$bad|ConvertFrom-Json
        if($check.stochastic_ore_rng.lo -cne '0000000000000000' -or $check.stochastic_ore_rng.hi -cne '0000000000000000'){throw 'Invalid RNG mutation failed'}
    } else {
        $r=[regex]::new('"atomic:copper_ore"')
        if($r.Matches($Raw).Count -ne 71){throw 'Expected 71 genuine copper block IDs before mutation'}
        $bad=$r.Replace($Raw,'"atomic:unknown_smoke_ore"',1)
        if($r.Matches($bad).Count -ne 70 -or ([regex]::Matches($bad,'"atomic:unknown_smoke_ore"')).Count -ne 1){throw 'Unknown ore mutation failed'}
    }
    if($bad -ceq $Raw){throw 'Negative control left original bytes unchanged'}
    $denied=$false
    try {$null=Get-FreshGeologyRoster264 ($bad | ConvertFrom-Json) -Excavated} catch {$denied=$true}
    if(!$denied){throw "Independent fresh roster failed to reject $Kind"}
    return $bad
}
function Get-FreshGeologyFileWitness264([string]$Path) {
    $f=Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Expected an ordinary regular witness file'}
    $length=$f.Length;$stamp=$f.LastWriteTimeUtc.Ticks;$attrs=[int]$f.Attributes
    $hash=(Get-FileHash -LiteralPath $Path -Algorithm SHA256 -ErrorAction Stop).Hash
    $f.Refresh()
    if(!$f.Exists -or $f.Length -ne $length -or $f.LastWriteTimeUtc.Ticks -ne $stamp -or [int]$f.Attributes -ne $attrs){throw 'Witness changed during hash'}
    return "$length|$stamp|$attrs|$hash"
}
function Test-FreshGeologyNegativeCopies264($Launcher,[string]$Save,[string]$Lock,[string]$Witness,[string]$Ready,[string]$Baseline) {
    Assert-LootProgramFixtureProfile264
    if(!$IsWindows -or !$env:RUNNER_TEMP -or $env:GITHUB_ACTIONS -ne 'true'){throw 'Negative native probe is scoped to disposable Windows CI'}
    $source=Get-FreshGeologyFileWitness264 $Witness
    if((Get-FileHash -LiteralPath $Save).Hash -cne (Get-FileHash -LiteralPath $Witness).Hash){throw 'Healthy save and exported source differ before negative copies'}
    # The source export is read-only. The ordinary path is owned by this test,
    # no game running after the positive sequence, and had no file initially.
    Remove-Item -LiteralPath $Save
    if(Test-Path -LiteralPath $Lock){Remove-Item -LiteralPath $Lock}
    if((Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)) -cne $Baseline){throw 'Positive profile was not restored before negative copies'}
    $raw=[IO.File]::ReadAllText($Witness)
    foreach($kind in @('zero-rng','unknown-copper')) {
        $bad=New-FreshGeologyNegative264 $raw $kind
        $game=$null
        try {
            if((Test-Path -LiteralPath $Save) -or (Test-Path -LiteralPath $Lock)){throw 'Unexpected file before negative fixture'}
            [IO.File]::WriteAllText($Save,$bad,[Text.UTF8Encoding]::new($false))
            $snapshot=Get-FreshGeologyFileWitness264 $Save
            $reject='Atomic GUI ordinary open rejected:'
            $expected='validation failed' # opt-in sanitized actual reader rejection, no private paths
            $n=Get-MarkerCount $reject;$r=Get-MarkerCount $Ready
            $anyReady='Atomic GUI ordinary frame ready:';$ra=Get-MarkerCount $anyReady
            $ray='Atomic GUI ordinary ray:';$rayBefore=Get-MarkerCount $ray
            $b=Get-MarkerCount 'Atomic GUI ordinary broken:';$p=Get-MarkerCount 'Atomic GUI ordinary pickup:'
            $returned=Get-MarkerCount 'Atomic client menu: returned'
            $game=Start-Client $Launcher;$w=$game.MainWindowHandle
            Select-World $w 2
            Wait-UpdateLog "$root/start.log" $reject ($n+1)
            $line=@(Get-Content -LiteralPath "$root/start.log" | Where-Object {$_.StartsWith($reject,[StringComparison]::Ordinal)})[-1]
            if((Get-MarkerCount $reject) -ne ($n+1) -or $line -cne "$reject $expected" -or (Get-MarkerCount $Ready) -ne $r -or (Get-MarkerCount $anyReady) -ne $ra){throw "Current native reader did not reject exactly ${kind}: $line"}
            Send-Key $w 116 0x3f
            if((Get-FreshGeologyFileWitness264 $Save) -cne $snapshot -or (Get-FreshGeologyFileWitness264 $Witness) -cne $source -or
                (Get-MarkerCount $Ready) -ne $r -or (Get-MarkerCount $anyReady) -ne $ra -or (Get-MarkerCount $ray) -ne $rayBefore -or (Get-MarkerCount 'Atomic GUI ordinary broken:') -ne $b -or (Get-MarkerCount 'Atomic GUI ordinary pickup:') -ne $p -or
                (Get-MarkerCount 'Atomic client menu: returned') -ne $returned){throw 'F5 changed a refused copy/source or opened a playable world'}
            Send-Key $w 27 0x01
            Wait-UpdateLog "$root/start.log" 'Atomic client menu: returned' ($returned+1)
            Close-Game $w $game;$game=$null
            if((Get-FreshGeologyFileWitness264 $Save) -cne $snapshot -or (Get-FreshGeologyFileWitness264 $Witness) -cne $source -or
                (Get-MarkerCount $reject) -ne ($n+1) -or (Get-MarkerCount $anyReady) -ne $ra -or (Get-MarkerCount $ray) -ne $rayBefore){throw 'Esc/normal exit changed a refused copy/source or opened a playable world'}
            Write-Host "Current native v16 client rejected isolated $kind input exactly once; real F5, Esc and exit preserved its bytes, mtime, attributes and the original healthy v16 export."
        } finally {
            if($game -and !$game.HasExited){Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue;if(!$game.WaitForExit(8000)){throw 'Refusing fixture cleanup while owned client still alive'}}
            foreach($file in @($Save,$Lock)){if(Test-Path -LiteralPath $file){Remove-Item -LiteralPath $file}}
            if((Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)) -cne $Baseline -or (Get-FreshGeologyFileWitness264 $Witness) -cne $source){throw 'Negative fixture changed genuine export or unrelated profile data'}
        }
    }
}
function Test-NormalFreshGeology264($Launcher) {
    Assert-LootProgramFixtureProfile264
    if (!$IsWindows -or !$env:RUNNER_TEMP) {throw 'Expected isolated native Windows runner'}
    $dir=Split-Path $world -Parent;$save=Join-Path $dir 'survival.json';$lock=[IO.Path]::ChangeExtension($save,'.lock')
    $null=Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)
    if (Test-Path -LiteralPath $save) {throw 'Fresh GUI test must begin with NO survival save; no substitution allowed'}
    if (Test-Path -LiteralPath $lock) {throw 'Fresh GUI test must begin with NO survival lock'}
    if ($env:ATOMIC_V16_GUARD_DIR) {throw 'Expected no prior synthetic v16 export pointer'}
    $before=Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)
    $game=$null;$ids=[Collections.Generic.HashSet[int]]::new()
    try {
        $openClock=[Diagnostics.Stopwatch]::StartNew()
        $game=Start-Client $Launcher;$w=$game.MainWindowHandle;$null=$ids.Add($game.Id)
        $ready='Atomic GUI ordinary frame ready: geology v16';$n=Get-MarkerCount $ready
        Select-World $w 2
        Wait-UpdateLog "$root/start.log" $ready ($n+1)
        $openMs=$openClock.ElapsedMilliseconds
        if (Test-Path -LiteralPath $save) {throw 'New ordinary default world wrote before the first F5'}
        $clock=[Diagnostics.Stopwatch]::StartNew();$first=Get-FreshGeologyRay264 $w $save;$saveMs=$clock.ElapsedMilliseconds
        $firstBytes=(Get-Item -LiteralPath $save).Length
        if ($firstBytes -gt 2MB) {throw 'Fresh v16 native save exceeds the bounded 2 MiB acceptance target'}
        $oracleClock=[Diagnostics.Stopwatch]::StartNew()
        $initial=Get-FreshGeologyRoster264 $first.Doc;Assert-InitialGeologyRoster264 $initial
        $oracleMs=$oracleClock.ElapsedMilliseconds
        # Same actual 800ms short-press regression as the legacy starter,
        # but now the entire generated v16 roster/bytes must be unchanged.
        Assert-FreshGeologyRay264 $first 'atomic:wood' '[0, 2, 4]'
        $baselineHash=(Get-FileHash -LiteralPath $save).Hash
        $shortBreakCount=Get-MarkerCount 'Atomic GUI ordinary broken:'
        $shortPickupCount=Get-MarkerCount 'Atomic GUI ordinary pickup:'
        Hold-Mine $w 800
        $short=Get-FreshGeologyRay264 $w $save
        Assert-FreshGeologyRay264 $short 'atomic:wood' '[0, 2, 4]'
        Assert-GeologyRosterEqual264 $initial (Get-FreshGeologyRoster264 $short.Doc)
        if ((Get-FileHash -LiteralPath $save).Hash -cne $baselineHash -or
            (Get-MarkerCount 'Atomic GUI ordinary broken:') -ne $shortBreakCount -or
            (Get-MarkerCount 'Atomic GUI ordinary pickup:') -ne $shortPickupCount) {throw '800ms short press changed fresh v16 save or actual break/pickup events'}
        Write-Host 'Native 800ms short press: exact v16 hash, all 74762 cells including five original logs, no inventory items or drops.'
        Save-ClientScreenshot $w 'Atomic-264-fresh-geology-surface'
        Set-FreshGeologyDown264 $w
        # First save verifies actual fresh format. Subsequent F5 observes actual
        # mouse-controlled ray; no direct player position or inventory mutation.
        $aim=Get-FreshGeologyRay264 $w $save
        Assert-GeologyRosterEqual264 $initial (Get-FreshGeologyRoster264 $aim.Doc)
        Assert-FreshGeologyRay264 $aim 'atomic:grass' '[0, 0, 5]'
        $receipt='Atomic loot264 program: minecraft:grass_block state=9 sha256=7d490f8a2f9699fd0c33b2e8e28bc697d82dc5999ad6c321cc8da74e3fea463a drop=minecraft:dirt count=1'
        $nr=Get-MarkerCount $receipt
        $cover=Break-FreshGeology264 $w 'atomic:grass' '[0, 0, 5]' 1
        if ((Get-MarkerCount $receipt) -ne ($nr+1)) {throw 'Expected one exact 26.4 grass→dirt receipt'}
        $initial.Remove('0,0,5') | Out-Null
        $aim=Get-FreshGeologyRay264 $w $save
        Assert-FreshGeologyRay264 $aim 'atomic:stone' '[0, -1, 5]'
        Assert-GeologyRosterEqual264 $initial (Get-FreshGeologyRoster264 $aim.Doc -Excavated)
        $rock=Break-FreshGeology264 $w 'atomic:stone' '[0, -1, 5]' 0
        $initial.Remove('0,-1,5') | Out-Null
        $done=Get-FreshGeologyRay264 $w $save
        Assert-GeologyRosterEqual264 $initial (Get-FreshGeologyRoster264 $done.Doc -Excavated)
        if ((Get-MarkerCount 'Atomic GUI ordinary broken:') -ne $rock.Breaks -or (Get-MarkerCount 'Atomic GUI ordinary pickup:') -ne $cover.Pickups) {throw 'Unexpected collateral break or pickup after release'}
        Save-ClientScreenshot $w 'Atomic-264-fresh-geology-excavation'
        $hash=(Get-FileHash -LiteralPath $save).Hash
        $reopenMs=@()
        for($i=0;$i -lt 2;$i++){
            Close-Game $w $game;$game=$null
            $mtime=[IO.File]::GetLastWriteTimeUtc($save)
            $clock=[Diagnostics.Stopwatch]::StartNew();$game=Start-Client $Launcher;$w=$game.MainWindowHandle
            if(!$ids.Add($game.Id)){throw 'Fresh geology did not launch a distinct client PID'}
            $n=Get-MarkerCount $ready;Select-World $w 2
            Wait-UpdateLog "$root/start.log" $ready ($n+1);$reopenMs+=$clock.ElapsedMilliseconds
            if ((Get-FileHash -LiteralPath $save).Hash -cne $hash -or [IO.File]::GetLastWriteTimeUtc($save) -ne $mtime){throw 'Fresh geology changed on reopen before input'}
            Assert-GeologyRosterEqual264 $initial (Get-FreshGeologyRoster264 (Save-And-Read $w $save) -Excavated)
            if ((Get-FileHash -LiteralPath $save).Hash -cne $hash){throw 'Fresh geology save was not byte-stable after reopen F5'}
        }
        Close-Game $w $game;$game=$null
        if (@(Get-ChildItem -LiteralPath $dir -File -Filter 'survival.pre-*').Count) {throw 'Fresh v16 world incorrectly generated a migration backup'}
        # Exact candidate-written post-excavation file, independently reopened
        # twice above. Export bytes (not a reserialized document) for #12.
        $runner=[IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\')
        $export=Join-Path $runner ('preview12-geology-v16-guard-input-'+[guid]::NewGuid().ToString('N'))
        [IO.Directory]::CreateDirectory($export) | Out-Null
        $e=Get-Item -LiteralPath $export -Force
        if (!$e.PSIsContainer -or ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $e.Parent.FullName -ne $runner -or @(Get-ChildItem -LiteralPath $export -Force).Count) {throw 'Expected new isolated v16 export directory'}
        $witness=Join-Path $export 'survival.json'
        [IO.File]::Copy($save,$witness,$false)
        if ((Get-FileHash -LiteralPath $witness).Hash -cne $hash -or @(Get-ChildItem -LiteralPath $export -Force).Count -ne 1) {throw 'Actual v16 writer export bytes differ'}
        $env:ATOMIC_V16_GUARD_DIR=$export
        Test-FreshGeologyNegativeCopies264 $Launcher $save $lock $witness $ready $before
        Write-Host "Native fresh ordinary v16/world13: exact independent upper U5+U6, middle (71 natural copper) and deep-quarter seed42 masks, unchanged initial persisted RNG and all 74762 initial cells, real hand excavation removed 2 exact cells, one earned dirt and bare stone zero drop, two new Play reopens + real F5, exact file bytes retained. Elapsed Windows runner UI ms (includes fixed helper waits, not frame rate): Play/selection=$openMs; first F5=$saveMs, bytes=$firstBytes, oracle=$oracleMs; cover+pickup=$($cover.Milliseconds); rock=$($rock.Milliseconds); reopens=$($reopenMs -join ',')."
    } finally {
        if ($game -and !$game.HasExited) {Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue;$null=$game.WaitForExit(8000)}
        foreach ($p in @($save,$lock)){if (Test-Path -LiteralPath $p){Remove-Item -LiteralPath $p}}
        if ((Get-NativeFixtureSnapshot264 $root @($guardFiles.Keys)) -cne $before) {throw 'Fresh geology test changed unrelated synthetic profile data'}
    }
}
