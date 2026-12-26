# 常见问题与排错

按现象查找问题。

## 构建阶段

### 找不到稳定版 Rust / 工具链过旧

确认版本满足 1.95+：

```bash
rustc --version
cargo --version
rustup update stable
```

### Windows 链接失败、提示找不到 `link.exe`

安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载，包含 MSVC 与 Windows SDK；重新打开终端后重试。

### macOS 提示 `xcrun: error` 或找不到 SDK

```bash
xcode-select --install
```

完成安装后重试。

### Linux 编译报缺少 `xkbcommon` / `wayland` / `gtk`

安装安装章节中的开发库后运行 `cargo clean && cargo build -p keyseal-desktop`。

### `crates.io` 下载失败

检查网络与代理；可配置可用的 crates.io 镜像；不要修改 `Cargo.lock` 的依赖版本。

## 桌面端启动与解锁

### 第一次启动没有显示创建主密码

可能已经找到 `config.json` 中记录的旧保险库路径。检查数据目录是否存在 `vault.keyseal`，或点击「打开其他保险库…」选择文件。

### 解锁提示主密码不正确

- 确认大小写、输入法、Caps Lock；
- 确认打开的是正确的保险库文件（如果使用过「打开其他保险库…」）；
- 如果保险库文件被修改或损坏，也会统一提示失败；尝试从备份恢复；
- 主密码无法找回。

### 忘记主密码

无法恢复。请从备份恢复，或在确认无法解锁后新建保险库（原数据将无法读取）。

### 修改主密码后浏览器填充提示需要重新解锁

这是预期行为：native host 检测到主密码变更后会使旧会话失效，在扩展弹窗重新输入新主密码即可。

### 自动锁定太快或太慢

打开「设置 → 自动锁定」，按需修改为 1 / 5 / 15 / 30 / 60 分钟或从不。

### 剪贴板没有清空

- 确认「设置 → 剪贴板自动清除」未设为「从不」；
- 自动清除只会清空仍等于本次复制内容的值；如果你后来复制了其他内容，不会覆盖；
- 某些系统/远程桌面环境可能延迟剪贴板事件。

## TOTP

### 二维码无法识别

- 确认图片清晰、包含完整二维码；
- 确认是 `otpauth://totp/...` 类型；
- 支持 PNG / JPEG / WebP / BMP / GIF 静态图片；不要使用动图或过小截图；
- 可改用粘贴 `otpauth://` 链接或手动 Base32 密钥。

### 生成的验证码与网站不一致

依次检查：

1. 系统时间是否准确（建议开启自动校时）；
2. 哈希算法（SHA1 / SHA256 / SHA512）；
3. 位数（6 / 7 / 8）；
4. 刷新周期（15 / 30 / 60 / 120 秒）；
5. Base32 密钥是否完整（注意不要漏掉等号或空格）；
6. 网站是否已经重新生成过密钥。

### 中文输入法导致密钥错误

在「密钥（Base32）」输入框使用英文输入法，确保只包含 A–Z、2–7 与可选等号。

## 浏览器自动填充

### 扩展弹窗提示本地桥接不可用

按平台排查：

**Windows**

- 是否运行了 `packaging\windows\install-native-host.ps1`？
- 检查目标文件是否存在：
  - `%LOCALAPPDATA%\Keyseal\bin\keyseal-native-host.exe`
  - `%LOCALAPPDATA%\Keyseal\native-host\com.keyseal.native.json`
- 检查注册表项 `HKCU\Software\Google\Chrome\NativeMessagingHosts\com.keyseal.native`（或 Edge / Chromium）；
- 在 `chrome://extensions` 确认扩展 ID 是 `iomnddeakpgnkboildmogmldncidocfj`。

**macOS**

- 是否在系统「终端」运行了 `./packaging/macos/install-native-host.sh`？
- 检查已安装二进制与对应浏览器 manifest：
  - `~/Library/Application Support/Keyseal/bin/keyseal-native-host`
  - Chrome：`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.keyseal.native.json`
  - Edge：`~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/com.keyseal.native.json`
  - Chromium：`~/Library/Application Support/Chromium/NativeMessagingHosts/com.keyseal.native.json`
  - Brave：`~/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts/com.keyseal.native.json`
- 如果脚本提示某个浏览器被跳过，请先启动一次该浏览器（打开窗口后退出），再重新运行 `./packaging/macos/install-native-host.sh`。

通用步骤：

1. 重新运行安装脚本；
2. 在扩展管理页点击「重新加载」；
3. 完全关闭并重新打开浏览器；
4. 刷新目标页面。

### 扩展加载后没有看到密码条目

- 点击「解锁」输入主密码；
- 确认条目在桌面端有非空密码或 TOTP；
- 确认条目的**网站**字段与当前标签页域名匹配；
- 尝试在搜索框输入标题/用户名搜索整个保险库；
- 确认当前标签页是 http/https 页面，而不是 `chrome://`、`about:`、扩展页或新标签页。

### 点击「填充」提示没有找到密码输入框

- 确认登录框已经加载完成；
- 确认登录框不是位于 iframe 中（当前只处理顶层页面）；
- 页面可能使用隐藏的重复密码框或自定义组件，尝试先点击页面输入框；
- 刷新页面后重试。

### 填写了但不提交 / 网站没反应

某些框架（React、Vue 等）监听特定事件或需要用户交互。Keyseal 会派发 `input` 与 `change`，但个别网站仍需要手动点击登录按钮。可尝试先点击输入框，再填充。

### TOTP 浮标不出现

- 保险库必须已解锁（先通过扩展弹窗输入主密码）；
- 当前网站域名要匹配带 TOTP 的条目；
- 焦点必须落在可识别的 OTP 输入框上；
- 确认页面是顶层文档；
- 刷新页面后重试。

### Passkey 弹窗没有出现

- 网页必须在顶层页面调用标准 `navigator.credentials.create/get`；
- 网站如果只支持其它算法（非 ES256），会返回 `NotSupportedError`；
- 确认扩展已重载、页面已刷新；
- 如果网页在 iframe 内，当前不会接管。

### Passkey 提示网站标识不匹配

扩展会校验 `rp.id` 是否匹配当前页面域名。请检查网站是否配置了错误域名；这是安全保护，不是 bug。

### macOS 能用 Edge / Brave 吗？

可以。macOS 安装脚本支持 Chrome、Edge、Brave 与 Chromium。首次使用前请启动一次目标浏览器，再运行 `./packaging/macos/install-native-host.sh`；在对应扩展管理页加载 `browser-extension` 即可。Windows 目前脚本支持 Chrome / Edge / Chromium，暂未注册 Brave。

### 修改扩展文件后不生效

1. 打开 `chrome://extensions`；
2. 找到 Keyseal，点击「重新加载」；
3. 刷新所有已打开的目标网页；
4. 如仍无效，完全退出并重新打开浏览器；
5. 如果改动了 `manifest.json` 的 `key`，扩展 ID 会变化，必须重新运行 native host 安装脚本。

### Linux 能使用浏览器填充吗？

桌面端可以在 Linux 构建运行；目前没有提供 Linux native host 安装脚本。可参考 macOS manifest 手动配置 Chromium 用户目录，但属于未正式验证方案。

## Windows Credential Provider

### CredUI 里没有 Keyseal 磁贴

- 确认使用**管理员** 64 位 PowerShell 运行了 `install-credential-provider.ps1`；
- 确认 `%ProgramFiles%\Keyseal\keyseal-win-provider.dll` 存在；
- 重启调用 CredUI 的应用程序；
- 运行 `cargo run --release -p keyseal-cred-demo` 再次检查。

### 安装脚本提示需要管理员权限

右键 PowerShell 选择「以管理员身份运行」，再执行脚本。

## 数据与备份

### 误删除条目

当前没有回收站；删除不可撤销。检查是否有导出的保险库文件可以恢复。请在删除前确认备份。

### 保险库文件损坏

尝试从备份恢复。不要手工编辑 `.keyseal` 文件；篡改会导致 AEAD 解密失败。

### 浏览器桥接与桌面端数据不同步

- 两者都读写同一个 `vault.keyseal` 文件；
- 确认没有设置不同的 `KEYSEAL_DATA_DIR`；
- 桌面端修改后，桥接会检测文件 mtime 重新读取；
- 浏览器会话解锁后，如果桌面端改密码，桥接会要求重新解锁；
- 关闭桌面端/浏览器不会丢失数据，但写入需要文件权限。

## 诊断信息收集

提交问题时请提供：

- 操作系统版本与架构；
- `rustc --version`；
- `cargo build` 完整错误输出；
- 扩展版本与 ID（`chrome://extensions`）；
- native host manifest 文件内容（**不包含秘密**）；
- 复现步骤与预期/实际结果。

**不要提供**：主密码、`vault.keyseal`、TOTP 密钥、恢复码、`.passkey.json`、任何真实登录凭据。
