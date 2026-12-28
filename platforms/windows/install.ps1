# 输入法 · Windows 系统输入法安装脚本
# 1) 机器级：HKLM COM + TSF TIP 与类别注册（需要管理员，脚本会自动请求）
# 2) 用户级：把输入法加入当前用户的语言/键盘列表，使 Win+空格 可见
param(
    [switch]$MachineOnly,
    [switch]$UserOnly
)
$ErrorActionPreference = 'Stop'

$clsid = '{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}'
$profile = '{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}'
$tipId = "0804:$clsid$profile"
$langId = '0x00000804'

function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    $p = New-Object Security.Principal.WindowsPrincipal($id)
    return $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Install-Machine {
    if (-not (Test-IsAdmin)) {
        throw '机器级注册需要管理员权限，请通过安装输入法.bat 运行以自动提权。'
    }
    $dll = Join-Path $PSScriptRoot 'shurufa_windows.dll'
    if (-not (Test-Path $dll)) {
        throw "未找到 shurufa_windows.dll，请确认与安装脚本位于同一目录。"
    }

    $installDir = Join-Path $env:ProgramFiles 'Shurufa'
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    $target = Join-Path $installDir 'shurufa_windows.dll'
    Copy-Item -Path $dll -Destination $target -Force
    Write-Host "==> 已复制 DLL：$target"

    # 1. COM 组件注册（HKLM）
    $clsidKey = "HKLM:\Software\Classes\CLSID\$clsid"
    New-Item -Path $clsidKey -Force | Out-Null
    Set-ItemProperty -Path $clsidKey -Name '(default)' -Value '输入法 (WorkBuddy & likeweixue)'
    $inprocKey = Join-Path $clsidKey 'InprocServer32'
    New-Item -Path $inprocKey -Force | Out-Null
    Set-ItemProperty -Path $inprocKey -Name '(default)' -Value $target
    Set-ItemProperty -Path $inprocKey -Name 'ThreadingModel' -Value 'Apartment'

    # 2. 调用 Windows TSF 官方 COM 接口注册 TIP 与类别
    $cs = @'
using System;
using System.Runtime.InteropServices;

public static class ShurufaTsf {
    [ComImport, Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfInputProcessorProfiles {
        void Register(ref Guid rclsid);
        void Unregister(ref Guid rclsid);
        void AddLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile,
            [MarshalAs(UnmanagedType.LPWStr)] string pchDesc, uint cchDesc,
            [MarshalAs(UnmanagedType.LPWStr)] string pchIconFile, uint cchFile, uint uIconIndex);
        void RemoveLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile);
        void _slot4();
        void _slot5();
        void _slot6();
        void _slot7();
        void _slot8();
        void _slot9();
        void _slot10();
        void _slot11();
        void _slot12();
        void _slot13();
        void EnableLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile, [MarshalAs(UnmanagedType.Bool)] bool fEnable);
        void IsEnabledLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile, out int pfEnable);
        void EnableLanguageProfileByDefault(ref Guid rclsid, ushort langid, ref Guid guidProfile, [MarshalAs(UnmanagedType.Bool)] bool fEnable);
        void SubstituteKeyboardLayout(ref Guid rclsid, ushort langid, ref Guid guidProfile, IntPtr hKL);
    }

    [ComImport, Guid("C3ACEFB5-F69D-4905-938F-FCADCF4BE830"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfCategoryMgr {
        void RegisterCategory(ref Guid rclsid, ref Guid rcatid, ref Guid rguid);
        void UnregisterCategory(ref Guid rclsid, ref Guid rcatid, ref Guid rguid);
    }

    [DllImport("ole32.dll", PreserveSig = false)]
    private static extern void CoCreateInstance(ref Guid rclsid, IntPtr outer, uint clsctx, ref Guid riid, out IntPtr ppv);

    private static readonly string[] Categories = new string[] {
        "34745C63-B2F0-4784-8B67-5E12C8701A31", // GUID_TFCAT_TIP_KEYBOARD
        "49D2F9CF-1F5E-11D7-A6D3-00065B84435C", // GUID_TFCAT_TIPCAP_UIELEMENTENABLED
        "CCF05DD7-4A87-11D7-A6E2-00065B84435C", // GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT
        "13A016DF-560B-46CD-947A-4C3AF1E0E35D", // GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT
        "25504FB4-7BAB-4BC1-9C69-CF81890F0EF5"  // GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT
    };

    public static void Register(string clsidStr, string profileStr, string desc) {
        Guid clsid = new Guid(clsidStr);
        Guid profile = new Guid(profileStr);
        Guid cProfiles = new Guid("33C53A50-F456-4884-B049-85FD643ECFED");
        Guid iProfiles = new Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA");
        IntPtr raw;
        CoCreateInstance(ref cProfiles, IntPtr.Zero, 1, ref iProfiles, out raw);
        try {
            var profiles = (ITfInputProcessorProfiles)Marshal.GetObjectForIUnknown(raw);
            profiles.Register(ref clsid);
            profiles.AddLanguageProfile(ref clsid, 0x0804, ref profile, desc, (uint)desc.Length, null, 0, 0);
            profiles.EnableLanguageProfile(ref clsid, 0x0804, ref profile, true);
            profiles.EnableLanguageProfileByDefault(ref clsid, 0x0804, ref profile, true);
        } finally {
            Marshal.Release(raw);
        }
        Guid cCat = new Guid("A4B544A1-438D-4B41-9325-869523E2D6C7");
        Guid iCat = new Guid("C3ACEFB5-F69D-4905-938F-FCADCF4BE830");
        CoCreateInstance(ref cCat, IntPtr.Zero, 1, ref iCat, out raw);
        try {
            var catMgr = (ITfCategoryMgr)Marshal.GetObjectForIUnknown(raw);
            foreach (var s in Categories) {
                Guid cat = new Guid(s);
                catMgr.RegisterCategory(ref clsid, ref cat, ref clsid);
            }
        } finally {
            Marshal.Release(raw);
        }
    }

    public static void Unregister(string clsidStr, string profileStr) {
        Guid clsid = new Guid(clsidStr);
        Guid profile = new Guid(profileStr);
        Guid cCat = new Guid("A4B544A1-438D-4B41-9325-869523E2D6C7");
        Guid iCat = new Guid("C3ACEFB5-F69D-4905-938F-FCADCF4BE830");
        IntPtr raw;
        CoCreateInstance(ref cCat, IntPtr.Zero, 1, ref iCat, out raw);
        try {
            var catMgr = (ITfCategoryMgr)Marshal.GetObjectForIUnknown(raw);
            foreach (var s in Categories) {
                Guid cat = new Guid(s);
                try { catMgr.UnregisterCategory(ref clsid, ref cat, ref clsid); } catch { }
            }
        } finally {
            Marshal.Release(raw);
        }
        Guid cProfiles = new Guid("33C53A50-F456-4884-B049-85FD643ECFED");
        Guid iProfiles = new Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA");
        CoCreateInstance(ref cProfiles, IntPtr.Zero, 1, ref iProfiles, out raw);
        try {
            var profiles = (ITfInputProcessorProfiles)Marshal.GetObjectForIUnknown(raw);
            try { profiles.RemoveLanguageProfile(ref clsid, 0x0804, ref profile); } catch { }
            try { profiles.Unregister(ref clsid); } catch { }
        } finally {
            Marshal.Release(raw);
        }
    }
}
'@
    if (-not ('ShurufaTsf' -as [type])) {
        Add-Type -TypeDefinition $cs
    }

    try {
        [ShurufaTsf]::Register($clsid, $profile, '输入法')
        Write-Host '==> 已通过 TSF 接口注册输入法配置与类别'
    } catch {
        Write-Host "==> TSF 接口注册失败，回退到直接写注册表：$($_.Exception.Message)" -ForegroundColor Yellow
        $tipKey = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid"
        $profileKey = Join-Path $tipKey "LanguageProfile\$langId\$profile"
        New-Item -Path $profileKey -Force | Out-Null
        Set-ItemProperty -Path $profileKey -Name 'Description' -Value '输入法'
        Set-ItemProperty -Path $profileKey -Name 'Enable' -Type DWord -Value 1
        foreach ($cat in @(
            '{34745C63-B2F0-4784-8B67-5E12C8701A31}',
            '{49D2F9CF-1F5E-11D7-A6D3-00065B84435C}',
            '{CCF05DD7-4A87-11D7-A6E2-00065B84435C}',
            '{13A016DF-560B-46CD-947A-4C3AF1E0E35D}',
            '{25504FB4-7BAB-4BC1-9C69-CF81890F0EF5}'
        )) {
            New-Item -Path (Join-Path $tipKey "Category\Category\$cat\$clsid") -Force | Out-Null
            New-Item -Path (Join-Path $tipKey "Category\Item\$clsid\$cat") -Force | Out-Null
        }
    }

    # 校验机器级注册是否真的落地
    $check = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid\LanguageProfile\$langId\$profile"
    if (-not (Test-Path $check)) {
        throw "TSF 机器级注册未生效（缺少 $check）"
    }
}

function Install-User {
    $tipKey = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid\LanguageProfile\$langId\$profile"
    if (-not (Test-Path $tipKey)) {
        throw '尚未完成机器级注册，请先运行机器级安装。'
    }

    # 1. 调用 input.dll!InstallLayoutOrTip 把 TIP 加入当前用户输入法列表
    $cs = @'
using System;
using System.Runtime.InteropServices;
public static class ShurufaLayout {
    [DllImport("input.dll", EntryPoint = "InstallLayoutOrTip", CharSet = CharSet.Unicode, PreserveSig = false)]
    public static extern void Install(string psz, uint dwFlags);
}
'@
    if (-not ('ShurufaLayout' -as [type])) {
        Add-Type -TypeDefinition $cs
    }
    try {
        [ShurufaLayout]::Install($tipId, 0)
        Write-Host '==> 已通过 InstallLayoutOrTip 启用当前用户输入法'
    } catch {
        Write-Host "==> InstallLayoutOrTip 未成功，改用用户语言列表：$($_.Exception.Message)" -ForegroundColor Yellow
    }

    # 2. 兜底：确保 zh-Hans-CN 及其 InputMethodTips 包含本输入法
    try {
        $list = Get-WinUserLanguageList
        $zh = $list | Where-Object { $_.LanguageTag -eq 'zh-Hans-CN' } | Select-Object -First 1
        if ($null -eq $zh) {
            $list.Add('zh-Hans-CN')
            $zh = $list | Where-Object { $_.LanguageTag -eq 'zh-Hans-CN' } | Select-Object -First 1
        }
        if ($zh.InputMethodTips -notcontains $tipId) {
            $zh.InputMethodTips.Add($tipId)
        }
        Set-WinUserLanguageList $list -Force
        Write-Host '==> 已写入当前用户的语言/键盘列表'
    } catch {
        Write-Host "==> 写入用户语言列表失败：$($_.Exception.Message)" -ForegroundColor Yellow
    }

    $final = Get-WinUserLanguageList | ForEach-Object { $_.InputMethodTips } | Where-Object { $_ -match [regex]::Escape($clsid) }
    if ($final) {
        Write-Host '✓ 安装成功：输入法已加入当前用户输入法列表' -ForegroundColor Green
    } else {
        Write-Host '⚠ 未能确认输入法已启用，请手动到 设置 → 时间和语言 → 语言 → 中文选项 → 键盘 → 添加键盘 中选择「输入法」' -ForegroundColor Yellow
    }
}

if ($UserOnly) {
    Install-User
} elseif ($MachineOnly) {
    Install-Machine
} else {
    if (Test-IsAdmin) {
        Install-Machine
    } else {
        Write-Host '==> 正在请求管理员权限以完成系统级注册...'
        $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @(
            '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-MachineOnly'
        ) -Verb RunAs -Wait -PassThru
        if ($p.ExitCode -ne 0) {
            throw "机器级注册失败（退出码 $($p.ExitCode)）"
        }
    }
    Install-User
    Write-Host ''
    Write-Host '请按 Win + 空格 切换到「中文(简体，中国) → 输入法」。' -ForegroundColor Cyan
    Write-Host '若列表未立即刷新，注销并重新登录一次即可。' -ForegroundColor Cyan
    Write-Host '若仍看不到，可运行同目录的 检查安装.bat 查看诊断结果。' -ForegroundColor Cyan
}
