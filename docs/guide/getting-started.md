# 项目介绍

Keyseal（钥印）是一个用 **Rust + egui** 编写的本地密码管理器，交互参考 Apple「密码」App：

- 本地加密保险库，不包含云同步；更新检测仅按需请求 GitHub Releases API（见 [软件更新](/guide/updates)）；
- 管理普通密码、TOTP 验证码与恢复码、Passkey 通行密钥、安全笔记；
- 内置密码生成器；
- 通过 **Manifest V3 浏览器扩展 + Rust Native Messaging 本机桥接**，在 Chrome / Edge / Brave / Chromium 中自动填充密码、TOTP 验证码和 Passkey；
- 桌面端面向 Windows、macOS、Linux；浏览器自动填充支持 Windows（Chrome / Edge / Chromium）与 macOS（Chrome / Edge / Brave / Chromium）。

> 当前版本：`0.1.0-alpha.1`（发布时以 Git tag 注入版本号）。仓库为私有仓库：<https://github.com/vincent-clan/keyseal>。

## 功能一览

| 模块 | 已实现能力 |
| --- | --- |
| 普通密码 | 新建、编辑、删除、收藏；标题、网站、用户名、密码、备注；显示/隐藏密码；一键复制；按标题、用户名、网址、备注等搜索；分类筛选 |
| TOTP 验证码 | 从 PNG / JPEG / WebP / BMP / GIF 二维码图片识别；从剪贴板截图识别；粘贴 `otpauth://` 链接；手动输入 Base32；SHA1 / SHA256 / SHA512；6 / 7 / 8 位；15 / 30 / 60 / 120 秒周期；实时验证码与倒计时 |
| 恢复码 | 保存网站提供的恢复码；生成 10 个离线备用恢复码；显示/隐藏、逐条复制、复制全部 |
| Passkey | 生成真实 ES256（P-256）WebAuthn 凭据；保存 credential ID、user handle、COSE 公钥、签名计数器、发现/备份属性；编辑、导出 `.passkey.json`、导入校验；浏览器 WebAuthn 注册与登录 |
| 保险库文件 | 设置中导出完整加密 `.keyseal` 文件；在另一台电脑的解锁界面「导入保险库…」，输入相同主密码即可直接使用 |
| 软件更新 | 设置中可选「稳定版 / 测试版」通道并从 GitHub Releases 检查新版本（私有仓库可配 `KEYSEAL_GITHUB_TOKEN`）；不自动下载或安装 |
| 界面语言 | 设置中可在简体中文与 English 之间切换，浏览器扩展跟随浏览器语言 |
| 安全笔记 | 纯文本加密笔记，支持收藏、搜索、编辑与删除 |
| 密码生成器 | 长度 8–64（核心库支持 8–128）；小写、大写、数字、符号可组合；保证每个启用类别至少出现一个字符；随机打乱顺序 |
| 浏览器自动填充 | 密码填充；TOTP 实时验证码、弹窗按钮、页面 OTP 浮标与分格输入；Passkey 注册/登录弹窗；`rpId` 校验与 closed shadow root |
| Windows Credential Provider | 仅 Windows：在 Credential UI（`CredUIPromptForWindowsCredentials`）中提供 Keyseal 磁贴；不注册登录/锁屏磁贴 |

## 支持矩阵

| 平台 | 桌面端 | 浏览器自动填充 | 系统凭据提供程序 |
| --- | --- | --- | --- |
| Windows | 支持 | Chrome / Edge / Chromium | Credential Provider（仅 Credential UI） |
| macOS | 支持（Apple Silicon 已验证） | Chrome / Edge / Brave / Chromium | 不提供 |
| Linux | 支持构建与桌面端运行；浏览器自动填充未提供安装脚本 | 暂未提供 | 不提供 |

浏览器自动填充依赖 Chrome / Edge 的 Manifest V3 `nativeMessaging` 与 `world: "MAIN"` 内容脚本；Firefox 暂不支持。

## 项目组成

```text
keyseal/
├── crates/
│   ├── keyseal-core/          # 与 UI 无关的保险库、加密、TOTP、Passkey、二维码、生成器
│   ├── keyseal-desktop/       # egui / eframe 桌面客户端（二进制名：keyseal）
│   ├── keyseal-native-host/   # Chrome / Edge Native Messaging 本机桥接
│   ├── keyseal-win-provider/  # Windows Credential Provider（仅 Windows 编译有效）
│   └── keyseal-cred-demo/     # Windows Credential UI 验收小程序
├── browser-extension/         # Manifest V3 扩展：弹窗、内容脚本、WebAuthn 接管
├── packaging/windows/         # Windows native host 与 Credential Provider 安装/卸载脚本
├── packaging/macos/           # macOS native host 安装/卸载脚本（Chrome / Edge / Chromium / Brave）与验收页
└── docs/                      # 本文档站（VitePress）
```

## 选择你的阅读路径

### 只是想使用桌面端

1. [安装与构建](/guide/installation)
2. [首次启动与界面导览](/guide/first-run)
3. [密码管理](/guide/passwords)、[TOTP 验证码](/guide/totp)、[Passkey](/guide/passkeys)

### 想启用浏览器自动填充

1. 先完成桌面端构建并创建保险库；
2. 阅读 [扩展与本机桥接安装](/guide/browser-extension)：按平台安装 `keyseal-native-host`，并在 Chrome / Edge 加载 `browser-extension`；
3. 分别查看 [密码自动填充](/guide/password-autofill)、[TOTP 自动填充](/guide/totp-autofill)、[Passkey 自动填充](/guide/passkey-autofill)。

### 想了解安全边界或验收

- [安全模型与隐私](/guide/security)
- [平台与浏览器支持](/guide/platform-support)
- [验收清单](/guide/acceptance)
- [常见问题与排错](/guide/troubleshooting)

### 想参与开发

- [架构与代码结构](/dev/architecture)
- [Native Host 协议](/dev/native-host-protocol)
- [构建与测试](/dev/testing)
- [路线图与移动端扩展](/dev/roadmap)
