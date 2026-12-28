$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$dllDir = Join-Path $root 'target/release'
New-Item -ItemType Directory -Force $dllDir | Out-Null

# 1. 轻量版 DLL（约 2,200 词条）
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml')
$liteDll = Join-Path $dllDir 'shurufa_windows_lite.dll'
Copy-Item -Path (Join-Path $dllDir 'shurufa_windows.dll') -Destination $liteDll -Force

# 2. 完全版 DLL（约 6 万词条）
cargo build --release --manifest-path (Join-Path $root 'Cargo.toml') --features full-dict
$fullDll = Join-Path $dllDir 'shurufa_windows_full.dll'
Copy-Item -Path (Join-Path $dllDir 'shurufa_windows.dll') -Destination $fullDll -Force

# 3. 设置中心（安装程序会内嵌并写入安装目录）
$settingsDir = Join-Path $root 'settings'
cargo build --release --manifest-path (Join-Path $settingsDir 'Cargo.toml')
$env:SHURUFA_SETTINGS_PATH = Join-Path $settingsDir 'target/release/shurufa-settings.exe'

# 4. 编译内嵌对应 DLL 的图形安装/卸载程序
$installerDir = Join-Path $root 'installer'
$env:SHURUFA_DLL_PATH = $liteDll
cargo build --release --manifest-path (Join-Path $installerDir 'Cargo.toml')
Copy-Item -Path (Join-Path $installerDir 'target/release/shurufa-setup.exe') `
  -Destination (Join-Path $dllDir 'shurufa-setup-lite.exe') -Force

$env:SHURUFA_DLL_PATH = $fullDll
cargo build --release --manifest-path (Join-Path $installerDir 'Cargo.toml') --features full-dict
Copy-Item -Path (Join-Path $installerDir 'target/release/shurufa-setup.exe') `
  -Destination (Join-Path $dllDir 'shurufa-setup-full.exe') -Force

# 5. 生成传统脚本分发目录（供 CI 校验注册流程与高级用户使用）
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item -Path (Join-Path $dllDir 'shurufa_windows.dll') -Destination (Join-Path $dist 'shurufa_windows.dll') -Force
Copy-Item -Path $env:SHURUFA_SETTINGS_PATH -Destination (Join-Path $dist 'shurufa-settings.exe') -Force
foreach ($name in @('install.ps1', 'uninstall.ps1', 'check.ps1', '安装输入法.bat', '卸载输入法.bat', '检查安装.bat', 'install.bat', 'uninstall.bat', 'check.bat')) {
    Copy-Item -Path (Join-Path $root $name) -Destination $dist -Force
}

Write-Host "轻量版安装包：$dllDir\shurufa-setup-lite.exe"
Write-Host "完全版安装包：$dllDir\shurufa-setup-full.exe"
