# 扩展与本机桥接安装

浏览器自动填充由两部分组成：

1. `browser-extension/`：Manifest V3 扩展，负责弹窗、页面填充、TOTP 浮标、WebAuthn 接管；
2. `keyseal-native-host`：Rust 本机桥接，通过 Chrome Native Messaging（stdin/stdout 4 字节小端长度前缀 JSON）读取本地保险库。

两者通过 Chrome Native Messaging 的 `com.keyseal.native` 通信。扩展固定 ID：`iomnddeakpgnkboildmogmldncidocfj`。

## 平台支持

| 平台 | 浏览器支持 | 安装脚本 |
| --- | --- | --- |
| Windows | Chrome / Edge / Chromium | `packaging\windows\install-native-host.ps1` |
| macOS | Chrome / Edge / Brave / Chromium（Edge、Brave 已端到端验证） | `packaging/macos/install-native-host.sh` |
| Linux | 暂无安装脚本 | — |

## 准备工作

1. 先构建桌面端并创建保险库（见 [安装与构建](/guide/installation) 与 [首次启动](/guide/first-run)）；
2. 保险库中至少有一个密码条目并填写网站地址，或一个 Passkey 条目；
3. 构建 native host：

```bash
cargo build --release -p keyseal-native-host
```

## Windows 安装

### 1. 安装本机桥接

在仓库根目录打开 PowerShell：

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1
```

脚本会：

- 把 `target\release\keyseal-native-host.exe` 复制到 `%LOCALAPPDATA%\Keyseal\bin\keyseal-native-host.exe`；
- 在 `%LOCALAPPDATA%\Keyseal\native-host\com.keyseal.native.json` 写出 manifest；
- 写入当前用户注册表（无需管理员权限）：
  - `HKCU\Software\Google\Chrome\NativeMessagingHosts\com.keyseal.native`
  - `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.keyseal.native`
  - `HKCU\Software\Chromium\NativeMessagingHosts\com.keyseal.native`
- 根据 `browser-extension/manifest.json` 的固定 `key` 计算扩展 ID，并写入 `allowed_origins`。

可用 `debug` 配置：

```powershell
cargo build -p keyseal-native-host
powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1 -Configuration debug
```

### 2. 加载扩展

1. 打开 Chrome：`chrome://extensions`；Edge：`edge://extensions`；
2. 打开右上角「开发者模式」；
3. 点击「加载已解压的扩展程序」；
4. 选择仓库中的 `browser-extension` 目录；
5. 确认扩展 ID 为 `iomnddeakpgnkboildmogmldncidocfj`。

> 加载未打包扩展时，请选择仓库的 `browser-extension` 目录本身，不要选择其子目录。

## macOS 安装

macOS 支持 **Google Chrome、Microsoft Edge、Chromium、Brave**（Edge 159 与 Brave 1.101 已完成端到端验证；Chrome 使用 Chrome for Testing 159 验证；Chromium 使用相同 manifest 布局）。

### 1. 启动一次目标浏览器

macOS 的应用数据保护可能拒绝从终端创建尚未启动过的浏览器顶层 `Application Support` 目录。**请先打开一次要使用的浏览器（例如 Edge 或 Brave，看到窗口即可），再退出该浏览器。**

### 2. 安装本机桥接

在**系统「终端」**中运行：

```bash
cd /path/to/keyseal
cargo build --release -p keyseal-native-host
./packaging/macos/install-native-host.sh
```

脚本会：

- 把可执行文件安装到 `~/Library/Application Support/Keyseal/bin/keyseal-native-host`（`chmod 0755`）；
- 计算扩展 ID，并为各浏览器写入用户级 manifest（`name: "com.keyseal.native"`、`allowed_origins` 指向固定扩展 ID、`path` 指向已安装二进制）：
  - Google Chrome：`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.keyseal.native.json`
  - Microsoft Edge：`~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/com.keyseal.native.json`
  - Chromium：`~/Library/Application Support/Chromium/NativeMessagingHosts/com.keyseal.native.json`
  - Brave：`~/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts/com.keyseal.native.json`
- 不修改保险库文件；某个浏览器数据目录未就绪时会单独跳过并提示，不影响其他浏览器。

可选参数：

```bash
./packaging/macos/install-native-host.sh --configuration debug
KEYSEAL_NATIVE_HOST_BIN=/path/to/keyseal-native-host ./packaging/macos/install-native-host.sh
```

> 如果输出中某个浏览器显示「跳过：无法创建 …」，请先启动一次该浏览器并退出，然后重新运行安装脚本。脚本不会修改系统级 `/Library` 目录或浏览器内部数据。

### 3. 加载扩展

1. 打开目标浏览器的扩展管理页：Chrome / Chromium：`chrome://extensions`；Edge：`edge://extensions`；Brave：`brave://extensions`；
2. 开启「开发者模式」；
3. 点击「加载已解压的扩展程序」；
4. 选择仓库的 `browser-extension` 目录；
5. 确认扩展 ID 为 `iomnddeakpgnkboildmogmldncidocfj`。

## 验证安装

### 在浏览器中验证

1. 打开存在登录表单的网页（或本地验收页，见下文）；
2. 点击浏览器工具栏的 Keyseal 图标；
3. 弹窗应显示「解锁保险库」或当前网站条目；如果提示本地桥接不可用，检查安装脚本输出、manifest 路径和扩展 ID；
4. 输入主密码解锁，应能看到当前域名匹配的条目或搜索整个保险库。

### 本地验收页

仓库提供本地测试页，不依赖外网：

```bash
# macOS / Linux / Windows Git Bash
python3 -m http.server 8123 --bind 127.0.0.1 --directory packaging/macos
```

浏览器访问：

```text
http://localhost:8123/acceptance-test.html
```

Windows 也可以使用 PowerShell 启动一个静态服务器，或使用任意本地 HTTP 服务器指向 `packaging/macos` 目录。

然后在 Keyseal 新建测试条目：

- 网站：`http://localhost:8123`
- 用户名 / 密码：任意测试值
- TOTP：可添加测试密钥（例如 `JBSWY3DPEHPK3PXP`，SHA1、6 位、30 秒）
- Passkey：网站标识填 `localhost`

再按 [验收清单](/guide/acceptance) 检查密码、TOTP、Passkey。

## 扩展结构

| 文件 | 作用 |
| --- | --- |
| `manifest.json` | Manifest V3 配置、固定扩展 `key`、权限与内容脚本声明 |
| `popup.html` / `popup.css` / `popup.js` | 工具栏弹窗：解锁、当前网站匹配、搜索、实时 TOTP、填充按钮 |
| `background.js` | Service worker：`com.keyseal.native` 长连接、方法白名单、发送者来源校验（`sender.url` 与 `rp_id`） |
| `page.js` | 页面主世界（MAIN）在 `document_start` 拦截 `navigator.credentials.create/get` |
| `bridge.js` | 隔离世界：Passkey 授权弹窗（closed shadow root）、解锁/选择/确认、把结果返回页面 |
| `content.js` | 隔离世界：密码/OTP 表单填充与 TOTP 页面浮标 |

扩展权限：

- `nativeMessaging`
- `scripting`
- `http://*/*`、`https://*/*` 主机权限

内容脚本仅在 http/https 顶层页面运行；不处理 iframe。

## 工作方式与安全边界

- 浏览器扩展只与 `com.keyseal.native` 本机进程通信，不发起网络请求；界面语言跟随浏览器语言（中文 / English）；
- 弹窗与 TOTP 浮标不展示密码，只在用户点击「填充」时按条目 ID 读取单个密码；
- 密码/验证码通过本机管道传输，不写入浏览器存储；
- Passkey 授权弹窗位于 closed shadow root，页面脚本无法直接读取主密码输入；
- `rpId` 必须匹配当前页面域名或其后缀，内容脚本只能调用白名单方法；
- native host 解锁会话保存在本机进程内存，浏览器退出、扩展重载或手动锁定时销毁；
- native host 检测保险库文件 mtime，桌面端修改保险库后会重新读取；桌面端更改主密码后需要重新解锁；
- 桌面端和浏览器桥接各自维护解锁会话；使用浏览器填充不需要桌面端窗口保持打开，但保险库文件必须存在。

更完整的安全细节见 [安全模型与隐私](/guide/security)。

## 常见问题

### 弹窗提示本地桥接不可用

检查：

1. 是否已运行对应平台的 native host 安装脚本；
2. 扩展 ID 是否为 `iomnddeakpgnkboildmogmldncidocfj`；
3. Windows 检查 manifest 是否存在于 `%LOCALAPPDATA%\Keyseal\native-host\com.keyseal.native.json`，以及注册表项是否已写入；
4. macOS 检查对应浏览器的 manifest 是否存在：Chrome `Google/Chrome`、Edge `Microsoft Edge`、Chromium、Brave `BraveSoftware/Brave-Browser` 下的 `NativeMessagingHosts/com.keyseal.native.json`；若首次运行安装脚本时浏览器数据目录尚未创建，请先启动一次该浏览器并重跑脚本；
5. 修改扩展文件后，在扩展管理页点击「重新加载」，并刷新已打开的网页。

### 提示找不到保险库

先打开 Keyseal 桌面端创建保险库（或确认当前电脑使用相同数据目录）。如果设置了 `KEYSEAL_DATA_DIR`，浏览器启动时也需要有相同环境；通常建议使用默认数据目录。

### 修改了扩展代码但浏览器没有变化

- 在 `chrome://extensions` 中点击 Keyseal 的「重新加载」；
- 刷新目标网页，确保 `page.js` / `bridge.js` / `content.js` 重新注入；
- 完全关闭并重新打开浏览器，使 native host 进程重新启动。

### 自动填充后页面没有反应

部分网站使用 React / Vue 等框架或自定义输入组件，可能依赖更多事件或重新渲染；Keyseal 会派发 `input` 与 `change` 事件。如果仍不生效：

- 确认页面是顶层文档且密码输入框可见；
- 尝试先点击输入框，再使用弹窗「填充」；
- 对两步验证页面，尝试聚焦 OTP 输入框后使用右下角浮标；
- 查看是否为 iframe 内表单（当前不支持）。

更多排错见 [常见问题与排错](/guide/troubleshooting)。
