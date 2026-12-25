# Pure contract tests. Optional local headless writer files are synthetic
# evidence only, never native Windows exports or a publication attestation.
param([string]$V15HeadlessFixture,[string]$V16HeadlessFixture)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/preview17-survival-v16-guard.ps1"
function Reject17([scriptblock]$script){$failed=$false;try{&$script}catch{$failed=$true};if(!$failed){throw 'Expected strict rejection'}}
$h=@{Prefix='healthy';Full='healthy-full'};$n=@{Prefix='known-unknown-rng';Full='control-full'};$a=@{Prefix='known-unknown-rng';Full='actual-full'}
Test-Preview17RenderedRefusal $h $n $a $a
Reject17 {Test-Preview17RenderedRefusal $h $n $h $h}
Reject17 {Test-Preview17RenderedRefusal $h $n @{Prefix='wrong';Full='actual-full'} $a}
Reject17 {Test-Preview17RenderedRefusal $h $n $a @{Prefix=$a.Prefix;Full='changed-after-F5'}}
Reject17 {Test-Preview17RenderedRefusal $h $n $a @{Prefix='wrong';Full=$a.Full}}
Reject17 {Test-Preview17RenderedRefusal @{Prefix='';Full=''} $n $a $a}
Reject17 {Assert-Preview17V15Fresh @{version=16}}
Reject17 {Assert-Preview17V16Export @{version=15}}
if($V15HeadlessFixture){
    $hash=(Get-FileHash -LiteralPath $V15HeadlessFixture).Hash
    $raw=Get-Content -LiteralPath $V15HeadlessFixture -Raw;$d=$raw|ConvertFrom-Json
    Assert-Preview17V15Fresh $d
    $rng=@{lo='5d9fa095462ac77a';hi='23bd3d16f45d2f73'}
    $negative=New-Preview17UnknownRngControl $raw $rng
    if(!$negative.StartsWith($raw.Substring(0,$raw.Length-1),[StringComparison]::Ordinal)){throw 'Control modified prior writer bytes'}
    $parsed=$negative|ConvertFrom-Json
    if($parsed.version -ne 15 -or $parsed.stochastic_ore_rng.lo -cne $rng.lo -or $parsed.stochastic_ore_rng.hi -cne $rng.hi){throw 'Unknown-field control mutation differs'}
    Reject17 {Assert-Preview17V15Fresh $parsed}
    Reject17 {New-Preview17UnknownRngControl $raw @{lo='wrong';hi=$rng.hi}}
    $d.version=14;Reject17 {Assert-Preview17V15Fresh $d};$d.version=15
    $d.slots[0]=@{item='minecraft:dirt';count=1;wear=0};Reject17 {Assert-Preview17V15Fresh $d};$d.slots[0]=$null
    $d.world.blocks[1]=$d.world.blocks[0];Reject17 {Assert-Preview17V15Fresh $d}
    if((Get-FileHash -LiteralPath $V15HeadlessFixture).Hash -cne $hash){throw 'Prior source changed'}
}
if($V16HeadlessFixture){
    $hash=(Get-FileHash -LiteralPath $V16HeadlessFixture).Hash
    $d=Get-Content -LiteralPath $V16HeadlessFixture -Raw|ConvertFrom-Json
    Assert-Preview17V16Export $d
    $d.stochastic_ore_rng.lo='0000000000000000';Reject17 {Assert-Preview17V16Export $d};$d.stochastic_ore_rng.lo='5d9fa095462ac77a'
    $d.slots[0].count=2;Reject17 {Assert-Preview17V16Export $d};$d.slots[0].count=1
    $d.world.blocks[1]=$d.world.blocks[0];Reject17 {Assert-Preview17V16Export $d}
    if((Get-FileHash -LiteralPath $V16HeadlessFixture).Hash -cne $hash){throw 'Current source changed'}
}
Write-Host 'Historical #17 pure refusal/fixture contracts passed (not native evidence).'
