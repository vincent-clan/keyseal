# 平台与浏览器支持

## 总览

| 平台 | 桌面端 | 浏览器扩展 + 本机桥接 | Windows Credential Provider |
| --- | --- | --- | --- |
| Windows 10/11 | 支持 | Chrome / Edge / Chromium | 支持（Credential UI，需管理员注册） |
| macOS | 支持（Universal 二进制：Apple Silicon + Intel；Apple Silicon 已验证） | Chrome / Edge / Brave / Chromium | 不提供 |
| Linux | 支持构建与运行 | 暂未提供安装脚本 | 不提供 |
| iOS / Android | 未实现 | — | — |

## Windows

- 桌面端：`cargo build --release -p keyseal-desktop` → `target\release\keyseal.exe`；
- 浏览器桥接：`packaging\windows\install-native-host.ps1`，无需管理员权限；
- 注册 Chrome / Edge / Chromium 的 Native Messaging 注册表项；
- 系统凭据：可选安装 `keyseal-win-provider.dll` 到 Windows Credential UI；
- 构建需要 MSVC Build Tools。

## macOS

- 桌面端：`cargo build --release -p keyseal-desktop` → `target/release/keyseal`；
- CI 发布的 macOS 压缩包为 Universal 二进制，`keyseal` 与 `keyseal-native-host` 同时包含 arm64 和 x86_64 架构，Apple Silicon 与 Intel Mac 均可直接运行；
- 已在 macOS arm64 上完成端到端验证，包括保险库创建、TOTP、Passkey、剪贴板、导出对话框与原生文件对话框；
- 浏览器桥接：`./packaging/macos/install-native-host.sh`，向 Google Chrome、Microsoft Edge、Chromium、Brave 各自的用户级 `NativeMessagingHosts` 目录写入 `com.keyseal.native.json`；
- 已在 macOS arm64 上用 Edge 159 与 Brave 1.101 完成浏览器端到端验证（密码填充、TOTP 浮标、Passkey 注册/登录、伪造 `rpId` 拒绝、弹窗填充）；Chrome 使用 Chrome for Testing 159 验证；
- macOS 应用数据保护可能拒绝从终端创建尚未启动过的浏览器顶层 `Application Support` 目录。请先启动一次目标浏览器（Edge / Brave 等）再运行安装脚本；脚本会单独跳过未就绪的浏览器并提示，可稍后重跑补写；
- macOS 不提供类似 Windows CredUI 的第三方凭据提供程序接口，因此没有系统级 Credential Provider；Passkey 仍通过浏览器扩展接管网页 WebAuthn；
- Intel Mac 的 x86_64 slice 由 CI 交叉编译并合入 Universal 二进制，但尚未在实体 Intel Mac 上实机验收；Apple Silicon 已验证。

## Linux

- 桌面端可构建运行，需要安装 X11 / Wayland、xkbcommon、GTK3 等开发库：
  ```bash
  sudo apt-get install -y build-essential pkg-config libxkbcommon-dev \
    libwayland-dev libx11-dev libxcb1-dev libxrandr-dev libxi-dev \
    libxcursor-dev libgtk-3-dev libudev-dev
  ```
- 数据目录：`$XDG_DATA_HOME/keyseal/vault.keyseal`，未设置时为 `~/.local/share/keyseal/vault.keyseal`；
- 尚未提供 Linux 浏览器 native host 安装脚本；如需手动安装，可参考 macOS 的 manifest 结构，将 manifest 放入 Chromium 用户 NativeMessagingHosts 目录，并确保 `keyseal-native-host` 可执行；
- Windows Credential Provider 与 macOS/Windows 系统级 Passkey Provider 不适用或未实现。

## 浏览器支持

| 浏览器 | Windows | macOS | 说明 |
| --- | --- | --- | --- |
| Google Chrome | 支持 | 支持 | Windows 写 HKCU 注册表，macOS 写 Chrome `NativeMessagingHosts` |
| Microsoft Edge | 支持 | 支持（已端到端验证） | macOS 需先启动一次 Edge 再运行安装脚本 |
| Chromium | 支持 | 支持 | 同一 manifest 布局；本机未安装 Chromium，未做浏览器实测（未启动过的浏览器会被安装脚本跳过） |
| Brave | 未提供脚本 | 支持（已端到端验证） | macOS 需先启动一次 Brave；Windows 脚本尚未注册 Brave |
| Firefox | 不支持 | 不支持 | 依赖 Chrome Manifest V3 的 `nativeMessaging` 与 `world: "MAIN"` |

> Chrome 137+ 正式版忽略命令行 `--load-extension`。验收请在 `chrome://extensions` 手动开启开发者模式并「加载已解压的扩展程序」。自动化测试可使用 Chrome for Testing。

## 移动端（未来）

当前没有 iOS / Android 客户端。`keyseal-core` 与 UI 解耦，已包含跨平台数据模型、加密、TOTP、Passkey、二维码等核心逻辑，为后续移动端复用留有空间。可能的方向见 [路线图与移动端扩展](/dev/roadmap)。
