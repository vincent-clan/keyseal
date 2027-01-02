# 架构与代码结构

## 总体结构

Keyseal 是一个 Cargo workspace：

```text
crates/
├── keyseal-core          # 纯 Rust 核心库：加密、保险库、模型、TOTP、二维码、Passkey、生成器
├── keyseal-desktop       # egui / eframe 桌面客户端（二进制 keyseal）
├── keyseal-native-host   # Native Messaging 桥接（stdin/stdout JSON）
├── keyseal-win-provider  # Windows Credential Provider（仅 Windows）
└── keyseal-cred-demo     # Windows Credential UI 验收程序
browser-extension/        # Manifest V3 扩展（Chrome / Edge / Brave / Chromium）
packaging/                # 平台安装/卸载脚本
docs/                     # VitePress 文档站
```

核心原则：

- `keyseal-core` 不依赖 UI 或平台窗口系统，便于后续移动端复用；
- 桌面端不直接处理浏览器协议，浏览器通过 native host 访问同一份加密保险库；
- 扩展负责网页交互，native host 负责保险库与密码学操作；
- 所有敏感数据只在本地处理和保存。

## `keyseal-core`

主要模块：

| 文件 | 职责 |
| --- | --- |
| `src/crypto.rs` | Argon2id 密钥派生、XChaCha20-Poly1305 信封加密/解密、KDF 参数 |
| `src/vault.rs` | `VaultSession` 创建/打开/保存/改密/校验、导出与导入保险库文件；原子写入与 `0600` 权限 |
| `src/model.rs` | `Vault`、`VaultSettings`、`Item`、`ItemData`、`LoginData`、`PasskeyData`、`TotpConfig` 等 |
| `src/storage.rs` | 跨平台数据目录（`KEYSEAL_DATA_DIR` 覆盖、Windows/macOS/Linux 默认路径） |
| `src/totp.rs` | RFC 6238 TOTP、`otpauth://` URI 解析、恢复码 |
| `src/qr.rs` | 二维码生成与图片解码（`rqrr`） |
| `src/passkey.rs` | P-256 ES256 凭据生成、COSE/SPKI、注册证明、断言签名、导入导出校验 |
| `src/generator.rs` | 安全随机密码生成器 |
| `src/error.rs` | `CoreError` 与 `Result<T, E = CoreError>` |

### 数据模型

- `Vault`：`schema_version`、时间戳、`items`、`settings`；
- `Item`：`id`、`title`、`favorite`、`notes`、`created_at`、`updated_at`、`data`；
- `ItemData`：
  - `Login(LoginData)`：用户名、密码、网站、TOTP；
  - `Passkey(PasskeyData)`：依赖方、用户信息、私钥、credential ID、COSE/SPKI、签名计数器等；
  - `Note(NoteData)`：安全笔记内容；
- `VaultSettings`：自动锁定分钟数（默认 5，0=从不）、剪贴板清除秒数（默认 30，0=从不）。

### 加密流程

1. `VaultSession::create` 验证主密码并生成随机盐；
2. Argon2id 派生 256 位密钥；
3. 序列化 `Vault` 为 JSON，使用 XChaCha20-Poly1305 加密；
4. 写入包含 `format_version`、KDF 参数、nonce、密文的 JSON 信封；
5. 临时文件写入 + `flush` + `sync_all` + 原子 `persist`；Unix 设置 `0600`。

`VaultSession` 在内存中保留派生密钥（`Zeroizing`）。`change_master_password` 先常量时间校验当前密钥，再使用新随机盐和新密钥重新加密；失败不修改磁盘文件。

## `keyseal-desktop`

- UI 框架：`eframe` / `egui`；
- 主状态：`KeysealApp`（`src/app.rs`）管理偏好、保险库路径、`VaultSession`、筛选、搜索、选中项、弹窗、Toast、剪贴板计时与活动时间；
- 弹窗：`src/modals.rs`（新建、编辑、TOTP、Passkey、安全笔记、密码生成器、设置、确认删除/导出）；
- 主题与字体：`src/theme.rs`（深色/浅色调色板，内嵌 Geist / 霞鹜文楷 / JetBrains Mono 字体）；
- 自绘控件与图标：`src/widgets.rs`；
- 文件关联：`src/file_assoc.rs`（启动时注册 `.keyseal` 文件图标与打开方式，命令行参数支持打开指定保险库）；
- 系统托盘：`src/tray.rs`（`tray-icon` + `muda` 菜单；关闭窗口拦截为隐藏，托盘菜单可显示主窗口、锁定或退出；macOS 额外监听应用激活以响应 Dock 重新打开；Linux 仅在 X11 下隐藏，Wayland 关闭即退出）；
- 启动入口：`src/main.rs`，创建 `1220x780`（最小 `1040x660`）窗口，标题 `Keyseal`。

桌面端负责：

- 解锁/创建/改密/锁定/自动锁定；
- 条目的增删改查、搜索与分类；
- 剪贴板复制与定时清除；
- 二维码识别与展示；
- 系统托盘常驻与后台运行（关闭窗口仅隐藏，隐藏期间自动锁定/剪贴板计时继续）；
- 文件对话框（导入/导出、打开/保存保险库）；
- 深色/浅色主题。

## `keyseal-native-host`

- 启动时确定保险库路径：优先 `KEYSEAL_VAULT_PATH`，否则 `keyseal_core::storage::default_vault_path()`（受 `KEYSEAL_DATA_DIR` 影响）；
- 从 stdin 读取长度前缀 JSON 请求，向 stdout 写长度前缀 JSON 响应；
- 内存中维护可选解锁会话（`VaultSession` + 主密码 + 文件 mtime）；
- 支持方法：`ping`、`status`、`unlock`、`lock`、`find`、`get`、`totp`、`totp_for_url`、`otp_available`、`passkey_list`、`passkey_create`、`passkey_assert`；
- 每次操作前检查保险库 mtime，变化时用内存中的主密码重新解密；主密码变更会失败并锁定；
- 不写日志，不记录秘密。

协议详情见 [Native Host 协议](/dev/native-host-protocol)。

## 浏览器扩展

| 文件 | 世界 | 职责 |
| --- | --- | --- |
| `page.js` | 页面 MAIN 世界 | 在文档开始拦截 `navigator.credentials.create/get`，校验参数并转发到隔离世界 |
| `bridge.js` | 隔离世界 | 显示 Passkey 授权弹窗（closed shadow root），调用后台完成 unlock/passkey_list/create/assert |
| `content.js` | 隔离世界 | 密码与 OTP 填充、TOTP 浮标检测与填充 |
| `background.js` | Service worker | 连接 native host，校验 sender 与 `rp_id`，按白名单转发 |
| `popup.*` | 扩展页面 | 解锁、按域名显示条目、全库搜索、实时 TOTP、填充/锁定 |

WebAuthn 流程：

```text
网页 navigator.credentials.create/get
  → page.js（MAIN）序列化参数，postMessage
  → bridge.js（ISOLATED）显示 closed shadow root 弹窗
  → background.js 校验 sender / rpId / 方法白名单
  → keyseal-native-host 解锁/读取/创建/签名
  → 结果回传 bridge.js → page.js → 返回标准 PublicKeyCredential 对象
```

密码/TOTP 填充流程：

```text
用户点击扩展弹窗「填充」或页面浮标
  → popup.js / content.js 调用 background.js
  → keyseal-native-host get / totp / totp_for_url
  → popup.js 发送 keyseal.fill 消息给 content.js
  → content.js 写入输入框并派发 input/change 事件
```

## Windows Credential Provider

- `crates/keyseal-win-provider`：`cpcd::CP_CREDUI` 相关的 COM in-proc 实现，仅 `cfg(windows)` 编译；
- 通过 `windows` crate 调用 `CredPackAuthenticationBufferW` 等 API；
- 由 `packaging/windows/install-credential-provider.ps1` 注册到 `HKLM`；
- `keyseal-cred-demo` 调用 `CredUIPromptForWindowsCredentialsW` 展示 CredUI 并解包结果。

## 平台路径

| 平台 | 数据目录 |
| --- | --- |
| Windows | `%USERPROFILE%\Documents\Keyseal` |
| macOS | `~/Documents/Keyseal` |
| Linux | `~/Documents/Keyseal` |
| 覆盖 | `KEYSEAL_DATA_DIR`（core / desktop）；`KEYSEAL_VAULT_PATH`（native host 直接指定文件） |

## 为移动端保留的扩展点

- 核心库不依赖 `eframe`/`egui`；
- 可替换的存储目录与文件格式；
- 纯 Rust 的 TOTP/Passkey/二维码/加密逻辑；
- 平台适配层尚未抽象，移动端需要新增：
  - 原生 UI / 或复用逻辑但重写界面；
  - 平台安全存储（Keychain / Keystore）与生物识别解锁；
  - 移动端 Passkey Provider（AuthenticationServices / Credential Manager）；
  - 剪贴板、文件导入导出与分享。

更多见 [路线图与移动端扩展](/dev/roadmap)。
