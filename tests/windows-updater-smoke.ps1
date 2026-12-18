param([Parameter(Mandatory=$true)][string]$Launcher,[Parameter(Mandatory=$true)][long]$BundledBuild)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([System.IO.Path]::GetTempPath()) ("mc-rust-update-test-" + [Guid]::NewGuid().ToString("N"))
$store = Join-Path $root '.rust-updates'
New-Item $store -ItemType Directory -Force | Out-Null
try {
    Copy-Item $Launcher (Join-Path $root 'minecraft-rust.exe')
    $probe = Join-Path $root 'fixture.rs'
    @'
#![windows_subsystem = "windows"]
use std::{env,fs};
fn main() {
    let path=env::current_exe().unwrap();
    let folder=path.parent().unwrap();
    let build=folder.file_name().unwrap().to_str().unwrap().split('-').next().unwrap();
    let store=folder.parent().unwrap();
    fs::write(store.join(format!("booted-{build}")),b"1").unwrap();
    if env::var("MC_TEST_REJECT_BUILD").ok().as_deref()==Some(build) {return}
    let nonce=env::var("MC_RUST_READY_TOKEN").unwrap();
    fs::write(store.join(format!(".ready-{nonce}")),nonce.as_bytes()).unwrap();
}
'@ | Set-Content -Path $probe -Encoding utf8
    $binary = Join-Path $root 'fixture.exe'
    rustc --edition 2024 $probe -o $binary
    if ($LASTEXITCODE -ne 0) { throw 'Fixture compile failed' }
    $hash = (Get-FileHash $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = (Get-Item $binary).Length
    $older = $BundledBuild + 1
    $newer = $BundledBuild + 2
    foreach ($n in @($older,$newer)) {
        $folder = Join-Path $store "$n-$hash"
        New-Item $folder -ItemType Directory | Out-Null
        Copy-Item $binary (Join-Path $folder 'minecraft-rust.exe')
    }
    $selection = Join-Path $store 'selection.json'
    @{
        active = @{build=$newer;sha256=$hash;size=$size}
        previous = @{build=$older;sha256=$hash;size=$size}
    } | ConvertTo-Json -Compress | Set-Content -Path $selection -Encoding utf8NoBOM
    $env:MC_TEST_REJECT_BUILD = [string]$newer
    $child = Start-Process (Join-Path $root 'minecraft-rust.exe') -PassThru
    if (!$child.WaitForExit(20000)) { $child.Kill(); throw 'Update launcher did not recover' }
    if ($child.ExitCode -ne 0) { throw 'Update launcher failed' }
    $after = Get-Content -Raw $selection | ConvertFrom-Json
    if ($after.active.build -ne $older -or $null -ne $after.previous) { throw 'Rollback pointer is wrong' }
    if (!(Test-Path (Join-Path $store "booted-$newer")) -or !(Test-Path (Join-Path $store "booted-$older"))) {
        throw 'Both rejected and previous Windows executables must actually start'
    }
} finally {
    Remove-Item Env:MC_TEST_REJECT_BUILD -ErrorAction SilentlyContinue
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
}
