# 路线图与移动端扩展

## 当前状态

已实现：

- Rust 桌面端（Windows / macOS / Linux 构建）；
- 本地加密保险库、密码、TOTP/恢复码、Passkey、安全笔记、生成器；
- Manifest V3 扩展（Chrome / Edge / Brave / Chromium）与 Native Messaging 桥接；
- 密码、TOTP、Passkey 网页自动填充；
- Windows Credential Provider（Credential UI）；
- macOS native host 安装脚本（Chrome / Edge / Chromium / Brave，Edge 与 Brave 已端到端验证）；
- VitePress 文档站。

## 桌面端后续方向

### 系统集成

- Windows Hello / macOS Touch ID / Linux Secret Service 解锁；
- 系统级 Passkey Provider：
  - Windows WebAuthn plugin API；
  - macOS AuthenticationServices / ASCredentialProvider；
  - Android Credential Manager；
- Windows 登录/锁屏 Credential Provider 磁贴（需谨慎设计，避免影响系统登录）。

### 浏览器扩展

- Linux native host 安装脚本与验证；
- Windows 安装脚本注册 Brave（当前覆盖 Chrome / Edge / Chromium）；
- Firefox 扩展（需适配 Manifest V3 差异与原生消息）；
- `mediation: "conditional"` 被动 Passkey 自动填充；
- 跨域 iframe 的登录表单与 WebAuthn 接管；
- 更多 Passkey 算法（PS256、EdDSA 等）与 WebAuthn 扩展（PRF、largeBlob）；
- 更智能的表单识别与自定义 Web 组件兼容。

### 数据与体验

- CSV / 1Password / Bitwarden 等批量导入；
- 重复密码/弱密码检测；
- 应用打包与安装器（Windows MSI/MSIX、macOS `.app`/DMG、Linux AppImage/deb）；
- 端到端加密同步（需单独设计密钥交换与冲突解决）。

## 移动端（iOS / Android）

当前没有移动端工程。`keyseal-core` 已与 `eframe` / `egui` 解耦，可作为复用基础。

### 可复用部分

- 加密信封、Argon2id、XChaCha20-Poly1305；
- `Vault` / `Item` / `LoginData` / `PasskeyData` 模型；
- TOTP、恢复码、二维码；
- Passkey 生成、COSE/SPKI、断言签名；
- 密码生成器；
- 跨平台保险库文件格式。

### 需要平台原生的部分

| 能力 | iOS | Android |
| --- | --- | --- |
| 安全存储 | Keychain / Secure Enclave | Keystore / EncryptedSharedPreferences |
| 生物识别解锁 | LocalAuthentication / Face ID / Touch ID | BiometricPrompt |
| 系统 Passkey Provider | AuthenticationServices / ASCredentialProvider | Credential Manager |
| 自动填充密码 | AutoFill Credential Provider Extension | Autofill Framework |
| 界面 | SwiftUI / UIKit | Jetpack Compose |
| 文件与分享 | UIDocumentPicker / Share Sheet | Storage Access Framework |

### 推荐分阶段方案

1. **核心 FFI 加固**：
   - 为 `keyseal-core` 增加稳定的 FFI 接口层（如 UniFFI 或手写 C ABI）；
   - 将平台相关（数据目录、剪贴板、文件对话框、时间）抽成 trait / 适配器；
   - 为移动端补充内存清零与文件保护测试。
2. **iOS 原型**：
   - 原生 SwiftUI 界面；
   - Keychain 保存保险库密钥/主密码策略；
   - 生物识别解锁；
   - 通过「导入保险库…」导入 `.keyseal` 文件；
   - 实现 AutoFill 扩展与 Passkey Provider 扩展。
3. **Android 原型**：
   - Jetpack Compose 界面；
   - Keystore + BiometricPrompt；
   - Autofill Framework 与 Credential Manager；
   - TOTP 与 Passkey 支持。
4. **跨设备体验**：
  - 保险库文件导出与「导入保险库…」；
   - 如需云同步，单独设计端到端加密协议与审计，不把明文或主密码上传服务器。

## 非目标 / 当前不做

- 不提供云端托管或网络账号；
- 不提供后台静默自动更新：更新检测仅在用户点击「检查更新」时访问 GitHub Releases，不自动下载或安装（见 [软件更新](/guide/updates)）；
- 不将浏览器扩展扩展为可读取任意页面密码的权限；
- 不实现系统登录/锁屏磁贴以外的 Credential Provider 行为；
- 不承诺抵御本机恶意软件或已解锁会话攻击。
