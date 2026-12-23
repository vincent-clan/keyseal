# Keyseal（钥印）

用 Rust + egui 实现的跨平台本地密码管理器，交互参考 Apple「密码」App：三栏布局、本地加密保险库、密码生成器、TOTP 验证码与恢复码、Passkey 通行密钥、安全笔记，并已对接 **Windows 密码填充**：Chrome / Edge 浏览器自动填充扩展 + 本机原生消息桥接，以及 Windows Credential UI 的 Credential Provider。

> 当前版本：`0.1.0`（桌面端 Windows / macOS / Linux；密码填充先支持 Windows）。仓库为私有：<https://github.com/vincent-clan/keyseal>

| 解锁界面 | 主界面（密码、TOTP、Passkey、安全笔记） |
| --- | --- |
| ![解锁](docs/screenshots/lock-dark.png) | ![主界面](docs/screenshots/main-dark.png) |

浏览器自动填充（Chrome / Edge + 本机桥接）：

![浏览器自动填充](docs/screenshots/browser-autofill.png)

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
- 核心库提供 `sign_assertion`（`authenticatorData || clientDataHash` 签名）。
- **范围说明**：当前完成生成、存储、校验、签名与导入导出；尚未注册为 Windows/macOS 系统 Passkey Provider，也尚未接入浏览器 WebAuthn 自动填充。

### 密码填充（Windows 优先）

Windows 没有统一的“浏览器密码填充 Provider”接口。真正能填充网页登录表单的机制是 **浏览器扩展 + 本机原生消息桥接**；系统登录/凭据提示则由 **Credential Provider** 负责。本项目两条都提供，但定位不同：

#### 1. 浏览器自动填充（Chrome / Edge，已端到端验证）
- 扩展：`browser-extension/`（Manifest V3，固定扩展 ID `iomnddeakpgnkboildmogmldncidocfj`）。
- 本机桥接：`keyseal-native-host.exe`（Rust，通过 Chrome Native Messaging 的 stdin/stdout 长度前缀 JSON 通信）。
- 工作方式：
  1. 点击工具栏 Keyseal 图标，输入主密码；主密码只通过本机管道发送到桥接进程，不联网。
  2. 桥接打开本地保险库并保持解锁会话（进程随浏览器关闭而退出），按当前标签页域名匹配登录项；支持搜索整个保险库。
  3. 用户点击「填充」后才按条目 ID 读取该条密码，并注入当前页面顶层登录表单；填写用户名、密码并触发 `input`/`change` 事件。
  4. 弹出面板支持锁定保险库；桌面端修改保险库后，桥接会检测文件变化并重新解密（主密码变更会要求重新解锁）。
- 站点匹配：`github.com` 与 `login.github.com` 互相匹配；拒绝 `evilgithub.com`、`github.com.evil.test` 等边界绕过。
- 权限：`nativeMessaging`、`scripting`，以及 `http://*/*`、`https://*/*` 主机权限（用于读取当前标签页地址和按用户点击注入）；没有后台内容脚本，也不会在页面加载时自动注入。
- 安装步骤（Windows，无需管理员）：

```powershell
cd C:\Users\mermingren\Documents\keyseal
cargo build --release -p keyseal-native-host
powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1
```

然后在 Chrome 打开 `chrome://extensions`（Edge 打开 `edge://extensions`）：
1. 打开「开发者模式」；
2. 点「加载已解压的扩展程序」，选择 `browser-extension` 目录；
3. 先运行桌面端 `keyseal` 创建保险库并保存至少一个密码条目（网站地址要填写，如 `https://github.com`）；
4. 打开目标登录页，点击 Keyseal 图标 → 输入主密码 → 点击对应条目的「填充」。

卸载桥接：`powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-native-host.ps1`，再在扩展管理页移除扩展。

限制：当前只填充顶层页面（不处理 iframe 内登录框）；不自动填充 TOTP；暂不支持 Firefox；没有浏览器 Passkey Provider；Passkey 仍需通过桌面端导出/核心库后续适配。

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
- 不包含任何网络请求或云同步；浏览器扩展只与 `com.keyseal.native` 本机进程通信。
- 修改了应用名与标识：数据目录、环境变量、保险库扩展名统一为 Keyseal（旧 `Passwords` 数据不自动迁移）。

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

Linux 额外需要桌面开发库（以 Debian/Ubuntu 为例）：

```bash
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libx11-dev libxcb1-dev libxrandr-dev libxi-dev libxcursor-dev libgtk-3-dev \
  libudev-dev
```

macOS 需要 Xcode Command Line Tools；Windows 需要 MSVC Build Tools。

### 保险库位置

| 平台 | 默认路径 |
| --- | --- |
| Windows | `%APPDATA%\Keyseal\vault.keyseal` |
| macOS | `~/Library/Application Support/Keyseal/vault.keyseal` |
| Linux | `$XDG_DATA_HOME/keyseal/vault.keyseal`，否则 `~/.local/share/keyseal/vault.keyseal` |

- 环境变量 `KEYSEAL_DATA_DIR` 覆盖数据目录（便携模式 / 验收隔离）。
- 也可在解锁界面点击「打开其他保险库…」或创建时「更改保存位置…」。
- 界面偏好保存在同目录 `config.json`（仅主题与上次保险库路径，不含秘密）。
- 主密码无法找回；请通过「设置 → 导出加密备份」保留备份。

## 验收路径

1. **桌面端**：首次启动创建主密码（至少 8 字符）；新建密码条目，设置网站（如 `https://github.com`）、用户名、密码；验证生成器、复制、30 秒剪贴板清除、TOTP 二维码、Passkey 导出/导入、设置主题、改主密码、重启持久化。
2. **浏览器自动填充**：按上文安装 native host，加载 `browser-extension`；打开本地测试页或真实登录页，点击扩展图标，输入主密码，选择网站匹配项，点击「填充」；确认页面的用户名和密码输入框已填入。测试中已验证：锁定态拦截、错误主密码提示、按当前域名匹配、全库搜索、手动锁定、重新解锁、实际注入页面。
3. **Windows Credential Provider（需管理员环境）**：运行安装脚本后用 `keyseal-cred-demo` 验证 Credential UI；非管理员环境可运行 `cargo test -p keyseal-win-provider` 验证 DLL COM 接口与序列化。

自动化检查：

```bash
cargo test -p keyseal-core          # 25 个测试：Argon2/保险库往返/篡改检测/改密/RFC 6238/二维码/Passkey/生成器
cargo test -p keyseal-native-host   # 5 个测试：URL 匹配 + 原生消息协议（解锁/搜索/读取/锁定/热刷新）
cargo test -p keyseal-win-provider  # 3 个单元测试 + 1 个真实 DLL COM 集成测试
cargo check --workspace
```

## 安全模型与限制

**能防护的**
- 设备上的保险库文件被复制或离线窃取时，没有主密码无法读出数据；密文或 KDF 参数被篡改会解密失败。
- 剪贴板中的密码/验证码/恢复码会在设定时间后清除（仅当未被其它内容替换）。
- 闲置自动锁定，锁定时清零派生密钥。
- 浏览器桥接进程随浏览器退出而销毁会话；弹出面板不显示密码，只在用户点击填充时按条目 ID 获取单个凭据；日志不记录主密码/密码。
- Credential Provider 仅在 Credential UI 中提供磁贴，不触碰 Windows 登录/锁屏流程。

**本版本不包含**
- Windows 登录/锁屏的原生 Credential Provider 磁贴、Windows Hello/HPKE 解锁、系统 Passkey Provider（Windows WebAuthn plugin API、macOS AuthenticationServices、Android Credential Manager）。
- 移动端 App、端到端同步/云备份、CSV / 1Password / Bitwarden 批量导入。
- 摄像头实时扫码（桌面端通过二维码图片或剪贴板截图识别）。
- 浏览器 iframe 内表单填充、TOTP 自动填充、Firefox 扩展。
- 针对本机恶意软件、键盘记录器、内存转储或已解锁会话攻击的防护。

**实现细节**
- 内存清零是“尽力而为”：Rust 字符串与 egui 控件缓冲可能产生临时副本，只有派生密钥、主密码和密码字段使用 `Zeroizing` 做确定性清零。
- 保险库信封以 JSON 明文保存 KDF 参数/盐/nonce；敏感数据全部在密文内。
- 浏览器扩展主机权限为 `http://*/*` 和 `https://*/*`，用于匹配当前标签页地址和按点击注入；若你修改扩展源码/重新打包，请重新运行安装脚本或确保 native host manifest 的 `allowed_origins` 与新扩展 ID 一致。
- Windows Provider 的 COM 类为 `{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`；修改 CLSID 需同步 `packaging/windows/*credential-provider.ps1`。

## 项目结构

```
keyseal/
├── Cargo.toml                            # Cargo workspace
├── assets/
│   ├── demo/totp-demo.png                # 公开测试二维码（勿用于真实账号）
│   └── fonts/NotoSansSC-Regular.otf + OFL.txt
├── crates/
│   ├── keyseal-core/                     # 与 UI 无关的核心库（可被移动端复用）
│   │   ├── src/crypto.rs                 # Argon2id + XChaCha20-Poly1305 信封
│   │   ├── src/vault.rs                  # VaultSession 创建/解锁/保存/改密/备份
│   │   ├── src/model.rs                  # Vault / Item / LoginData 等
│   │   ├── src/totp.rs                   # RFC 6238、otpauth URI、恢复码
│   │   ├── src/qr.rs                     # 二维码生成与解码
│   │   ├── src/passkey.rs                # ES256 Passkey、COSE、断言签名、导入导出
│   │   ├── src/generator.rs              # 强密码生成器
│   │   └── src/storage.rs                # 跨平台数据目录（Keyseal）
│   ├── keyseal-desktop/                  # egui / eframe 桌面客户端
│   ├── keyseal-native-host/              # Chrome/Edge 原生消息桥接
│   ├── keyseal-win-provider/             # Windows Credential Provider COM DLL（CredUI）
│   └── keyseal-cred-demo/                # Credential UI 验收小程序
├── browser-extension/                    # Manifest V3 扩展（Chrome / Edge）
├── packaging/windows/                    # native host 与 Credential Provider 安装/卸载脚本
├── docs/screenshots/
└── README.md
```

## 第三方组件

- [eframe / egui](https://github.com/emilk/egui)（MIT / Apache-2.0）
- Argon2、XChaCha20-Poly1305、p256、rqrr、qrcode、url 等 Rust 生态实现
- `windows` crate（Windows API / COM 绑定）
- 内置字体 **Noto Sans SC**，SIL Open Font License 1.1，许可证见 `assets/fonts/OFL.txt`
