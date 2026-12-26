# 输入法 · Windows 系统输入法卸载脚本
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

function Uninstall-User {
    $cs = @'
using System;
using System.Runtime.InteropServices;
public static class ShurufaLayoutU {
    [DllImport("input.dll", EntryPoint = "InstallLayoutOrTip", CharSet = CharSet.Unicode, PreserveSig = false)]
    public static extern void Install(string psz, uint dwFlags);
}
'@
    if (-not ('ShurufaLayoutU' -as [type])) { Add-Type -TypeDefinition $cs }
    try { [ShurufaLayoutU]::Install($tipId, 0x1) } catch { }

    try {
        $list = Get-WinUserLanguageList
        $changed = $false
        foreach ($lang in $list) {
            for ($i = $lang.InputMethodTips.Count - 1; $i -ge 0; $i--) {
                if ($lang.InputMethodTips[$i] -match [regex]::Escape($clsid)) {
                    $lang.InputMethodTips.RemoveAt($i)
                    $changed = $true
                }
            }
        }
        if ($changed) { Set-WinUserLanguageList $list -Force }
    } catch { }
    Write-Host '==> 已从当前用户输入法列表移除'
}

function Uninstall-Machine {
    if (-not (Test-IsAdmin)) {
        throw '卸载机器级注册需要管理员权限，请通过 卸载输入法.bat 运行。'
    }
    $cs = @'
using System;
using System.Runtime.InteropServices;
public static class ShurufaTsfU {
    [ComImport, Guid("C3ACEFB5-F69D-4905-938F-FCADCF4BE830"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfCategoryMgr {
        void RegisterCategory(ref Guid rclsid, ref Guid rcatid, ref Guid rguid);
        void UnregisterCategory(ref Guid rclsid, ref Guid rcatid, ref Guid rguid);
    }
    [ComImport, Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfInputProcessorProfiles {
        void Register(ref Guid rclsid);
        void Unregister(ref Guid rclsid);
        void AddLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile,
            [MarshalAs(UnmanagedType.LPWStr)] string pchDesc, uint cchDesc,
            [MarshalAs(UnmanagedType.LPWStr)] string pchIconFile, uint cchFile, uint uIconIndex);
        void RemoveLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile, int fEnable);
    }
    [DllImport("ole32.dll", PreserveSig = false)]
    private static extern void CoCreateInstance(ref Guid rclsid, IntPtr outer, uint clsctx, ref Guid riid, out IntPtr ppv);
    private static readonly string[] Categories = new string[] {
        "34745C63-B2F0-4784-8B67-5E12C8701A31",
        "49D2F9CF-1F5E-11D7-A6D3-00065B84435C",
        "CCF05DD7-4A87-11D7-A6E2-00065B84435C",
        "13A016DF-560B-46CD-947A-4C3AF1E0E35D",
        "25504FB4-7BAB-4BC1-9C69-CF81890F0EF5"
    };
    public static void Unregister(string clsidStr, string profileStr) {
        Guid clsid = new Guid(clsidStr);
        Guid profile = new Guid(profileStr);
        IntPtr raw;
        Guid cCat = new Guid("A4B544A1-438D-4B41-9325-869523E2D6C7");
        Guid iCat = new Guid("C3ACEFB5-F69D-4905-938F-FCADCF4BE830");
        CoCreateInstance(ref cCat, IntPtr.Zero, 1, ref iCat, out raw);
        try {
            var cm = (ITfCategoryMgr)Marshal.GetObjectForIUnknown(raw);
            foreach (var s in Categories) {
                Guid cat = new Guid(s);
                try { cm.UnregisterCategory(ref clsid, ref cat, ref clsid); } catch { }
            }
        } finally { Marshal.Release(raw); }
        Guid cProfiles = new Guid("33C53A50-F456-4884-B049-85FD643ECFED");
        Guid iProfiles = new Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA");
        CoCreateInstance(ref cProfiles, IntPtr.Zero, 1, ref iProfiles, out raw);
        try {
            var p = (ITfInputProcessorProfiles)Marshal.GetObjectForIUnknown(raw);
            try { p.RemoveLanguageProfile(ref clsid, 0x0804, ref profile, 1); } catch { }
            try { p.Unregister(ref clsid); } catch { }
        } finally { Marshal.Release(raw); }
    }
}
'@
    if (-not ('ShurufaTsfU' -as [type])) { Add-Type -TypeDefinition $cs }
    try { [ShurufaTsfU]::Unregister($clsid, $profile) } catch { }

    Remove-Item -Path "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path "HKLM:\Software\Classes\CLSID\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
    $target = Join-Path $env:ProgramFiles 'Shurufa\shurufa_windows.dll'
    Remove-Item -Path $target -Force -ErrorAction SilentlyContinue
    Write-Host '==> 已清理系统级注册'
}

if ($UserOnly) {
    Uninstall-User
} elseif ($MachineOnly) {
    Uninstall-Machine
} else {
    Uninstall-User
    if (Test-IsAdmin) {
        Uninstall-Machine
    } else {
        $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @(
            '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-MachineOnly'
        ) -Verb RunAs -Wait -PassThru
        if ($p.ExitCode -ne 0) { Write-Host "机器级清理未完成（退出码 $($p.ExitCode)）" -ForegroundColor Yellow }
    }
    Write-Host '已卸载 输入法。' -ForegroundColor Green
}
