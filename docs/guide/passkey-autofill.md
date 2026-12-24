# Passkey 自动填充

Keyseal 扩展会在支持 WebAuthn 的网页调用 `navigator.credentials.create()` 或 `navigator.credentials.get()` 时接管请求，在页面上弹出 Keyseal 授权窗口。

## 使用前提

- 已完成 [扩展与本机桥接安装](/guide/browser-extension)；
- 浏览器支持 WebAuthn（Chrome / Edge 现代版本）；
- 网页是 http/https 顶层页面，且发起标准 WebAuthn 调用；
- 当前网站依赖方 ID（`rpId`）与已保存或即将创建的 Passkey 匹配。

## 注册 Passkey

1. 打开支持 Passkey 的网站（或本地验收页）；
2. 点击「注册通行密钥」/「创建 Passkey」/「使用通行密钥」；
3. 网页调用 `navigator.credentials.create()`，Keyseal 弹窗出现；
4. 如果保险库已锁定：
   - 弹窗显示「创建通行密钥」和主密码输入框；
   - 输入主密码，按 Enter 或点击「解锁」；
5. 解锁后显示核对信息：
   - 网站：当前页面域名；
   - 文案：`为 <用户名> 在 <网站> 创建并保存通行密钥`；
6. 点击「创建通行密钥」；
7. Keyseal 生成 ES256 Passkey，保存到保险库，并把标准结果返回网页；
8. 桌面端「通行密钥」分类会出现新条目。

操作选项：

- 「使用系统通行密钥」：放弃 Keyseal，让浏览器内置认证器处理；
- 「取消」或按 Esc：返回 `NotAllowedError`。

## 使用 Passkey 登录

1. 打开已经注册 Passkey 的网站；
2. 点击「使用通行密钥登录」/「使用 Passkey 登录」；
3. 网页调用 `navigator.credentials.get()`，Keyseal 弹窗出现；
4. 如果保险库锁定，先输入主密码解锁；
5. 弹窗会按当前 `rpId` 列出已保存的 Passkey：
   - 标题；
   - 用户名与显示名称；
   - 默认选中第一条；
6. 选择要使用的 Passkey，点击「使用所选通行密钥」；
7. Keyseal 生成签名断言并返回网页；
8. 网页验证通过后，Keyseal 更新该 Passkey 的签名计数与最近使用时间；
9. 桌面端打开该 Passkey 条目可以看到签名计数器递增。

如果列表为空：

- 当前网站没有已保存的匹配 Passkey；
- 可以点击「使用系统通行密钥」回退，或先在桌面端/该网站注册一个。

## 返回给网页的标准 WebAuthn 数据

### 注册（Create）

Keyseal 返回的 `PublicKeyCredential` 包含：

- `id` 与 `rawId`（credential ID）；
- `type: "public-key"`；
- `response`：
  - `clientDataJSON`（`type: "webauthn.create"`）；
  - `attestationObject`：`fmt: "none"`，包含 `authData` 与 COSE 公钥；
  - `getTransports()`：可用的传输方式信息；
  - `getPublicKeyAlgorithm()`：ES256；
  - `getAuthenticatorData()`、`getPublicKey()`：用于验证；
- `authenticatorAttachment`、`clientExtensionResults` 等标准字段。

Passkey 保存时包括：

- `rp_id`、`rp_name`、`user_name`、`user_display_name`；
- `credential_id_b64`、`user_handle_b64`；
- P-256 私钥（在保险库内加密）；
- COSE / SPKI 公钥；
- `discoverable`、`backup_eligible`；
- `sign_count`、`last_used_at`。

### 登录（Get）

Keyseal 返回的断言包含：

- credential ID；
- `clientDataJSON`（`type: "webauthn.get"`）；
- `authenticatorData`（包含 `rpIdHash`、flags、签名计数器）；
- `signature`（ES256 DER 签名）；
- `userHandle`（存在时）；
- 签名计数器已递增。

浏览器端测试已验证：

- `PublicKeyCredential` / `AuthenticatorAttestationResponse` / `AuthenticatorAssertionResponse` 实例类型正确；
- `rpIdHash == SHA-256("localhost")`；
- flags 为 `UP + UV`（`0x05`）；
- ES256 签名可通过 WebCrypto/P-256 验签；
- credential ID 在注册与登录间一致；
- 签名计数递增。

## 安全校验

### `rpId` 校验

- 内容脚本会校验请求的 `rp.id` 必须是当前页面域名或其后缀；
- 后台使用 `sender.url` 再次校验 `rp_id`；
- 伪造 `rp.id = "evil.example"` 会返回 `SecurityError`，且不会弹出授权浮层；
- native host 对 `rp_id` 做规范化并只匹配对应依赖方的 Passkey。

### closed shadow root

Passkey 授权弹窗使用 `attachShadow({ mode: "closed" })`：

- 页面脚本无法读取弹窗内部 DOM；
- 主密码输入不会暴露给宿主页面；
- 页面只能通过 `postMessage` 协议收到最终结果或错误。

### 方法白名单

内容脚本只能调用：

- `unlock`
- `passkey_list`
- `passkey_create`
- `passkey_assert`
- `otp_available`
- `totp_for_url`

不能调用 `find` / `get` 读取密码或搜索保险库。

### 取消与回退

- 点击「使用系统通行密钥」：Keyseal 拒绝本次请求，页面脚本回退到浏览器原生 WebAuthn 流程；
- 点击「取消」或按 Esc：返回 `NotAllowedError`；
- 解锁失败：返回错误并在弹窗内提示，不会创建凭据。

## 限制

- 仅支持 ES256（alg `-7`）；
- 仅支持 `none` attestation；
- 不处理 `mediation: "conditional"` 的被动自动填充；
- 不支持 WebAuthn 扩展（PRF、largeBlob 等）；
- 不处理跨域 iframe 中的 WebAuthn；
- 尚未注册为系统级 Passkey Provider（Windows / macOS / 移动端）。

## 排错

| 现象 | 可能原因 | 处理 |
| --- | --- | --- |
| 点击注册/登录没有弹窗 | 网页未调用标准 WebAuthn API，或在 iframe 中 | 检查页面是否在顶层、是否使用 `navigator.credentials.create/get` |
| 弹窗提示网站标识不匹配 | `rp.id` 与当前域名不一致 | 确认网站配置；不要尝试伪造其他域名 |
| 返回 `NotSupportedError` | 网站 `pubKeyCredParams` 不包含 ES256 | 当前版本仅支持 ES256 |
| 登录列表为空 | 当前 `rpId` 下没有保存 Passkey | 先注册，或选择「使用系统通行密钥」 |
| 网页收到 `NotAllowedError` | 用户取消、按 Esc 或回退系统 | 重试并完成确认 |
| 桌面端签名计数未更新 | 登录断言未成功保存或刷新 | 检查保险库文件权限与 native host 日志；重启后查看条目 |

完整桌面端管理/导出/导入说明见 [Passkey 通行密钥](/guide/passkeys)。
