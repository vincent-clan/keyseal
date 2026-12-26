# 验收清单

按本文逐项检查桌面端、浏览器自动填充与安全边界。

## 1. 构建与自动化检查

```bash
cargo check --workspace
cargo test -p keyseal-core
cargo test -p keyseal-native-host
cargo build --release -p keyseal-desktop -p keyseal-native-host
```

预期：

- `keyseal-core`：26 个测试通过（Argon2 / 保险库往返 / 篡改检测 / 改密 / RFC 6238 / 二维码 / Passkey / 生成器）；
- `keyseal-native-host`：7 个测试通过（URL 匹配 + 协议：解锁 / 搜索 / 读取 / TOTP / Passkey / 锁定 / 热刷新）；
- `cargo check --workspace` 在 Windows、macOS、Linux 均应通过（Windows Credential Provider 在非 Windows 为空库）。

Windows 额外检查：

```powershell
cargo test -p keyseal-win-provider
```

## 2. 桌面端

### 启动与首次创建

- [ ] 启动 `keyseal`，看到创建主密码界面；
- [ ] 少于 8 位主密码被拒绝；
- [ ] 两次输入不一致被拒绝；
- [ ] 创建成功后进入主界面，数据目录生成 `vault.keyseal`；
- [ ] macOS / Linux 上文件权限为 `0600`。

### 密码与生成器

- [ ] 点击「新建项目 → 密码」，填写标题、网站、用户名、密码、备注并保存；
- [ ] 列表中显示新条目，搜索标题 / 用户名 / 网址可以找到；
- [ ] 密码默认遮蔽，点击眼睛可显示；
- [ ] 复制密码 / 用户名 / 网站成功写入剪贴板；
- [ ] 打开密码生成器，调整长度与字符类型、重新生成，保证每类启用字符至少出现一个；
- [ ] 收藏条目后出现在「收藏」分类。

### TOTP 与恢复码

- [ ] 打开密码条目，点击「添加双重验证（TOTP）」；
- [ ] 选择二维码图片或粘贴 `otpauth://` 链接，自动填充签发方/账号/算法/位数/周期；
- [ ] 保存后列表与详情实时显示验证码和倒计时，到期自动刷新；
- [ ] 点击「生成 10 个备用码」并保存，恢复码区域显示 10 条；
- [ ] 恢复码可显示/隐藏、逐条复制、复制全部；
- [ ] 二维码展示/迁移入口可用。

### Passkey

- [ ] 新建项目 → 通行密钥，填写 `rp_id`（如 `localhost` 或 `example.com`）、用户名、名称并保存；
- [ ] 详情显示依赖方、用户信息、签名计数器；
- [ ] 编辑标题/用户名/备注并保存，`rp_id` 不可更改；
- [ ] 点击「导出通行密钥」，出现明文私钥警告，确认后导出 `.passkey.json`；
- [ ] 通过「导入通行密钥文件…」导入文件，重复 credential ID 被拒绝；
- [ ] 导入后条目可正常显示。

### 安全笔记与设置

- [ ] 新建安全笔记并保存，搜索可找到；
- [ ] 切换主题：跟随系统 / 浅色 / 深色；
- [ ] 修改自动锁定时间并保存；
- [ ] 修改剪贴板清除时间并保存；
- [ ] 点击「立即锁定」，回到解锁界面；
- [ ] 等待自动锁定，确认自动锁定并清除内存密钥；
- [ ] 更改主密码后，旧主密码无法解锁，新主密码可以解锁；
- [ ] 设置 →「导出保险库文件…」成功导出；
- [ ] 在另一台电脑/隔离数据目录通过「导入保险库…」导入导出的 `.keyseal`，输入相同主密码可解锁并看到相同条目；
- [ ] 重启程序，错误主密码失败，正确主密码解锁后条目、TOTP、Passkey、恢复码与设置仍在。

## 3. 浏览器自动填充

### 安装与基础

- [ ] 构建 `keyseal-native-host`；
- [ ] 运行对应平台安装脚本（Windows / macOS；macOS 需先启动一次目标浏览器以创建数据目录）；
- [ ] 在目标浏览器（Windows：Chrome / Edge / Chromium；macOS：Chrome / Edge / Brave / Chromium）加载 `browser-extension`；
- [ ] 确认扩展 ID 为 `iomnddeakpgnkboildmogmldncidocfj`；
- [ ] 点击工具栏 Keyseal 图标，显示解锁界面；
- [ ] 错误主密码有明确错误提示；
- [ ] 正确主密码解锁后显示当前网站条目与实时 TOTP。

### 密码填充

- [ ] 打开匹配网站（可用本地验收页），点击条目「填充」；
- [ ] 用户名与密码写入表单并触发 `input`/`change`；
- [ ] 条目带 TOTP 且页面有 OTP 输入框时，同时填入当前验证码；
- [ ] 页面没有密码框时有合理错误提示；
- [ ] 搜索框可搜索整个保险库，不受当前域名限制；
- [ ] 点击「锁定」后，再次填充要求重新输入主密码。

### TOTP 填充

- [ ] 弹窗条目行显示当前验证码与倒计时，到期刷新；
- [ ] 点击「验证码」只填 OTP；
- [ ] 纯 TOTP 条目只显示「验证码」按钮；
- [ ] 聚焦页面 OTP 输入框后右下角出现 Keyseal 浮标；
- [ ] 点击浮标「填充验证码」成功填入单个 OTP 输入框；
- [ ] 在 6 个单字符分格输入框页面，逐格填入正确数字；
- [ ] 未解锁或域名不匹配时不出现浮标。

### Passkey 注册与登录

- [ ] 在支持 WebAuthn 的页面点击注册通行密钥；
- [ ] 锁定态出现解锁输入，解锁后显示网站与账号确认；
- [ ] 点击「创建通行密钥」，网页收到 `PublicKeyCredential`（`webauthn.create`）；
- [ ] 桌面端「通行密钥」分类新增该条目；
- [ ] 点击「使用通行密钥登录」，选择条目并确认；
- [ ] 网页收到 `webauthn.get` 断言：`rpIdHash` 正确、`flags` 包含 UP+UV、签名计数递增；
- [ ] 网页/服务端可验证 ES256 签名；
- [ ] 桌面端条目签名计数器递增、最近使用时间更新；
- [ ] 点击「使用系统通行密钥」可回退浏览器认证器；
- [ ] 取消 / Esc 返回 `NotAllowedError`。

### 安全边界

- [ ] 页面伪造 `rp.id = "evil.example"` 时返回 `SecurityError`，且不弹授权浮层；
- [ ] 弹窗使用 closed shadow root，页面脚本无法读取主密码输入；
- [ ] 内容脚本不能调用 `find` / `get` 读取密码；
- [ ] `evilgithub.com`、`github.com.evil.test` 不会匹配 `github.com` 的条目；
- [ ] 手动锁定后 native host 丢弃会话，TOTP/密码/Passkey 请求返回 `locked`；
- [ ] 桌面端修改保险库后，桥接能重新读取；修改主密码后桥接要求重新解锁。

## 4. 本地验收页

```bash
python3 -m http.server 8123 --bind 127.0.0.1 --directory packaging/macos
```

访问 `http://localhost:8123/acceptance-test.html`，在 Keyseal 中创建：

- 密码条目：网站 `http://localhost:8123`，用户名/密码任意，添加 TOTP 测试密钥；
- 可选 Passkey：网站标识 `localhost`。

验证完成后可删除测试保险库与 `config.json`，恢复首次启动状态。

## 5. Windows Credential Provider（可选）

需要管理员 PowerShell：

```powershell
cargo build --release -p keyseal-win-provider
powershell -ExecutionPolicy Bypass -File packaging\windows\install-credential-provider.ps1
cargo run --release -p keyseal-cred-demo
```

- [ ] Credential UI 中出现 Keyseal 磁贴；
- [ ] 输入主密码可解锁保险库；
- [ ] 下拉选择条目并「使用凭据」，打印正确用户名与密码；
- [ ] 错误主密码有提示；
- [ ] 运行 `uninstall-credential-provider.ps1` 可卸载。

## 6. 卸载检查

- [ ] Windows `uninstall-native-host.ps1` / macOS `uninstall-native-host.sh` 移除 manifest 与二进制；
- [ ] 卸载不会删除 `vault.keyseal`；
- [ ] Windows `uninstall-credential-provider.ps1` 移除 Provider；
- [ ] 浏览器扩展管理页移除扩展。

## 7. 文档站

```bash
cd docs
bun install
bun run docs:build
bun run docs:preview
```

- [ ] 文档站构建无死链错误；
- [ ] 首页、指南、开发文档可以正常打开；
- [ ] 搜索框可搜索文档内容。
