#Requires -Version 5.1
<#
.SYNOPSIS
  Installs the Keyseal Windows Credential Provider for the Credential UI (CredUI).
.DESCRIPTION
  Requires an elevated (administrator) PowerShell. Copies the provider DLL to
  %ProgramFiles%\Keyseal and registers its COM class and Credential Provider
  entry under HKLM. It does NOT register a Windows logon/unlock tile; the
  provider only enumerates a credential for CREDUI prompts.
#>
[CmdletBinding()]
param(
    [ValidateSet("debug", "release")]
    [string]$Configuration = "release"
)

$ErrorActionPreference = "Stop"

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "此脚本需要管理员权限。请右键 PowerShell -> 以管理员身份运行，然后重新执行。"
}
if (-not [Environment]::Is64BitProcess) {
    throw "请使用 64 位 PowerShell 安装（当前提供程序 DLL 为 64 位）。"
}

$clsid = "7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70"
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$source = Join-Path $repoRoot "target\$Configuration\keyseal_win_provider.dll"
if (-not (Test-Path -LiteralPath $source)) {
    throw "找不到 $source。请先运行：cargo build --release -p keyseal-win-provider"
}

$installDir = Join-Path $env:ProgramFiles "Keyseal"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$installed = Join-Path $installDir "keyseal-win-provider.dll"
Copy-Item -LiteralPath $source -Destination $installed -Force

# COM in-proc server registration
$clsidKey = "HKLM:\SOFTWARE\Classes\CLSID\{$clsid}"
New-Item -Path $clsidKey -Force | Out-Null
Set-Item -Path $clsidKey -Value "Keyseal Credential Provider"
$inprocKey = Join-Path $clsidKey "InprocServer32"
New-Item -Path $inprocKey -Force | Out-Null
Set-Item -Path $inprocKey -Value $installed
Set-ItemProperty -Path $inprocKey -Name "ThreadingModel" -Value "Apartment"

# Credential Provider discovery entry
$providerKey = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{$clsid}"
New-Item -Path $providerKey -Force | Out-Null
Set-Item -Path $providerKey -Value "Keyseal"

Write-Host ""
Write-Host "Keyseal Credential Provider 已安装" -ForegroundColor Green
Write-Host "  CLSID : {$clsid}"
Write-Host "  DLL   : $installed"
Write-Host ""
Write-Host "验证方式："
Write-Host "  1. 先打开 Keyseal 桌面端创建保险库并保存至少一个密码条目"
Write-Host "  2. 运行: cargo run --release -p keyseal-cred-demo"
Write-Host "  3. 在凭据窗口中选择 Keyseal 磁贴 -> 输入主密码 -> 解锁并读取保险库"
Write-Host "  4. 选择登录项并点击“使用凭据”，演示程序会打印返回的用户名和密码"
Write-Host ""
Write-Host "注意：该提供程序仅支持 Credential UI；不会出现在 Windows 登录/锁屏界面。"
