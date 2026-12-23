#Requires -Version 5.1
<#
.SYNOPSIS
  Installs the Keyseal native messaging host for Chrome, Edge and Chromium.
.DESCRIPTION
  No administrator rights are required: files go under %LOCALAPPDATA%\Keyseal
  and native-host manifests are registered under HKCU. The extension itself
  must still be loaded unpacked from chrome://extensions or edge://extensions.
#>
[CmdletBinding()]
param(
    [ValidateSet("debug", "release")]
    [string]$Configuration = "release"
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$binary = Join-Path $repoRoot "target\$Configuration\keyseal-native-host.exe"
if (-not (Test-Path -LiteralPath $binary)) {
    throw "找不到 $binary。请先运行：cargo build --release -p keyseal-native-host"
}

$extensionManifest = Join-Path $repoRoot "browser-extension\manifest.json"
if (-not (Test-Path -LiteralPath $extensionManifest)) {
    throw "找不到扩展清单：$extensionManifest"
}

$manifestObject = Get-Content -LiteralPath $extensionManifest -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not $manifestObject.key) {
    throw "browser-extension/manifest.json 缺少固定扩展公钥 key，无法计算扩展 ID。"
}

$keyBytes = [Convert]::FromBase64String([string]$manifestObject.key)
$sha256 = [System.Security.Cryptography.SHA256]::Create()
$hash = $sha256.ComputeHash($keyBytes)
$alphabet = "abcdefghijklmnop"
$extensionId = -join (
    $hash[0..15] | ForEach-Object {
        $alphabet[($_ -shr 4) -band 15] + $alphabet[$_ -band 15]
    }
)

$installRoot = Join-Path $env:LOCALAPPDATA "Keyseal"
$binDir = Join-Path $installRoot "bin"
$hostDir = Join-Path $installRoot "native-host"
New-Item -ItemType Directory -Force -Path $binDir, $hostDir | Out-Null

$installedBinary = Join-Path $binDir "keyseal-native-host.exe"
Copy-Item -LiteralPath $binary -Destination $installedBinary -Force

$hostManifestPath = Join-Path $hostDir "com.keyseal.native.json"
$hostManifest = [ordered]@{
    name            = "com.keyseal.native"
    description     = "Keyseal local password vault bridge"
    path            = $installedBinary
    type            = "stdio"
    allowed_origins = @("chrome-extension://$extensionId/")
}
$json = $hostManifest | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText(
    $hostManifestPath,
    $json,
    [System.Text.UTF8Encoding]::new($false)
)

$browserRoots = @(
    "Software\Google\Chrome\NativeMessagingHosts\com.keyseal.native",
    "Software\Microsoft\Edge\NativeMessagingHosts\com.keyseal.native",
    "Software\Chromium\NativeMessagingHosts\com.keyseal.native"
)
foreach ($subKey in $browserRoots) {
    $regPath = "HKCU:\$subKey"
    New-Item -Path $regPath -Force | Out-Null
    Set-Item -Path $regPath -Value $hostManifestPath
}

Write-Host ""
Write-Host "Keyseal 本地桥接已安装" -ForegroundColor Green
Write-Host "  扩展 ID : $extensionId"
Write-Host "  主机程序: $installedBinary"
Write-Host "  主机清单: $hostManifestPath"
Write-Host ""
Write-Host "下一步："
Write-Host "  1. 打开 chrome://extensions 或 edge://extensions"
Write-Host "  2. 开启开发者模式 -> 加载已解压的扩展程序"
Write-Host "  3. 选择目录: $(Join-Path $repoRoot 'browser-extension')"
Write-Host "  4. 先打开 Keyseal 桌面端创建保险库，再点击浏览器工具栏的 Keyseal 图标填充"
