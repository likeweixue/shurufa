# 输入法 · Windows 卸载脚本
$ErrorActionPreference = 'Stop'

$clsid = '{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}'
Remove-Item -Path "HKCU:\Software\Classes\CLSID\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "HKCU:\Software\Microsoft\CTF\TIP\$clsid" -Recurse -Force -ErrorAction SilentlyContinue

$target = Join-Path $env:LOCALAPPDATA 'Shurufa\shurufa_windows.dll'
if (Test-Path $target) {
    Remove-Item -Path $target -Force -ErrorAction SilentlyContinue
}
Write-Host '已卸载 输入法。'
