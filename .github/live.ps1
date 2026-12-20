$ErrorActionPreference = 'Stop'
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
New-Item -Type Directory $root | Out-Null
$env:LOCALAPPDATA = $env:APPDATA = Join-Path $root data
$world = Join-Path $env:LOCALAPPDATA 'Atomic/standalone/worlds/default.json'
$profile = Join-Path $env:APPDATA 'Atomic/settings.json'
New-Item -ItemType Directory -Path (Split-Path $world) -Force | Out-Null
Set-Content -Path $profile -Value '{"Nickname":"TestUser","RAM":4096}'
Set-Content -Path $world -Value '{"version":1,"blocks":[[0,0,5]]}'
$before = (Get-FileHash $world,$profile).Hash -join ','
Copy-Item rebel-launcher/target/release/Atomic.exe $root
$store = Join-Path $root '.atomic-standalone-updates'
$active = Join-Path $store "803-$env:EXPECTED_HASH/Atomic.exe"
function Wait-AtomicWindow($title) {
    for ($n=0;$n -lt 80;$n++) {
        if (($n % 10) -eq 3) {
            Get-Process -Name Atomic -ErrorAction SilentlyContinue | Format-Table Id,Path,MainWindowTitle | Out-Host
            if (Test-Path $store) { Get-ChildItem -Recurse $store -Filter '*.json' | Get-Content | Out-Host }
            if (Test-Path "$root/start.log") { Get-Content "$root/start.log" -Tail 8 | Out-Host }
            if ($starter.HasExited -and $starter.ExitCode -ne 0) { throw "Starter failed: $($starter.ExitCode)" }
        }
        $proc = Get-Process -Name Atomic -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq [IO.Path]::GetFullPath($active) -and $_.MainWindowTitle -eq $title } | Select-Object -First 1
        if ($proc) { return $proc }
        Start-Sleep 1
    }
    throw "Missing window $title"
}
Add-Type 'using System; using System.Runtime.InteropServices; public class AtomicKeys { [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }'
try {
    # Runner-only OpenGL driver. No driver files enter any artifact or release.
    $archive = Join-Path $env:RUNNER_TEMP 'mesa.7z'
    curl.exe -q -fsSL --retry 2 --max-time 90 -o $archive 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.2/mesa3d-26.3.2-release-msvc.7z'
    if ($LASTEXITCODE -or (Get-FileHash $archive).Hash -ne 'c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08') { throw 'CI driver digest failed' }
    7z e $archive "-o$root" 'x64/opengl32.dll' 'x64/libgallium_wgl.dll' 'x64/libglapi.dll' -y
    if ($LASTEXITCODE -or !(Test-Path "$root/opengl32.dll")) { throw 'CI driver missing' }
    $env:GALLIUM_DRIVER='llvmpipe'
    $env:LIBGL_ALWAYS_SOFTWARE='true'
    $driverDir=Split-Path $active
    New-Item -Type Directory -Force $driverDir | Out-Null
    Copy-Item "$root/*.dll" $driverDir
    $starter=Start-Process (Join-Path $root Atomic.exe) -WorkingDirectory $root -PassThru -RedirectStandardError "$root/start.log"
    $launcher = Wait-AtomicWindow 'Atomic 0.8.3 #803'
    if ((Get-FileHash $active).Hash -ne $env:EXPECTED_HASH) { throw 'Downloaded EXE differs' }
    if ((Get-Content -Raw (Join-Path $store selection.json) | ConvertFrom-Json).active.build -ne 803) { throw 'Wrong selection' }
    Start-Sleep 3
    if (![AtomicKeys]::PostMessageW($launcher.MainWindowHandle,256,13,0x1c0001)) { throw 'Enter failed' }
    [AtomicKeys]::PostMessageW($launcher.MainWindowHandle,257,13,0xC01C0001L) | Out-Null
    $game = Wait-AtomicWindow 'Atomic Client · prototype'
    Start-Sleep 3
    if ($game.HasExited -or $launcher.HasExited) { throw 'Early exit' }
    if (((Get-FileHash $world,$profile).Hash -join ',') -ne $before) { throw 'Data changed' }
    Write-Host "Update, restart and Play opened build 803 with unchanged world and profile."
} finally {
    Get-Process Atomic -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith("$root\") } | Stop-Process -Force
}
