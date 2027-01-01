# 人民的输入法 · Windows 安装状态诊断
param([switch]$Strict)
$ErrorActionPreference = 'Continue'
$clsid = '{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}'
$profile = '{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}'
$langId = '0x00000804'

Write-Host '=== 人民的输入法 安装诊断 ==='
$dll = Join-Path $env:ProgramFiles 'Shurufa\shurufa_windows.dll'
Write-Host ("DLL 文件      : {0}  [{1}]" -f $dll, $(if (Test-Path $dll) { 'OK' } else { '缺失' }))
$settings = Join-Path $env:ProgramFiles 'Shurufa\shurufa-settings.exe'
Write-Host ("设置中心      : {0}  [{1}]" -f $settings, $(if (Test-Path $settings) { 'OK' } else { '缺失' }))
$com = "HKLM:\Software\Classes\CLSID\$clsid\InprocServer32"
$comPath = if (Test-Path $com) { (Get-ItemProperty $com).'(default)' } else { '' }
Write-Host ("COM 注册      : {0}  [{1}]" -f $comPath, $(if ($comPath -eq $dll) { 'OK' } else { '异常' }))
$tips = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid\LanguageProfile\$langId\$profile"
Write-Host ("TSF 配置      : {0}  [{1}]" -f $tips, $(if (Test-Path $tips) { 'OK' } else { '缺失' }))
if (Test-Path $tips) {
    $p = Get-ItemProperty $tips
    Write-Host ("  描述        : {0}" -f $p.Description)
    Write-Host ("  Enable      : {0}" -f $p.Enable)
}
$cat = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid\Category\Category\{34745C63-B2F0-4784-8B67-5E12C8701A31}\$clsid"
Write-Host ("键盘类别      : [{0}]" -f $(if (Test-Path $cat) { 'OK' } else { '缺失' }))
$userTips = Get-WinUserLanguageList | ForEach-Object { $_.InputMethodTips } | Where-Object { $_ -match [regex]::Escape($clsid) }
Write-Host ("用户启用列表  : {0}  [{1}]" -f $userTips, $(if ($userTips) { 'OK' } else { '未启用' }))
Write-Host ''
Write-Host '若上述项目均为 OK，但 Win+空格 仍看不到：注销并重新登录一次。'
Write-Host '若 TSF 配置缺失：请以管理员身份重新运行 安装输入法.bat。'

# -Strict 供 CI 使用：任一检查项缺失即抛错，避免"只打印不把关"。
if ($Strict) {
    $missing = @()
    if (-not (Test-Path $dll)) { $missing += 'DLL 文件' }
    if (-not (Test-Path $settings)) { $missing += '设置中心' }
    if ($comPath -ne $dll) { $missing += 'COM 注册' }
    if (-not (Test-Path $tips)) { $missing += 'TSF 配置' }
    if (-not (Test-Path $cat)) { $missing += '键盘类别' }
    if (-not $userTips) { $missing += '用户启用列表' }
    if ($missing.Count -gt 0) { throw "安装诊断未通过：$($missing -join '、')" }
    Write-Host '=== 严格检查通过：全部项目 OK ==='
}
