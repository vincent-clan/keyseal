#Requires -Version 5.1
<#
.SYNOPSIS
  Removes the Keyseal native messaging host registration. The vault is untouched.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$browserRoots = @(
    "Software\Google\Chrome\NativeMessagingHosts\com.keyseal.native",
    "Software\Microsoft\Edge\NativeMessagingHosts\com.keyseal.native",
    "Software\Chromium\NativeMessagingHosts\com.keyseal.native"
)
foreach ($subKey in $browserRoots) {
    $regPath = "HKCU:\$subKey"
    if (Test-Path -LiteralPath $regPath) {
        Remove-Item -LiteralPath $regPath -Recurse -Force
    }
}

$installRoot = Join-Path $env:LOCALAPPDATA "Keyseal"
$hostDir = Join-Path $installRoot "native-host"
$installedBinary = Join-Path $installRoot "bin\keyseal-native-host.exe"
if (Test-Path -LiteralPath $hostDir) {
    Remove-Item -LiteralPath $hostDir -Recurse -Force
}
if (Test-Path -LiteralPath $installedBinary) {
    Remove-Item -LiteralPath $installedBinary -Force
}

Write-Host "Keyseal 本地桥接注册已移除（保险库文件未受影响）。" -ForegroundColor Green
Write-Host "请在 chrome://extensions 或 edge://extensions 中手动移除 Keyseal 扩展。"
