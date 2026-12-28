$ErrorActionPreference = 'Stop'
cargo build --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
$dll = Join-Path $PSScriptRoot 'target/release/shurufa_windows.dll'
if (-not (Test-Path $dll)) {
    throw "未找到 $dll"
}

$dist = Join-Path $PSScriptRoot 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item -Path $dll -Destination (Join-Path $dist 'shurufa_windows.dll') -Force
foreach ($name in @('install.ps1', 'uninstall.ps1', 'check.ps1', '安装输入法.bat', '卸载输入法.bat', '检查安装.bat')) {
    Copy-Item -Path (Join-Path $PSScriptRoot $name) -Destination $dist -Force
}
# ASCII 别名：避免部分解压工具/非中文区域系统下中文文件名乱码
Copy-Item -Path (Join-Path $PSScriptRoot '安装输入法.bat') -Destination (Join-Path $dist 'install.bat') -Force
Copy-Item -Path (Join-Path $PSScriptRoot '卸载输入法.bat') -Destination (Join-Path $dist 'uninstall.bat') -Force
Copy-Item -Path (Join-Path $PSScriptRoot '检查安装.bat') -Destination (Join-Path $dist 'check.bat') -Force
@'
输入法 · Windows 系统拼音输入法 (TSF)
WorkBuddy & likeweixue

【安装】双击 install.bat 或 安装输入法.bat（会自动请求管理员权限）
【卸载】双击 uninstall.bat 或 卸载输入法.bat
【诊断】双击 check.bat 或 检查安装.bat，查看注册状态

注意：shurufa.exe / shurufa-cli.exe 是命令行体验工具，不是系统输入法，
      不要运行它们来打字。

安装后按 Win + 空格，选择「中文(简体，中国) → 输入法」；
若列表未刷新，注销并重新登录一次即可。

使用：字母输入拼音，空格/1-9 选词，Enter 上屏拼音，Backspace 退格，Esc 取消。
'@ | Set-Content -Path (Join-Path $dist 'README.txt') -Encoding UTF8

$zipDir = Join-Path $PSScriptRoot 'target/release'
New-Item -ItemType Directory -Force $zipDir | Out-Null
$zip = Join-Path $zipDir 'shurufa-windows.zip'
Compress-Archive -Path (Join-Path $dist '*') -DestinationPath $zip -Force
Write-Host "构建完成：$dll"
Write-Host "安装包：$zip"
