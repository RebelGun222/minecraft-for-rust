@echo off
setlocal
cd /d "%~dp0" || exit /b 1
cargo test --locked --release --all-targets || exit /b 1
cargo build --locked --release || exit /b 1
if not exist target\bootstrap mkdir target\bootstrap
javac --release 17 -d target\bootstrap launcher\Bootstrap.java || exit /b 1
jar --create --file target\release\bootstrap.jar -C target\bootstrap . || exit /b 1
copy /y launcher\Install.cmd target\release\ || exit /b 1
copy /y README.md target\release\ || exit /b 1
echo Built target\release\minecraft-rust.exe
