#Requires -Version 5.1
<#
.SYNOPSIS
  Removes the Keyseal Windows Credential Provider registration. The vault is untouched.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "此脚本需要管理员权限。请右键 PowerShell -> 以管理员身份运行，然后重新执行。"
}

$clsid = "7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70"
$providerKey = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{$clsid}"
if (Test-Path -LiteralPath $providerKey) {
    Remove-Item -LiteralPath $providerKey -Recurse -Force
}
$clsidKey = "HKLM:\SOFTWARE\Classes\CLSID\{$clsid}"
if (Test-Path -LiteralPath $clsidKey) {
    Remove-Item -LiteralPath $clsidKey -Recurse -Force
}

$installed = Join-Path $env:ProgramFiles "Keyseal\keyseal-win-provider.dll"
if (Test-Path -LiteralPath $installed) {
    Remove-Item -LiteralPath $installed -Force
}

Write-Host "Keyseal Credential Provider 注册已移除（保险库文件未受影响）。" -ForegroundColor Green
Write-Host "如果当前有进程正在使用该 DLL，注销或重启后即可删除文件。"
