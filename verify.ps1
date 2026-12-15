$ErrorActionPreference = "Stop"
Set-Location -LiteralPath $PSScriptRoot
$target = "x86_64-pc-windows-msvc"
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo fmt --check
if ($LASTEXITCODE -ne 0) { throw "Format check failed" }
cargo clippy --locked --all-targets --release --target $target -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "Clippy failed" }
cargo test --locked --release --target $target
if ($LASTEXITCODE -ne 0) { throw "Tests failed" }
cargo build --locked --release --target $target
if ($LASTEXITCODE -ne 0) { throw "Build failed" }
Get-FileHash -Algorithm SHA256 -LiteralPath "target\$target\release\TrasladoCodex3.exe"
