$ErrorActionPreference = "Stop"

Write-Host "Checking Rust toolchain..."
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust/Cargo not found. Install Rust from https://rustup.rs/ and reopen PowerShell."
}

Write-Host "Building FFM Rust Core for Windows x64..."
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw "Build failed with exit code $LASTEXITCODE" }

$exe = "target\x86_64-pc-windows-msvc\release\ffm-rust-core.exe"
if (-not (Test-Path $exe)) { throw "Build completed but EXE was not found: $exe" }
Write-Host "SUCCESS: $((Resolve-Path $exe).Path)"
