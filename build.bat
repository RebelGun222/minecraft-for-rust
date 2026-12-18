@echo off
setlocal
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust toolchain not found. Install Rust from https://rustup.rs/
  exit /b 1
)
cargo test || exit /b 1
cargo build --release || exit /b 1
echo Built target\release\minecraft-rust.exe
