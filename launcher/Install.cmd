@echo off
setlocal
set "root=%APPDATA%\.minecraft"
if exist "%root%\versions\26.4.1\26.4.1.jar" goto install
set /p "root=Game directory containing versions (without quotes): "
:install
powershell.exe -NoProfile -File "%~dp0install.ps1" -Root "%root%"
pause
