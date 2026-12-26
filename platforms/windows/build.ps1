$ErrorActionPreference = 'Stop'
cargo build --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
$dll = Join-Path $PSScriptRoot 'target/release/shurufa_windows.dll'
if (-not (Test-Path $dll)) {
    throw "未找到 $dll"
}

$dist = Join-Path $PSScriptRoot 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item -Path $dll -Destination (Join-Path $dist 'shurufa_windows.dll') -Force
Copy-Item -Path (Join-Path $PSScriptRoot 'install.ps1') -Destination $dist -Force
Copy-Item -Path (Join-Path $PSScriptRoot 'uninstall.ps1') -Destination $dist -Force
@'
输入法 · Windows TSF 输入法
WorkBuddy & likeweixue

安装：右键 install.ps1 → 使用 PowerShell 运行（无需管理员权限）
卸载：运行 uninstall.ps1

安装后按 Win + 空格，选择「中文(简体，中国) → 输入法」。
输入拼音后按空格选择首个候选，数字 1-9 选择对应候选，Enter 上屏拼音，Esc 取消。
'@ | Set-Content -Path (Join-Path $dist 'README.txt') -Encoding UTF8

$zipDir = Join-Path $PSScriptRoot 'target/release'
New-Item -ItemType Directory -Force $zipDir | Out-Null
$zip = Join-Path $zipDir 'shurufa-windows.zip'
Compress-Archive -Path (Join-Path $dist '*') -DestinationPath $zip -Force
Write-Host "构建完成：$dll"
Write-Host "安装包：$zip"
