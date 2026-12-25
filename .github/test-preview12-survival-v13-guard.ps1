# Synthetic fixtures only, including an exclusive file in a new disposable directory; no game or user files.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/preview12-survival-v13-guard.ps1"
function Assert-True($ok,[string]$why) {if (!$ok){throw $why}}
function Assert-Fails([scriptblock]$f,[string]$why){$caught=$false;try {& $f} catch {$caught=$true};if (!$caught){throw $why}}
$preRaw='{"version":12,"world":{"version":9,"survival_format":"atomic-survival-shared-v12","blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[2,0,4],[2,1,4]],"shared_cubes":[[[2,1,4],"atomic:stone_bricks"]]},"slots":[{"item":"minecraft:birch_planks","count":2,"wear":0},{"item":"minecraft:wooden_axe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}'
$newRaw='{"version":13,"world":{"version":10,"survival_format":"atomic-survival-shared-v13","blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[2,0,4],[2,1,4],[0,1,2]],"shared_cubes":[[[2,1,4],"atomic:stone_bricks"],[[0,1,2],"atomic:birch_planks"]]},"slots":[{"item":"minecraft:birch_planks","count":1,"wear":0},{"item":"minecraft:wooden_axe","count":1,"wear":5},null,null,null,null,null,null,null],"drops":[]}'
$pre=$preRaw|ConvertFrom-Json;$new=$newRaw|ConvertFrom-Json
Assert-Preview12V13FixtureContract $new $pre
foreach($bad in @(
    $newRaw.Replace('"version":13','"version":12'),
    $newRaw.Replace('"version":10','"version":9'),
    $newRaw.Replace('atomic-survival-shared-v13','atomic-survival-shared-v12'),
    $newRaw.Replace('atomic:birch_planks','atomic:oak_planks'),
    $newRaw.Replace('[[0,1,2],"atomic:birch_planks"]','[[1,1,2],"atomic:birch_planks"]'),
    $newRaw.Replace('atomic:stone_bricks','atomic:chiseled_stone_bricks'),
    $newRaw.Replace('"wear":5','"wear":6'),
    $newRaw.Replace('"count":1,"wear":0','"count":2,"wear":0'),
    $newRaw.Replace('[0,0,5]','[1,0,5]')
)) {Assert-Fails {Assert-Preview12V13FixtureContract ($bad|ConvertFrom-Json) $pre} 'Wrong native v13 fixture accepted'}
foreach($bad in @($preRaw.Replace('"version":12','"version":13'),$preRaw.Replace('"version":9','"version":10'),$preRaw.Replace('atomic-survival-shared-v12','atomic-survival-shared-v13'),$preRaw.Replace('"count":2','"count":1'),$preRaw.Replace('"wear":5','"wear":4'),$preRaw.Replace('[2,1,4]','[2,1,3]'))) {
    Assert-Fails {Assert-Preview12V13FixtureContract $new ($bad|ConvertFrom-Json)} 'Wrong native v12 fixture accepted'
}
$neg=New-Preview12NegativeControl $preRaw
Assert-True ($neg -ceq $preRaw.Replace('"version":12','"version":13')) 'Negative control must change only outer version'
Assert-Fails {New-Preview12NegativeControl $newRaw} 'Existing v13 must not be used as healthy predecessor'
Assert-Fails {New-Preview12NegativeControl $preRaw.Replace('atomic-survival-shared-v12','atomic-survival-shared-v13')} 'Wrong healthy inner marker accepted'
Write-Host 'Historical #12 fixture contract: positive pair, 15 negative pair controls, exact negative version mutation and 2 invalid controls passed (synthetic only)'

# Exact failure seen in Windows #15: Get-FileHash cannot read a healthy
# engine's Win32-exclusive survival.lock. Positive/negative controls prove
# that all data, other lock names, metadata and post-close evidence stay guarded.
$root=[IO.Directory]::CreateTempSubdirectory("atomic-historical-guard-lock-").FullName
$held=$null;$otherHeld=$null
try {
    $lock=Join-Path $root 'survival.lock';$other=Join-Path $root 'neighbor.lock';$data=Join-Path $root 'survival.json'
    [IO.File]::WriteAllBytes($lock,[byte[]]@());[IO.File]::WriteAllBytes($other,[byte[]]@(1));[IO.File]::WriteAllText($data,'old save')
    $before=Get-Preview12GuardFileWitness $lock $lock $false
    $dataBefore=Get-Preview12GuardFileWitness $data $lock $false
    $held=[IO.File]::Open($lock,'Open','ReadWrite','None')
    Assert-True ((Get-Preview12GuardFileWitness $lock $lock $true) -ceq $before) 'Live empty lock metadata/digest changed'
    $otherHeld=[IO.File]::Open($other,'Open','ReadWrite','None')
    if ($IsWindows) {
        Assert-Fails {Get-Preview12GuardFileWitness $lock $lock $false} 'No live owner may suppress an exclusive file access failure'
        Assert-Fails {Get-Preview12GuardFileWitness $other $lock $true} 'An unrelated locked neighbour was not hashed'
    }
    $otherHeld.Dispose();$otherHeld=$null;$held.Dispose();$held=$null
    Assert-True ((Get-Preview12GuardFileWitness $lock $lock $false) -ceq $before) 'Post-close actual digest/mtime changed'
    [IO.File]::SetLastWriteTimeUtc($lock,[DateTime]::UtcNow.AddDays(-1))
    Assert-True ((Get-Preview12GuardFileWitness $lock $lock $true) -cne $before) 'Lock metadata changes concealed'
    [IO.File]::WriteAllBytes($lock,[byte[]]@(1))
    Assert-Fails {Get-Preview12GuardFileWitness $lock $lock $true} 'Non-empty engine lock accepted'
    Assert-Fails {Get-Preview12GuardFileWitness $other $other $true} 'Unexpected named lock exemption'
    [IO.File]::WriteAllText($data,'bad save')
    Assert-True ((Get-Preview12GuardFileWitness $data $lock $true) -cne $dataBefore) 'Modified save concealed'
    Write-Host "Historical #12 exact transient lock and full post-close file guard passed; Windows sharing controls: $IsWindows"
} finally {
    if($null -ne $otherHeld){$otherHeld.Dispose()};if($null -ne $held){$held.Dispose()}
    [IO.Directory]::Delete($root,$true)
}

# Genuine empty redirected stderr is a pending observation, never a success
# and never an exception. Exercise the exact counter used by native polling.
. "$PSScriptRoot/atomic-log-count.ps1"
$probe=[IO.Path]::GetTempFileName()
try {
    $marker='[Atomic] ready.'
    Assert-True ((Get-AtomicLogMarkerCount $probe $marker) -eq 0) 'Empty stderr is not a match'
    [IO.File]::AppendAllText($probe, '[Atomic] rea')
    Assert-True ((Get-AtomicLogMarkerCount $probe $marker) -eq 0) 'Incomplete marker counted'
    [IO.File]::AppendAllText($probe, "dy.`nA readyx`n[Atomic] ready.`n")
    Assert-True ((Get-AtomicLogMarkerCount $probe $marker) -eq 2) 'Count must match both literal occurrences only'
    Assert-Fails {Get-AtomicLogMarkerCount $probe ''} 'Empty expected marker accepted'
    Assert-Fails {Get-AtomicLogMarkerCount ($probe+'.missing') $marker} 'Invalid log file accepted'
    Write-Host 'Native polling: empty, incomplete, duplicate, metacharacter, empty marker and missing file controls passed.'
} finally { [IO.File]::Delete($probe) }
