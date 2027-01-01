#Requires -Version 5.1
<#
.SYNOPSIS
  Removes the per-user .keyseal file association and icon registered by Keyseal.
.DESCRIPTION
  No administrator rights are required. This only removes the file type
  association under HKCU\Software\Classes and the cached icon in
  %LOCALAPPDATA%\Keyseal\keyseal.ico. The vault files, config.json and the
  browser native host are left untouched.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$keys = @(
    "HKCU:\Software\Classes\.keyseal",
    "HKCU:\Software\Classes\Keyseal.Vault"
)
$removed = $false
foreach ($key in $keys) {
    if (Test-Path -LiteralPath $key) {
        Remove-Item -LiteralPath $key -Recurse -Force
        $removed = $true
    }
}

$icon = Join-Path $env:LOCALAPPDATA "Keyseal\keyseal.ico"
if (Test-Path -LiteralPath $icon) {
    Remove-Item -LiteralPath $icon -Force
    $removed = $true
}

if ($removed) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class KeysealShellCleanup {
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int eventId, uint flags, IntPtr item1, IntPtr item2);
}
"@
    [KeysealShellCleanup]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
}

Write-Host "已清理 Keyseal 的 .keyseal 文件关联与图标（保险库文件未删除）。" -ForegroundColor Green
