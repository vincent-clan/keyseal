# 构建与测试

## 常用命令

```bash
# 全 workspace 检查
cargo check --workspace

# 核心库测试
cargo test -p keyseal-core

# Native host 协议测试
cargo test -p keyseal-native-host

# 桌面端与 native host release 构建
cargo build --release -p keyseal-desktop -p keyseal-native-host

# Windows only
cargo test -p keyseal-win-provider
cargo build --release -p keyseal-win-provider
```

### 当前测试覆盖

| 测试目标 | 数量 / 内容 |
| --- | --- |
| `keyseal-core` | 26 个：Argon2 参数/密钥派生、保险库创建/解锁/往返、篡改检测、改密、RFC 6238 TOTP、二维码、Passkey（生成、注册证明、SPKI、断言验签、导入导出）、生成器 |
| `keyseal-native-host` | 7 个：URL 匹配边界、协议端到端（status/unlock/find/get/lock、错误密码、热刷新、TOTP、TOTP-only 条目、Passkey 注册与断言/签名计数） |
| `keyseal-win-provider` | 3 个单元测试 + 1 个真实 DLL COM 集成测试（仅 Windows） |
| `keyseal-desktop` | 更新检测版本解析/语义化版本比较、稳定版/测试版通道筛选、草稿忽略（6 个，`cargo test -p keyseal-desktop`） |

## 测试数据隔离

不要用真实保险库做测试或 E2E。使用：

```bash
export KEYSEAL_DATA_DIR=/tmp/keyseal-test-data
```

或在测试中通过 `tempfile::tempdir()` 创建临时目录，并把 `KEYSEAL_DATA_DIR` 传给 `keyseal-native-host` 子进程。

Native host 也可以直接用 `KEYSEAL_VAULT_PATH` 指定测试保险库文件。

## 浏览器 E2E 注意事项

- Chrome 137+ 正式版会忽略命令行 `--load-extension`，请使用扩展管理页手动加载，或使用 Chrome for Testing 做自动化测试；
- 未打包扩展的固定 ID 由 `browser-extension/manifest.json` 的 `key` 决定，预期为 `iomnddeakpgnkboildmogmldncidocfj`；
- Chrome for Testing 的 user-data-dir 查找 `NativeMessagingHosts` 的路径可能与正式 Chrome 不同，测试时需在测试 profile 下安装 manifest，并在测试后清理；
- 本地验收页通过 `python3 -m http.server 8123 --bind 127.0.0.1 --directory packaging/macos` 启动；
- 测试地址建议使用 `http://localhost:8123/acceptance-test.html`，条目网站填 `http://localhost:8123`，Passkey `rp_id` 填 `localhost`；
- E2E 结束后关闭测试进程、清理临时 profile、临时保险库与临时 manifest，避免影响正式环境。

## 发布前检查

- `cargo test -p keyseal-desktop`：更新检测版本比较与通道筛选；
- `git tag vX.Y.Z` / `vX.Y.Z-beta.N` 后确认对应 GitHub Actions workflow 成功；
- 私有仓库下用 `KEYSEAL_GITHUB_TOKEN` 验证客户端更新检测；
- 中英文界面截图分别验证（英文截图供 `README.md` 使用）。

## macOS 专项验证

在 macOS arm64 上已验证：

- `cargo check --workspace`；
- `cargo test -p keyseal-core -p keyseal-native-host`（33 passed）；
- `cargo build --release -p keyseal-desktop -p keyseal-native-host`；
- 桌面端启动、中文渲染、保险库 `0600`、密码/TOTP/Passkey、剪贴板自动清除、导出对话框、重启持久化；
- native host 安装/卸载往返与 Chrome / Edge / Chromium / Brave manifest JSON 校验（本机未安装 Chromium 浏览器，Chromium 仅校验 manifest 布局）；
- Chrome for Testing 加载扩展后的密码填充、TOTP 浮标/分格输入、Passkey 注册/登录与伪造 `rpId` 拒绝；
- Edge 159 与 Brave 1.101（隔离 profile + `--load-extension`）完整端到端：native host 解锁/搜索/填充/锁定、TOTP 浮标、Passkey 注册/登录断言、伪造 `rpId` 拒绝、扩展弹窗显示与填充；
- macOS 首次启动目标浏览器后，`install-native-host.sh` 写入 Edge / Brave / Chromium / Chrome 四个用户级 manifest（未启动过的浏览器会被跳过，不阻塞其他浏览器）。

## Windows 专项验证

- `packaging\windows\install-native-host.ps1` 安装到 `%LOCALAPPDATA%\Keyseal` 并写 HKCU 注册表；
- `cargo test -p keyseal-win-provider` 验证 COM 接口与凭据序列化；
- `keyseal-cred-demo` 用于管理员环境下的系统 CredUI 视觉验收。

## 文档站检查

```bash
cd docs
bun install
bun run docs:build
```

构建无死链错误后再运行：

```bash
bun run docs:preview
```

## 提交前建议

1. 确认 `git status` 只包含预期文件；
2. 不要在仓库提交 `vault.keyseal`、`*.keyseal`、`*.keyseal.bak`、`*.passkey.json`；
3. 不提交浏览器测试 profile 或临时 manifest；
4. 不提交 `target/`、`docs/node_modules/`、`docs/.vitepress/cache/`、`docs/.vitepress/dist/`；
5. 渲染/检查文档截图，避免提交过期图片。
