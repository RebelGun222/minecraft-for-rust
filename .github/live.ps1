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
    for ($n=0;$n -lt 120;$n++) {
        $proc = Get-Process -Name Atomic -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq [IO.Path]::GetFullPath($active) -and $_.MainWindowTitle -eq $title } | Select-Object -First 1
        if ($proc) { return $proc }
        Start-Sleep 1
    }
    throw "Missing window $title"
}
Add-Type 'using System; using System.Runtime.InteropServices; public class AtomicKeys { [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }'
try {
    Start-Process (Join-Path $root Atomic.exe) -WorkingDirectory $root
    $launcher = Wait-AtomicWindow 'Atomic 0.8.3 #803'
    if ((Get-FileHash $active).Hash -ne $env:EXPECTED_HASH) { throw 'Downloaded EXE differs' }
    if ((Get-Content -Raw (Join-Path $store selection.json) | ConvertFrom-Json).active.build -ne 803) { throw 'Wrong selection' }
    Start-Sleep 3
    if (![AtomicKeys]::PostMessageW($launcher.MainWindowHandle,256,13,0x1c0001)) { throw 'Enter failed' }
    [AtomicKeys]::PostMessageW($launcher.MainWindowHandle,257,13,0xC01C0001L) | Out-Null
    $game = Wait-AtomicWindow 'Atomic Client · prototype'
    Start-Sleep 3
    if ($game.HasExited -or $launcher.HasExited) { throw 'Early exit' }
    if ((Get-FileHash $world,$profile).Hash -join ',' -ne $before) { throw 'Data changed' }
    Write-Host "Update, restart and Play opened build 803 with unchanged world and profile."
} finally {
    Get-Process Atomic -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith("$root\") } | Stop-Process -Force
}
