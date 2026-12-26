# FAQ

## Keyseal 会把数据上传到云端吗？

不会。Keyseal 不包含云同步、遥测、账号系统或远程存储。保险库只保存在本机；浏览器扩展只与 `com.keyseal.native` 本机进程通信。唯一的可选网络请求是「设置 → 软件更新 → 检查更新」时访问 GitHub Releases API，不会上传任何保险库数据或主密码。

## 支持哪些平台？

- 桌面端：Windows、macOS、Linux；
- 浏览器自动填充：Windows（Chrome / Edge / Chromium）、macOS（Chrome / Edge / Brave / Chromium）；
- Windows Credential Provider：仅 Windows；
- iOS / Android：尚未实现，但核心库已为移动端复用留出空间。

详见 [平台与浏览器支持](/guide/platform-support)。

## macOS 怎么启用 Edge / Brave 的自动填充？

macOS 安装脚本支持 Google Chrome、Microsoft Edge、Chromium 与 Brave。由于 macOS 应用数据保护，请先启动一次目标浏览器（如 Edge / Brave 打开窗口后退出），再运行 `./packaging/macos/install-native-host.sh`，脚本会写入对应浏览器的 `NativeMessagingHosts/com.keyseal.native.json`。详见 [扩展与本机桥接安装](/guide/browser-extension)。

## 忘记主密码能找回吗？

不能。Keyseal 不保存主密码或恢复密钥。请妥善保管主密码并定期导出保险库文件。

## 保险库文件可以直接复制到另一台电脑吗？

可以。跨平台文件格式一致：在旧电脑「设置 → 导出保险库文件…」，在新电脑解锁界面「导入保险库…」选择该文件，输入相同主密码即可解锁。也可以手动复制 `vault.keyseal`。详见 [备份、恢复与迁移](/guide/backup)。

## 可以在桌面端和浏览器里同时解锁吗？

可以。桌面端与 native host 各自维护解锁状态，二者都读取同一份保险库文件。桌面端修改文件后，native host 检测 mtime 重新读取；修改主密码后 native host 会要求重新解锁。

## 为什么浏览器弹窗不直接显示密码？

安全设计：弹窗只显示标题、用户名、网址与 TOTP 状态。只有用户点击「填充」时才按条目 ID 读取单个密码，减少屏幕泄露与被页面脚本/截图窃取的风险。

## 支持在登录页自动填充 TOTP 吗？

支持：

- 弹窗显示实时验证码与倒计时；
- 点「验证码」只填 OTP；
- 点「填充」同时填用户名、密码和页面 OTP；
- 聚焦 OTP 输入框后出现右下角浮标，可一键填充；
- 支持单个 OTP 输入框与 4–8 格单字符输入框。

详见 [TOTP 自动填充](/guide/totp-autofill)。

## Passkey 是真实可验证的 WebAuthn 凭据吗？

是。Keyseal 使用 P-256 / ES256 生成凭据与签名断言，返回标准 `PublicKeyCredential` 字段，并支持签名计数递增。当前仅支持 ES256 与 `none` attestation。

## 为什么网站提示不支持我的 Passkey？

可能原因：

- 网站只接受非 ES256 算法；
- 网站要求特定 attestation（Keyseal 返回 `none`）；
- 网站使用 `mediation: "conditional"` 被动填充（当前不接管）；
- 网站使用了 WebAuthn 扩展（PRF、largeBlob 等）。

## 支持从 1Password / Bitwarden / CSV 导入吗？

当前版本不包含批量导入功能。可以手动录入密码/TOTP，或通过 `.passkey.json` 导入 Passkey。移动端、同步与批量导入见 [路线图](/dev/roadmap)。

## 可以做系统级 Passkey / 登录解锁吗？

当前版本：

- Windows 提供 Credential UI 的 Credential Provider（不注册登录/锁屏）；
- macOS / Windows 的系统级 Passkey Provider 尚未实现；
- Windows Hello / macOS Touch ID 解锁尚未实现。

## 安全吗？

Keyseal 使用 Argon2id + XChaCha20-Poly1305 本地加密、原子写入、自动锁定和剪贴板自动清除，并实现了扩展侧的多项隔离校验。但它不能防御本机恶意软件、键盘记录器或已解锁会话攻击。详见 [安全模型与隐私](/guide/security)。

## 如何构建文档站？

```bash
cd docs
bun install
bun run docs:dev
```

构建静态站点：

```bash
bun run docs:build
bun run docs:preview
```

详见 [文档站开发](/dev/docs)。

## 如何反馈问题？

在仓库提交 issue，并附上系统版本、构建错误、复现步骤。不要附带主密码、保险库文件、TOTP 密钥、恢复码或 `.passkey.json`。
