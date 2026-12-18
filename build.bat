@echo off
setlocal
cd /d "%~dp0" || exit /b 1
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust toolchain not found. Install Rust from https://rustup.rs/
  exit /b 1
)
cargo test --locked --all-targets || exit /b 1
cargo build --locked --release || exit /b 1
echo Built target\release\minecraft-rust.exe

