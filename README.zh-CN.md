# Keyseal（钥印）

[English](README.md) | 简体中文

> [!WARNING]
> 开发中

用 Rust + egui 实现的跨平台本地密码管理器，交互参考 Apple「密码」App：三栏布局、本地加密保险库、密码生成器、TOTP 验证码与恢复码、Passkey 通行密钥、安全笔记，并已对接 **浏览器自动填充**：Manifest V3 扩展（Chrome / Edge / Brave / Chromium）+ 本机原生消息桥接，覆盖密码、TOTP 验证码与 Passkey/WebAuthn。Windows 支持 Chrome / Edge / Chromium，另有 Windows Credential UI 的 Credential Provider；macOS 支持 Chrome / Edge / Brave / Chromium（Chrome、Edge、Brave 已端到端验证，Chromium 使用相同 manifest 布局）。

> 当前版本：`0.1.0-alpha.1`（桌面端 Windows / macOS / Linux；浏览器自动填充支持 Windows（Chrome / Edge / Chromium）与 macOS（Chrome / Edge / Brave / Chromium）；Windows 额外提供 Credential Provider）。仓库为私有：<https://github.com/vincent-clan/keyseal>
>
> 完整文档站（VitePress）：见 `docs/`。使用 Bun 本地启动：`cd docs && bun install && bun run docs:dev`。

| 解锁界面 | 主界面（密码、TOTP、Passkey、安全笔记） |
| --- | --- |
| ![解锁](docs/screenshots/lock-dark.png) | ![主界面](docs/screenshots/main-dark.png) |

浏览器自动填充（Windows：Chrome / Edge / Chromium；macOS：Chrome / Edge / Brave / Chromium + 本机桥接）：密码填充、TOTP 实时验证码与网页 Passkey 弹窗。

| 扩展弹出面板（密码 + 实时 TOTP） | 网页 Passkey 选择弹窗 |
| --- | --- |
| ![浏览器自动填充](docs/screenshots/browser-autofill.png) | ![Passkey 弹窗](docs/screenshots/passkey-overlay.png) |

## 功能

### 普通密码
- 新建、编辑、删除、收藏密码条目：名称、网站、用户名、密码、备注。
- 内置密码生成器（长度 8–64，字符类型可组合），侧边栏也可独立打开。
- 密码默认以圆点遮蔽，可临时显示；一键复制密码 / 用户名 / 网站。
- 搜索（标题、用户名、网址、备注、签发方、账号、Passkey 依赖方等）与分类筛选。

### 双重验证（TOTP）与恢复码
- 二维码图片（PNG / JPEG / WebP / BMP / GIF）解码 `otpauth://totp/...`；也支持剪贴板截图和手动粘贴链接/Base32 密钥。
- SHA1 / SHA256 / SHA512，6 / 7 / 8 位，15 / 30 / 60 / 120 秒周期；详情与列表实时显示验证码及倒计时。
- 恢复码：粘贴网站恢复码或生成 10 个离线备用码，支持显示/隐藏、逐条复制、复制全部。
- 可展示条目二维码供迁移到手机验证器。

### Passkey 通行密钥
- 生成真实 ES256（P-256）WebAuthn 凭据：随机私钥、credential ID、user handle、COSE 公钥、签名计数器、发现/备份属性。
- 支持编辑元数据、导出 `.passkey.json`、导入校验（格式版本、私钥与 COSE 公钥一致性、重复凭据 ID）。
- 核心库提供注册构造（`registration_attestation`：`none` 证明、authData、SPKI 公钥）与断言签名（`sign_assertion`）。
- **浏览器 WebAuthn 接管**：扩展在网页调用 `navigator.credentials.create/get` 时弹出 Keyseal 授权窗口，完成 Passkey 注册（写入当前保险库）与登录断言（签名计数持久化），并支持「使用系统通行密钥」回退。详见下文「密码填充 → Passkey 自动填充」。
- **范围说明**：尚未注册为 Windows/macOS 系统 Passkey Provider；移动端原生 Passkey Provider 尚未实现。

### 密码填充（Windows / macOS）

浏览器没有统一的“密码填充 Provider”接口。真正能填充网页登录表单的机制是 **浏览器扩展 + 本机原生消息桥接**；Windows 与 macOS 共用同一个扩展和同一套 `com.keyseal.native` 本机协议。Windows 还额外提供系统登录/凭据提示用的 **Credential Provider**（仅 Windows）；macOS 不提供系统 Credential Provider，仅使用浏览器扩展 + 本机桥接。

#### 1. 浏览器自动填充（Windows：Chrome / Edge / Chromium；macOS：Chrome / Edge / Brave 已端到端验证；Chromium 使用相同 manifest 布局）
扩展：`browser-extension/`（Manifest V3，固定扩展 ID `iomnddeakpgnkboildmogmldncidocfj`）；本机桥接：`keyseal-native-host` / `keyseal-native-host.exe`（Rust，通过 Chrome Native Messaging 的 stdin/stdout 长度前缀 JSON 通信）。

**能力总览**

| 能力 | 触发方式 | 行为 |
| --- | --- | --- |
| 密码填充 | 点击工具栏 Keyseal 图标 →「填充」 | 按当前标签页域名匹配条目；填入用户名和密码；触发 `input`/`change` 事件 |
| TOTP 验证码 | 弹窗每项实时显示 6/7/8 位验证码与倒计时；点「验证码」只填验证码；页面 OTP 输入框聚焦后出现右下角「填充验证码」浮标 | 支持单个 OTP 输入框（`autocomplete="one-time-code"` 等）与 4–8 个单字符分格输入框；点击「填充」时若页面已有 OTP 框，会同时填入密码和验证码 |
| Passkey 注册/登录 | 网页调用 WebAuthn（`navigator.credentials.create/get`）时自动弹出 Keyseal 窗口 | 锁定态先输入主密码解锁；注册时生成 ES256 Passkey 并保存到保险库；登录时按 `rpId`/`allowCredentials` 筛选已保存 Passkey，选择后完成签名；可回退到系统通行密钥 |

**使用方式：密码自动填充**
1. 打开目标登录页，点击浏览器工具栏的 Keyseal 图标；
2. 输入主密码解锁（解锁会话保持到关闭浏览器、重新加载扩展或手动锁定）；
3. 弹窗自动按当前域名匹配登录项，也可在搜索框搜索整个保险库；
4. 点击条目的「填充」→ 用户名、密码写入当前页面顶层表单；若该条目配置了 TOTP 且页面有验证码输入框，会一并填入当前验证码。

**使用方式：TOTP 自动填充**
1. 确保条目在桌面端已添加验证码（扫码或手动粘贴 `otpauth://` / Base32 密钥）并填写网站地址；
2. 打开该网站，点击 Keyseal 图标解锁：
   - 条目行会直接显示当前验证码与剩余秒数（到期自动刷新）；
   - 点「验证码」只填充验证码输入框；点「填充」则密码 + 页面验证码一起填。
3. 独立的两步验证页面：聚焦验证码输入框后，页面右下角出现 `Keyseal 验证码 / 填充验证码` 浮标，点击即填入当前验证码（无需打开弹窗）。浮标仅在保险库已解锁且当前域名匹配到带 TOTP 的条目时显示。
4. 分格验证码（如 6 个单字符输入框）会自动逐格填入。

**使用方式：Passkey 自动填充**
1. 打开支持 Passkey 的网站，点击「注册通行密钥」/「使用通行密钥登录」按钮（或网站自动发起 WebAuthn 请求）；
2. 页面弹出 Keyseal 窗口：
   - 若保险库未解锁：先输入主密码，按 Enter 或点「解锁」；
   - **注册**：核对网站与账号后点击「创建通行密钥」→ Passkey 保存到保险库的「通行密钥」分类；
   - **登录**：在列表中选择已保存的通行密钥（默认第一条）→ 点击「使用所选通行密钥」；
   - 点「使用系统通行密钥」可回退让浏览器自带认证器处理；点「取消」或按 Esc 返回 `NotAllowedError`。
3. 注册/登录完成时，网页拿到标准 WebAuthn 结果对象（`PublicKeyCredential`、`clientDataJSON`、`attestationObject`、`signature`、`authenticatorData`、`userHandle`、SPKI 公钥等），可用于真实网站验证。

**工作方式与安全边界**
- `page.js` 在页面主世界 `document_start` 阶段拦截 `navigator.credentials.create/get`，只把 WebAuthn 参数序列化后通过 `postMessage` 交给隔离世界的 `bridge.js`；`bridge.js` 使用 closed shadow root 的弹窗收主密码与用户确认，页面脚本无法读取主密码输入。
- 扩展会校验 `rpId` 必须是当前页面域名或其后缀（`sub.example.com` 可用 `example.com`，`evil-example.com` 不行），后台还会用 `sender.url` 再校验一次；内容脚本只能调用白名单方法（解锁、Passkey 列表/创建/断言、TOTP 查询），无法读取保险库搜索/密码接口。
- 仅当用户明确点击「填充」/「验证码」/浮标时才按条目 ID 或域名读取对应密码/验证码；弹窗与浮标本身不展示密码。
- Passkey 签名计数与 `last_used_at` 会写回加密保险库；桌面端修改保险库后桥接检测文件 mtime 并重新解密，主密码变更会要求重新解锁。
- 站点匹配：`github.com` 与 `login.github.com` 互相匹配；拒绝 `evilgithub.com`、`github.com.evil.test` 等边界绕过。
- 权限：`nativeMessaging`、`scripting`，以及 `http://*/*`、`https://*/*` 主机权限；内容脚本只在 http/https 顶层页面运行（`page.js` 主世界拦截 WebAuthn、`bridge.js` 隔离世界弹窗、`content.js` 隔离世界填充与 TOTP 浮标）。

**安装步骤（Windows，无需管理员）**

```powershell
cd C:\Users\mermingren\Documents\keyseal
cargo build --release -p keyseal-native-host
powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1
```

然后在目标浏览器打开扩展管理页（Chrome / Chromium：`chrome://extensions`；Edge：`edge://extensions`；Brave：`brave://extensions`）：
1. 打开「开发者模式」；
2. 点「加载已解压的扩展程序」，选择 `browser-extension` 目录；
3. 先运行桌面端 `keyseal` 创建保险库并保存至少一个密码条目（网站地址要填写，如 `https://github.com`）；如需 TOTP，在该条目添加验证码；Passkey 可直接在网页注册时保存，也可在桌面端预先创建；
4. 打开目标登录页，按上文分别验证密码、TOTP、Passkey 流程。更新扩展文件后，请在扩展管理页点击「重新加载」，并刷新目标页面（`page.js`/`bridge.js` 在文档开始时注入）。

卸载桥接：`powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-native-host.ps1`，再在扩展管理页移除扩展。

**安装步骤（macOS，无需管理员）**

```bash
cd ~/keyseal
cargo build --release -p keyseal-native-host
./packaging/macos/install-native-host.sh
```

脚本会把可执行文件安装到 `~/Library/Application Support/Keyseal/bin/keyseal-native-host`（`chmod +x`），并按 `browser-extension/manifest.json` 中的 `key` 计算固定扩展 ID（与 Windows 脚本相同算法），为每个浏览器写入 Native Messaging manifest（`name: "com.keyseal.native"`、`type: "stdio"`、`allowed_origins: ["chrome-extension://iomnddeakpgnkboildmogmldncidocfj/"]`、`path` 指向已安装的二进制）。某个浏览器的数据目录尚未就绪时，脚本会单独跳过并给出提示，不影响其他浏览器：

- Google Chrome：`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.keyseal.native.json`
- Microsoft Edge：`~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/com.keyseal.native.json`
- Chromium：`~/Library/Application Support/Chromium/NativeMessagingHosts/com.keyseal.native.json`
- Brave：`~/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts/com.keyseal.native.json`

可选参数：`--configuration debug` 使用 `target/debug/keyseal-native-host`（默认 `release`）；环境变量 `KEYSEAL_NATIVE_HOST_BIN=/path/to/keyseal-native-host` 可直接指定二进制。

> macOS 注意事项：
> - macOS 支持的浏览器：**Google Chrome、Microsoft Edge、Chromium、Brave**（macOS arm64 已用 Edge 159、Brave 1.101 端到端验证；Chrome 已用 Chrome for Testing 159 及相同 manifest 内容验证；Chromium 使用相同布局，本机未安装 Chromium 做浏览器实测）。Windows 保持 Chrome / Edge / Chromium 支持；Linux 目前尚未提供安装脚本。
> - 请在系统「终端」中运行安装脚本。若某个浏览器从未启动过，macOS「应用数据保护」可能拒绝从终端创建它的顶层 `~/Library/Application Support/<浏览器>` 目录；请先启动一次该浏览器（打开窗口后退出），让浏览器自行创建数据目录，再运行安装脚本即可写入 manifest。仍无法写入的浏览器会被单独跳过并提示，首次启动后重新运行脚本即可补写。
> - 安装脚本只写入 native host 二进制与各浏览器 manifest，不会修改 `~/Documents/Keyseal/vault.keyseal`。
> - 扩展加载方式：打开目标浏览器的扩展管理页（Chrome / Chromium：`chrome://extensions`；Edge：`edge://extensions`；Brave：`brave://extensions`）→ 开启「开发者模式」→「加载已解压的扩展程序」→ 选择仓库的 `browser-extension` 目录。确认扩展 ID 为 `iomnddeakpgnkboildmogmldncidocfj`。
> - Chrome / Edge 137+ 正式版已忽略命令行 `--load-extension`；验收请用扩展管理页手动「加载已解压的扩展程序」（自动化端到端测试使用 Chrome for Testing 159、Edge 159、Brave 1.101 的隔离 profile，通过 `--load-extension` 与覆盖开关完成）。

卸载 macOS 桥接：`./packaging/macos/uninstall-native-host.sh`。脚本移除以上四个浏览器 manifest 与 `~/Library/Application Support/Keyseal/bin/keyseal-native-host`（`bin` 为空时一并删除），不会删除保险库或浏览器扩展；随后在扩展管理页手动移除扩展。

**当前限制**
- 仅处理顶层页面；暂不处理 iframe 内登录表单或跨域 iframe 中的 WebAuthn 请求。
- 暂不支持 Firefox（依赖 Chrome/Edge Manifest V3 `nativeMessaging` 与 `world: "MAIN"` 内容脚本）。
- 浏览器安装脚本覆盖：Windows 覆盖 Chrome / Edge / Chromium（Windows 脚本尚未注册 Brave）；macOS 覆盖 Chrome / Edge / Brave / Chromium；Linux 目前尚未提供 native host 安装脚本。
- Passkey 仅支持 ES256（alg `-7`）；网页的 `pubKeyCredParams` 不含 `-7` 时返回 `NotSupportedError`。
- `mediation: "conditional"` 的被动 Passkey 自动填充暂不接管，直接交回浏览器；仅处理显式 `create/get` 调用。
- 不支持 WebAuthn 扩展（PRF、largeBlob 等）；`userVerification` 在用户解锁/点击确认后按已验证处理。
- 保险库未解锁时右下角不会出现 TOTP 浮标；需要先通过工具栏弹窗或 Passkey 弹窗解锁。
- 重新加载扩展、关闭浏览器或扩展 service worker 重启后，本地桥接进程会话结束，需要重新输入主密码。

#### 2. Windows Credential Provider（Credential UI，需管理员注册）
- 实现：`crates/keyseal-win-provider`（COM in-proc DLL，`keyseal_win_provider.dll`）。
- 仅支持 `CPUS_CREDUI`（应用调用 `CredUIPromptForWindowsCredentials` 时出现的凭据窗口）；**不注册 Windows 登录/锁屏磁贴**，避免影响系统登录。
- 磁贴字段：筛选、主密码、命令链接「解锁并读取保险库」、登录项下拉框、用户名、密码、状态。
- 选中条目后使用 Windows `CredPackAuthenticationBufferW` 序列化凭据，由 Credential UI 交给调用方。
- 注册（管理员 PowerShell）：

```powershell
cargo build --release -p keyseal-win-provider
powershell -ExecutionPolicy Bypass -File packaging\windows\install-credential-provider.ps1
```

验证（普通 PowerShell 即可）：

```powershell
cargo run --release -p keyseal-cred-demo
```

在凭据窗口中选择 Keyseal 磁贴 → 输入主密码 → 点击「解锁并读取保险库」→ 选择登录项 → 点击「使用凭据」；测试程序会打印返回的用户名和密码。
- **验证说明**：本机当前会话不是管理员，无法注册 HKLM Provider、因此未能实际打开系统 CredUI 窗口做视觉验收；已通过真实 DLL 加载测试验证 `DllGetClassObject`、字段、解锁、错误密码、下拉选择、`GetSerialization` 以及 `CredUnPackAuthenticationBufferW` 解包得到正确用户名/密码。管理员注册脚本已提供；若系统 CredUI 不显示磁贴，请先在管理员 PowerShell 运行安装脚本并重启目标应用。
- 卸载：`packaging\windows\uninstall-credential-provider.ps1`（管理员）。
- 该 Provider 不处理 Windows 登录/锁屏/改密场景，也不用于浏览器网页表单。

### 保险库与安全
- 主密码通过 **Argon2id**（19 MiB、2 轮、1 并行度、16 字节随机盐）派生 256 位密钥；数据使用 **XChaCha20-Poly1305** 加密（24 字节随机 nonce）。
- 原子写入（临时文件 + `sync_all` + 替换），Unix 上权限 `0600`；错误主密码或密文篡改统一失败。
- 派生密钥使用 `Zeroizing`；锁定/退出清零；剪贴板自动清除（仅当内容仍是本次复制值）；闲置自动锁定。
- 不包含云同步、遥测或后台联网；浏览器扩展只与 `com.keyseal.native` 本机进程通信。唯一的可选网络请求是「设置 → 软件更新 → 检查更新」访问 GitHub Releases API，不上传保险库或主密码。
- 修改了应用名与标识：数据目录、环境变量、保险库扩展名统一为 Keyseal（旧 `Passwords` 数据不自动迁移）。
- 无边框自定义标题栏，带最小化、放大/还原、关闭三个按钮；拖动标题栏移动窗口，双击标题栏切换最大化。
- 系统托盘常驻：点击关闭按钮只是隐藏到托盘，应用继续在后台运行；托盘菜单可「显示主窗口」「锁定保险库」「退出 Keyseal」（Windows/Linux 左键恢复窗口、右键菜单；macOS 使用 Menu Bar 单色模板图标，可通过托盘菜单、Dock 栏「退出」或 ⌘Q 彻底退出；Linux Wayland 因协议限制关闭即退出）。窗口隐藏期间自动锁定与剪贴板定时清除继续生效。

### 软件更新
- 内置基于 GitHub Releases 的版本更新检测，不需要独立更新服务器，不会自动下载或安装。
- **稳定版**通道（默认）只接收纯版本号 tag（如 `v0.2.0`）；**测试版**通道还会接收 tag 含 `alpha` / `beta` 的预发布版本（草稿发布始终忽略）。
- 在「设置 → 软件更新」选择通道并点击「检查更新」；界面会显示新版本号、发布名称、发布时间、Release Notes 摘要与 GitHub Release 页面链接。
- 仓库目前为私有，启动前需设置环境变量 `KEYSEAL_GITHUB_TOKEN`（具有 `Contents: Read` 权限）；Token 只从环境读取，不写入保险库或 `config.json`。仓库公开后无需 Token。
- 版本比较遵循语义化版本优先级，单元测试位于 `crates/keyseal-desktop/src/update.rs`。

### 界面语言
- 「设置 → 外观 → 语言」可在简体中文与 English 之间切换，保存到 `config.json`（`language` 字段）；浏览器扩展跟随浏览器界面语言（`_locales/en`、`_locales/zh_CN`）。英文 README 的截图均为英文界面。

### 剪贴板二维码的典型用法
1. 截图包含二维码的区域；
2. 打开「添加验证码」→「从剪贴板识别」；
3. 核对签发方、账号、位数和周期后保存，恢复码可直接粘贴。

## 快速开始

环境要求：Rust **1.95+**（eframe 0.38 MSRV）与 Cargo。

```bash
cd keyseal

# 开发运行
cargo run -p keyseal-desktop

# 推荐：release 构建
cargo run --release -p keyseal-desktop
```

当前 Windows 上可直接运行已有的 release 二进制：

```powershell
.\target\release\keyseal.exe
```

macOS（arm64 已验证）：

```bash
cargo build --release -p keyseal-desktop
./target/release/keyseal
# 或：cargo run --release -p keyseal-desktop
```

首次启动会引导创建主密码，保险库默认保存在 `~/Documents/Keyseal/vault.keyseal`（权限 `0600`）。浏览器自动填充另需运行上文 `packaging/macos/install-native-host.sh` 并加载扩展。

Linux 额外需要桌面开发库（以 Debian/Ubuntu 为例）：

```bash
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libx11-dev libxcb1-dev libxrandr-dev libxi-dev libxcursor-dev libgtk-3-dev \
  libudev-dev
```

macOS 需要 Xcode Command Line Tools（本次在 macOS arm64 + Xcode 环境用 rustup 安装的 Rust 1.100.1 验证）；Windows 需要 MSVC Build Tools。

### 保险库位置

| 平台 | 默认路径 |
| --- | --- |
| Windows | `%USERPROFILE%\Documents\Keyseal\vault.keyseal` |
| macOS | `~/Documents/Keyseal/vault.keyseal` |
| Linux | `~/Documents/Keyseal/vault.keyseal` |

- 环境变量 `KEYSEAL_DATA_DIR` 覆盖数据目录（便携模式 / 验收隔离）。
- 也可在解锁界面点击「打开其他保险库…」或创建时「更改保存位置…」。
- 跨电脑迁移：旧电脑解锁后使用「设置 → 导出保险库文件…」，新电脑解锁界面点击「导入保险库…」选择该文件，输入相同主密码即可使用。
- 界面偏好保存在同目录 `config.json`（仅主题与上次保险库路径，不含秘密）。
- 主密码无法找回；请通过「设置 → 导出保险库文件」保留备份。

## 验收路径

1. **桌面端**：首次启动创建主密码（至少 8 字符）；新建密码条目，设置网站（如 `https://github.com`）、用户名、密码；验证生成器、复制、30 秒剪贴板清除、TOTP 二维码、Passkey 导出/导入、保险库文件导出/导入、设置主题、改主密码、重启持久化。
2. **浏览器自动填充（密码 / TOTP / Passkey）**：按上文安装 native host，在目标浏览器（Windows：Chrome / Edge / Chromium；macOS：Chrome / Edge / Brave / Chromium）加载 `browser-extension` 并刷新目标页面：
   - 密码：点击扩展图标 → 输入主密码 → 点击条目「填充」，确认用户名、密码写入登录表单；验证错误主密码提示、按域名匹配、全库搜索、手动锁定、重新解锁。
   - TOTP：条目需配置验证码与网站地址。确认弹窗实时显示验证码与倒计时，点「验证码」只填 OTP；点「填充」时密码与页面 OTP 一起填；在 OTP 输入框聚焦后确认右下角浮标出现，点击可填单个或 6 格分格验证码。
   - Passkey：在测试页/真实站点点击注册和登录；锁定态先输入主密码；注册后确认保险库新增「通行密钥」条目；登录时选择该 Passkey 并确认站点验证通过（可用浏览器或服务端验证签名）。测试中已用真实 WebAuthn 页面验证：`instanceof PublicKeyCredential`、attestation `fmt: "none"`、rpIdHash、SPKI 公钥、ES256 断言签名验签、userHandle、签名计数递增与弹窗选择。
3. **Windows Credential Provider（需管理员环境）**：运行安装脚本后用 `keyseal-cred-demo` 验证 Credential UI；非管理员环境可运行 `cargo test -p keyseal-win-provider` 验证 DLL COM 接口与序列化。

**macOS 验收步骤（本次交付已在 macOS arm64 实测通过）**

1. 桌面端：`cargo build --release -p keyseal-desktop && ./target/release/keyseal`（或 `cargo run --release -p keyseal-desktop`）。
   - 首次启动输入至少 8 位主密码创建保险库，确认 `~/Documents/Keyseal/vault.keyseal` 生成（权限 `0600`）；
   - 本机无外网登录站时，可先启动仓库自带的本地验收页：`python3 -m http.server 8123 --bind 127.0.0.1 --directory packaging/macos`，浏览器访问 `http://localhost:8123/acceptance-test.html`；
   - 新建密码条目（网站填 `http://localhost:8123`，或真实站点地址）、添加 TOTP（`otpauth://` 链接或二维码图片）与恢复码、新建 Passkey（网站标识填 `localhost`，或真实站点域名）、测试密码生成器与主题切换；
   - 点击「复制密码」确认剪贴板写入，等待设置中的 30 秒后确认剪贴板被清空；
   - 退出并重启应用，输入错误主密码应提示失败，正确主密码解锁后确认条目、TOTP 实时验证码与恢复码仍在；Passkey 在浏览器完成登录断言后签名计数器递增。
2. 浏览器桥接：
   ```bash
   cargo build --release -p keyseal-native-host
   ./packaging/macos/install-native-host.sh
   ```
   在目标浏览器打开扩展管理页（Chrome / Chromium：`chrome://extensions`；Edge：`edge://extensions`；Brave：`brave://extensions`）加载 `browser-extension`，确认扩展 ID 为 `iomnddeakpgnkboildmogmldncidocfj`。Edge / Brave 需先启动一次，使其 `Application Support` 数据目录存在，再运行安装脚本。
3. 浏览器自动填充：打开匹配网站（本地验收页 `http://localhost:8123/acceptance-test.html` 或真实站点），点击工具栏 Keyseal 图标：
   - 锁定态输入主密码解锁（错误主密码应有提示）；
   - 弹窗按当前域名显示条目与实时 TOTP 验证码；点「填充」确认用户名、密码与页面验证码输入框同时写入；点「验证码」应只填验证码；
   - 聚焦网页 OTP 输入框，确认右下角出现「填充验证码」浮标，点击可填入当前验证码；
   - 在支持 WebAuthn 的页面点击注册/登录：确认弹出 Passkey 授权窗口（closed shadow root），注册后保险库新增通行密钥，登录取到 `PublicKeyCredential` 且站点可验证签名；伪造 `rp.id`（如 `evil.example`）应返回 `SecurityError` 且不弹窗。
4. 卸载：`./packaging/macos/uninstall-native-host.sh`，确认 `Google/Chrome`、`Microsoft Edge`、`Chromium`、`BraveSoftware/Brave-Browser` 下的 `NativeMessagingHosts/com.keyseal.native.json` 与已安装二进制被移除、保险库仍存在。

自动化检查：

```bash
cargo test -p keyseal-core          # 26 个测试：Argon2/保险库往返/篡改检测/改密/RFC 6238/二维码/Passkey（含注册证明与 SPKI）/生成器
cargo test -p keyseal-native-host   # 7 个测试：URL 匹配 + 原生消息协议（解锁/搜索/读取/TOTP/Passkey 注册断言/锁定/热刷新）
cargo test -p keyseal-win-provider  # 3 个单元测试 + 1 个真实 DLL COM 集成测试（仅 Windows）
cargo check --workspace             # macOS arm64 / Windows 均应通过；Windows Credential Provider crate 在非 Windows 上为空库
cargo build -p keyseal-desktop -p keyseal-native-host
```

## 安全模型与限制

**能防护的**
- 设备上的保险库文件被复制或离线窃取时，没有主密码无法读出数据；密文或 KDF 参数被篡改会解密失败。
- 剪贴板中的密码/验证码/恢复码会在设定时间后清除（仅当未被其它内容替换）。
- 闲置自动锁定，锁定时清零派生密钥。
- 浏览器桥接进程随浏览器退出而销毁会话；弹出面板不显示密码，只在用户点击填充时按条目 ID 获取单个凭据；日志不记录主密码/密码。
- Passkey 弹窗位于 closed shadow root，页面脚本无法读取主密码输入；`rpId` 同时由内容脚本与后台按当前页面域名校验；内容脚本只能调用白名单方法；TOTP 验证码仅在用户点击后返回当前页面。
- Credential Provider 仅在 Credential UI 中提供磁贴，不触碰 Windows 登录/锁屏流程。

**本版本不包含**
- Windows 登录/锁屏的原生 Credential Provider 磁贴、Windows Hello/HPKE 解锁、系统 Passkey Provider（Windows WebAuthn plugin API、macOS AuthenticationServices、Android Credential Manager）。
- macOS 系统级 Credential Provider（macOS 不提供类似 Windows CredUI 的第三方提供程序接口）；macOS 上的浏览器自动填充仅通过 Chromium 内核浏览器扩展 + 本机桥接实现。
- 移动端 App、端到端同步/云备份、CSV / 1Password / Bitwarden 批量导入。
- 摄像头实时扫码（桌面端通过二维码图片或剪贴板截图识别）。
- 浏览器 iframe 内表单填充、跨域 iframe 的 WebAuthn 接管、Firefox 扩展、`mediation: "conditional"` 的被动 Passkey 填充。
- 针对本机恶意软件、键盘记录器、内存转储或已解锁会话攻击的防护。

**实现细节**
- 内存清零是“尽力而为”：Rust 字符串与 egui 控件缓冲可能产生临时副本，只有派生密钥、主密码和密码字段使用 `Zeroizing` 做确定性清零。
- 保险库信封以 JSON 明文保存 KDF 参数/盐/nonce；敏感数据全部在密文内。
- 浏览器扩展主机权限为 `http://*/*` 和 `https://*/*`；`page.js`（MAIN 世界）、`bridge.js` 与 `content.js`（ISOLATED 世界）只在 http/https 顶层页面运行。若你修改扩展源码/重新打包，请重新运行安装脚本或确保 native host manifest 的 `allowed_origins` 与新扩展 ID 一致。
- Windows Provider 的 COM 类为 `{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`；修改 CLSID 需同步 `packaging/windows/*credential-provider.ps1`。
- macOS native host 安装位置为 `~/Library/Application Support/Keyseal/bin/keyseal-native-host`；扩展 ID 由 `browser-extension/manifest.json` 的 `key` 计算（`packaging/macos/install-native-host.sh` 会自动计算并校验），修改扩展 `key` 时需重新运行安装脚本。

## 项目结构

```
keyseal/
├── Cargo.toml                            # Cargo workspace
├── .github/workflows/
│   ├── release-stable.yml                # vX.Y.Z tag → 正式 Release
│   └── release-prerelease.yml            # 含 alpha/beta 的 tag → Pre-release
├── assets/
│   ├── demo/totp-demo.png                # 公开测试二维码（勿用于真实账号）
│   ├── fonts/Geist-Medium.ttf + Geist-Bold.ttf + LXGWWenKai-Medium.ttf + JetBrainsMono-Medium.ttf + OFL-*.txt
│   └── icons/                            # 应用与 .keyseal 文件图标（ico / png / svg）
├── crates/
│   ├── keyseal-core/                     # 与 UI 无关的核心库（可被移动端复用）
│   │   ├── src/crypto.rs                 # Argon2id + XChaCha20-Poly1305 信封
│   │   ├── src/vault.rs                  # VaultSession 创建/解锁/保存/改密/备份
│   │   ├── src/model.rs                  # Vault / Item / LoginData 等
│   │   ├── src/totp.rs                   # RFC 6238、otpauth URI、恢复码
│   │   ├── src/qr.rs                     # 二维码生成与解码
│   │   ├── src/passkey.rs                # ES256 Passkey、COSE/SPKI、注册证明、断言签名、导入导出
│   │   ├── src/generator.rs              # 强密码生成器
│   │   └── src/storage.rs                # 跨平台数据目录（Keyseal）
│   ├── keyseal-desktop/                  # egui / eframe 桌面客户端
│   ├── keyseal-native-host/              # Chrome/Edge 原生消息桥接（find/get/totp/passkey_*）
│   ├── keyseal-win-provider/             # Windows Credential Provider COM DLL（CredUI）
│   └── keyseal-cred-demo/                # Credential UI 验收小程序
├── browser-extension/                    # Manifest V3 扩展（Chrome / Edge / Brave / Chromium）
│   ├── i18n.js                           # 中英文文案（跟随浏览器语言）
│   ├── _locales/                         # 扩展名称与描述多语言
│   ├── page.js                           # 页面主世界：拦截 WebAuthn create/get
│   ├── bridge.js                         # 隔离世界：Keyseal 弹窗、解锁/选择/确认、原生桥接调用
│   ├── content.js                        # 隔离世界：密码/OTP 填充与 TOTP 浮标
│   ├── background.js                     # Service worker：原生消息端口与方法白名单
│   └── popup.*                           # 扩展弹窗：解锁、搜索、实时 TOTP、填充/验证码按钮
├── packaging/windows/                    # native host 与 Credential Provider 安装/卸载脚本
├── packaging/macos/                      # macOS native host 安装/卸载脚本（Chrome / Edge / Chromium / Brave）与本地验收测试页
├── docs/screenshots/
├── README.md                             # English README (entry point)
└── README.zh-CN.md                       # 中文说明
```

## 第三方组件

- [eframe / egui](https://github.com/emilk/egui)（MIT / Apache-2.0）
- 浏览器扩展无第三方运行时依赖，仅使用 Chrome Manifest V3 API（`nativeMessaging`、`scripting`、`tabs`）。
- Argon2、XChaCha20-Poly1305、p256、rqrr、qrcode、url 等 Rust 生态实现
- `windows` crate（Windows API / COM 绑定）
- 内置字体 **Geist**（拉丁界面）、**霞鹜文楷**（中文）与 **JetBrains Mono**（代码），SIL Open Font License 1.1，许可证见 `assets/fonts/OFL-*.txt`
