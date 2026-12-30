$ErrorActionPreference = "Stop"

Write-Host "Building ffm-rust-core (Windows x64 portable release)..." -ForegroundColor Cyan

$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) {
    throw "Build failed with exit code $LASTEXITCODE"
}

$exe = "target\x86_64-pc-windows-msvc\release\ffm-rust-core.exe"
if (-not (Test-Path $exe)) {
    throw "Build completed but EXE was not found: $exe"
}

$info = Get-Item $exe
Write-Host ("SUCCESS: {0} ({1:N2} MB)" -f $info.FullName, ($info.Length / 1MB)) -ForegroundColor Green
