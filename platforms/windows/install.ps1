# 输入法 · Windows 用户级安装（无需管理员权限）
$ErrorActionPreference = 'Stop'

$clsid = '{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}'
$profile = '{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}'
$keyboardCat = '{34745C63-B2F0-4784-8B67-5E12C8701A31}'
$trayCat = '{25504FB4-7BAB-4BC1-9C69-CF81890F0EF5}'
$langId = '00000804'

$dll = Join-Path $PSScriptRoot 'shurufa_windows.dll'
if (-not (Test-Path $dll)) {
    throw "未找到 shurufa_windows.dll，请确认与 install.ps1 位于同一目录"
}

$installDir = Join-Path $env:LOCALAPPDATA 'Shurufa'
New-Item -ItemType Directory -Force $installDir | Out-Null
$target = Join-Path $installDir 'shurufa_windows.dll'
Copy-Item -Path $dll -Destination $target -Force

# 1. COM 组件注册（HKCU，仅当前用户）
$clsidKey = "HKCU:\Software\Classes\CLSID\$clsid"
New-Item -Path $clsidKey -Force | Out-Null
Set-ItemProperty -Path $clsidKey -Name '(default)' -Value '输入法 (WorkBuddy & likeweixue)'
$inprocKey = Join-Path $clsidKey 'InprocServer32'
New-Item -Path $inprocKey -Force | Out-Null
Set-ItemProperty -Path $inprocKey -Name '(default)' -Value $target
Set-ItemProperty -Path $inprocKey -Name 'ThreadingModel' -Value 'Apartment'

# 2. TSF 语言配置文件
$tipKey = "HKCU:\Software\Microsoft\CTF\TIP\$clsid"
New-Item -Path $tipKey -Force | Out-Null
Set-ItemProperty -Path $tipKey -Name 'Enable' -Type DWord -Value 1
New-Item -Path (Join-Path $tipKey "Category\$keyboardCat") -Force | Out-Null
New-Item -Path (Join-Path $tipKey "Category\$trayCat") -Force | Out-Null

$profileKey = Join-Path $tipKey "LanguageProfile\$langId\$profile"
New-Item -Path $profileKey -Force | Out-Null
Set-ItemProperty -Path $profileKey -Name 'DisplayName' -Value '输入法'
Set-ItemProperty -Path $profileKey -Name 'Description' -Value 'WorkBuddy & likeweixue 轻量离线拼音输入法'
Set-ItemProperty -Path $profileKey -Name 'Enable' -Type DWord -Value 1

# 3. 确保中文语言已加入用户语言列表
$langKey = 'HKCU:\Control Panel\International\User Profile'
New-Item -Path $langKey -Force | Out-Null
$langs = @(Get-ItemPropertyValue -Path $langKey -Name 'Languages' -ErrorAction SilentlyContinue)
if ($null -eq $langs) { $langs = @() }
if ($langs -notcontains 'zh-CN') {
    $langs += 'zh-CN'
    Set-ItemProperty -Path $langKey -Name 'Languages' -Value $langs
}

Write-Host ''
Write-Host '安装完成：输入法 已注册到当前用户。' -ForegroundColor Green
Write-Host '请按 Win + 空格 切换到「中文(简体，中国) → 输入法」，或到 设置 → 时间和语言 → 语言 → 中文选项 → 键盘 中启用。'
Write-Host '若列表未立即刷新，注销并重新登录一次即可。'
Write-Host "DLL 路径：$target"
