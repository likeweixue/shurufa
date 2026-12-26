$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
cargo build --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
$dll = Join-Path $root 'target/release/shurufa_windows.dll'
if (Test-Path $dll) {
    Write-Host "构建完成：$dll"
} else {
    throw "未找到 $dll"
}
