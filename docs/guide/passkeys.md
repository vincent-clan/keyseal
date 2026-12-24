# Passkey 通行密钥

Keyseal 实现了真实的 ES256（P-256）WebAuthn 凭据存储与签名能力。

## Passkey 能做什么

- 在桌面端生成并保存 Passkey 凭据；
- 在浏览器中接管网页的 `navigator.credentials.create()` 与 `navigator.credentials.get()`：
  - 注册：生成 ES256 Passkey，写入当前保险库，返回标准 `attestationObject` 与 `authData`；
  - 登录：按站点选择已保存 Passkey，签名断言并返回 `signature`、`authenticatorData`、`userHandle`；
- 签名计数器递增并写回保险库；
- 在桌面端查看 Passkey 元数据、编辑、导出 `.passkey.json`、导入校验；
- 将 Passkey 作为条目收藏、搜索与分类。

> 当前版本尚未注册为 Windows / macOS 的系统级 Passkey Provider，也不包含移动端原生 Passkey Provider。浏览器网页的 Passkey 注册/登录通过 Keyseal 扩展接管实现。
>
> 仅支持 ES256（alg `-7`）。如果网站的 `pubKeyCredParams` 不包含 `-7`，扩展会返回 `NotSupportedError`。

## 在桌面端新建 Passkey

当前版本支持在桌面端生成 Passkey：

1. 解锁保险库；
2. 点击「新建项目」→「通行密钥（Passkey）」；
3. 填写：
   - **名称**：例如 `GitHub 通行密钥`；
   - **网站标识（Relying Party ID）**：例如 `github.com`。创建后不可更改；
   - **网站显示名称**：例如 `GitHub`；
   - **用户名**：例如 `alice@example.com`；
   - **显示名称（可选）**：例如 `Alice`；
   - **发现凭据（Discoverable）**：默认开启，表示凭据 ID 与用户信息保存在密钥本身；
   - **允许云备份（Backup Eligible）**：备份资格标记；
   - **备注**：可选；
4. 点击「生成并保存」。

Keyseal 会使用安全随机数生成 P-256 私钥、credential ID、user handle，并计算 COSE 公钥与 SPKI 公钥，然后加密保存到保险库。

### 编辑 Passkey

打开 Passkey 条目，点击编辑可以修改：

- 标题、用户名、显示名称、网站显示名称、备注；
- 发现凭据与备份资格标记；
- 网站标识（`rp_id`）创建后不可更改，避免破坏凭据与依赖方的绑定。

### 查看 Passkey 信息

详情页可以查看：

- 依赖方 ID 与名称；
- 用户名与显示名称；
- 是否发现凭据 / 允许备份；
- 签名计数器（`sign_count`）；
- 最近使用时间（浏览器完成登录断言后更新）；
- 创建与更新时间。

## 从网页注册 Passkey

这是最常见的方式：

1. 先完成 [扩展与本机桥接安装](/guide/browser-extension)；
2. 打开支持 Passkey 的网站；
3. 点击「注册通行密钥」/「创建 Passkey」/「使用 Passkey」；
4. 网页调用 `navigator.credentials.create()` 时，Keyseal 扩展在页面上弹出授权窗口；
5. 如果保险库已锁定，先输入主密码解锁；
6. 核对网站与账号后点击「创建通行密钥」；
7. 完成后，网站会收到标准 WebAuthn 注册结果，Keyseal 保险库的「通行密钥」分类会新增一条记录。

如果不想使用 Keyseal，点击「使用系统通行密钥」可交给浏览器内置认证器处理；点击「取消」或按 Esc 会让网页收到 `NotAllowedError`。

## 从网页使用 Passkey 登录

1. 打开已注册 Passkey 的网站；
2. 点击「使用通行密钥登录」；
3. 网页调用 `navigator.credentials.get()` 时弹出 Keyseal 窗口；
4. 若保险库未解锁，先输入主密码；
5. 在列表中选择要使用的 Passkey（默认第一条）；
6. 点击「使用所选通行密钥」；
7. 完成后网站验证签名，Keyseal 会更新签名计数与最近使用时间。

完整细节与安全校验见 [Passkey 自动填充](/guide/passkey-autofill)。

## 导出与导入 `.passkey.json`

### 导出

1. 打开 Passkey 条目详情；
2. 点击「导出通行密钥」；
3. 阅读警告并确认；
4. 选择保存位置（扩展名 `.json`）。

导出文件包含**未加密的 P-256 私钥**、credential ID、user handle、依赖方信息与元数据。任何得到该文件的人都可以冒充此 Passkey。

### 导入

- 在「新建项目」弹窗底部点击「导入通行密钥文件…」；
- 或按界面中的导入入口选择 `.json` 文件。

导入时会校验：

- 格式版本；
- 必填字段与 Base64 编码；
- 私钥与 COSE/SPKI 公钥是否一致；
- credential ID 是否已存在（避免重复）；
- `rp_id` 等合法性。

### 使用建议

- 只在迁移设备或备份时导出；
- 导出后尽快导入到目标设备并安全删除 `.json`；
- 不要把 `.passkey.json` 提交到 Git、网盘或聊天工具；
- `.gitignore` 已忽略 `*.passkey.json`，但请仍然手动确认。

## 桌面端与浏览器端的关系

- 桌面端：负责生成、保存、编辑、导入导出、查看签名计数；
- 浏览器扩展：负责拦截 WebAuthn、弹出授权窗口、调用 native host 完成注册/断言；
- Native host：读取本地保险库，校验 `rp_id`，生成/签名并写回保险库。

浏览器注册的 Passkey 会直接出现在桌面端「通行密钥」分类中；桌面端导入/生成的 Passkey 也会出现在浏览器登录选择列表里（需匹配相同 `rp_id`）。

## 限制

- 仅支持 ES256（`alg = -7`）、`none` attestation；
- 仅处理用户显式发起的 `navigator.credentials.create/get`，不接管 `mediation: "conditional"` 的被动自动填充；
- 不支持 WebAuthn 扩展（PRF、largeBlob 等）；
- `userVerification` 在用户输入主密码并点击确认后按已验证处理；
- 不支持跨域 iframe 的 WebAuthn 请求。
