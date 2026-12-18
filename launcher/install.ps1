param([string]$Root = "$env:APPDATA\.minecraft")
$ErrorActionPreference = 'Stop'
$id = '26.4.1-Rust'
$base = Join-Path $Root 'versions\26.4.1'
if (!(Test-Path "$base\26.4.1.jar") -or !(Test-Path "$base\26.4.1.json")) {
    throw 'Select the game directory containing versions\26.4.1'
}
$info = Get-Content -Raw -LiteralPath "$base\26.4.1.json" | ConvertFrom-Json
$dest = Join-Path $Root "versions\$id"
if ((Test-Path $dest) -and !(Test-Path "$dest\.rust-profile")) {throw "Unmanaged profile exists: $dest"}
[IO.Directory]::CreateDirectory($dest) | Out-Null
Set-Content "$dest\.rust-profile" 'minecraft-for-rust'
Copy-Item "$PSScriptRoot\bootstrap.jar" "$dest\$id.jar" -Force
Copy-Item "$PSScriptRoot\minecraft-rust.exe" "$dest\minecraft-rust.exe" -Force
$profile = [ordered]@{
    id=$id
    mainClass='rustclient.Bootstrap'
    type='release'
    time=$info.time
    releaseTime=$info.releaseTime
    javaVersion=$info.javaVersion
    assets=$info.assets
    assetIndex=$info.assetIndex
    libraries=@()
    arguments=@{game=@('--rust');jvm=@('-cp','${classpath}')}
}
[IO.File]::WriteAllText("$dest\$id.json", ($profile | ConvertTo-Json -Depth 12), [Text.UTF8Encoding]::new($false))
Write-Host "Installed $dest. Restart TLauncher and select $id."
