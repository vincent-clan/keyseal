# 软件更新

Keyseal 内置了基于 **GitHub Releases** 的版本更新检测，不需要额外的更新服务器。检测只读取发布元数据，不会自动下载或安装，也不会把保险库、主密码或使用信息发送到任何地方。

## 两个更新通道

| 通道 | 接收的版本 | 适用场景 |
| --- | --- | --- |
| 稳定版（Stable，默认） | 仅正式发布（tag 为纯版本号，例如 `v0.2.0`） | 日常使用 |
| 测试版（Beta） | 正式发布 + 预发布（tag 含 `alpha` 或 `beta`，例如 `v0.2.0-beta.1`） | 想提前体验新功能 |

规则：

- 草稿（Draft）发布永远不会被提示；
- 稳定版通道会忽略所有标记为 Pre-release 或 tag 带 `-alpha`/`-beta` 的发布；
- 测试版通道在所有候选版本中选择版本号最高的一个（按语义化版本比较，`0.2.0` 高于 `0.2.0-rc.1`，`0.2.0-beta.10` 高于 `0.2.0-beta.2`）；
- 只有当远端版本严格高于当前运行版本时才会提示新版本。

## 在客户端里检查更新

1. 解锁保险库；
2. 打开左下角「设置」；
3. 在「软件更新」区域确认当前版本与更新通道；
4. 选择「稳定版」或「测试版」；
5. 点击「检查更新」。

结果说明：

| 状态 | 含义 |
| --- | --- |
| 正在检查更新… | 后台线程正在请求 GitHub Releases API，界面不会卡住 |
| 已是最新版本 | 当前通道没有比本机更新的版本 |
| 发现新版本 x.y.z | 显示版本、发布名称、发布时间、Release Notes 摘要，以及「打开 GitHub Release 页面」链接 |
| 检查更新失败… | 网络错误或 GitHub API 返回错误，界面会给出具体原因 |

> 点击「保存设置」后，更新通道与界面语言才会持久化到 `config.json`；取消设置则恢复原值。

## 私有仓库与访问令牌

`vincent-clan/keyseal` 目前是私有仓库。未认证访问 GitHub Releases API 会返回 `404`（GitHub 对私有资源统一返回 404）。

要启用更新检测，需要在**启动 Keyseal 之前**设置环境变量 `KEYSEAL_GITHUB_TOKEN`，这是一个具有该仓库 `Contents: Read` 权限的 GitHub Personal Access Token（fine-grained token 或 classic token 的 `repo` 权限均可）：

**Windows（PowerShell，仅当前会话）**

```powershell
$env:KEYSEAL_GITHUB_TOKEN = "ghp_xxxxxxxxxxxxxxxxxxxx"
.\target\release\keyseal.exe
```

**Windows（持久化到用户环境变量）**

```powershell
[Environment]::SetEnvironmentVariable("KEYSEAL_GITHUB_TOKEN", "ghp_xxxxxxxxxxxxxxxxxxxx", "User")
```

设置后需要重新打开终端或注销重登，再启动 Keyseal。

**macOS / Linux（bash / zsh）**

```bash
export KEYSEAL_GITHUB_TOKEN="ghp_xxxxxxxxxxxxxxxxxxxx"
./target/release/keyseal
```

也可以写入 shell 配置文件（`~/.bashrc`、`~/.zshrc`），或在 macOS 上放到 `~/.config/keyseal/env` 后由启动脚本读取。

注意：

- Token 只从进程环境读取，**不会写入保险库或 `config.json`**；
- Token 只用于请求 `https://api.github.com/repos/vincent-clan/keyseal/releases`；
- 仓库改成公开之后，可以不设置 Token 直接检查更新；
- 如果看到「GitHub 认证失败（HTTP 401）」或「无法访问发布信息（HTTP 404）」，优先检查 Token 是否过期、是否包含该私有仓库的读取权限。

## 下载并升级

客户端只负责提示，不会静默替换可执行文件。收到新版本提示后：

1. 点击「打开 GitHub Release 页面」；
2. 下载与当前平台、架构匹配的压缩包；
   - Windows x64：`keyseal-<version>-windows-x64.zip`
   - macOS Universal（Apple Silicon + Intel）：`keyseal-<version>-macos-universal.tar.gz`
   - Linux x64：`keyseal-<version>-linux-x64.tar.gz`
3. 解压压缩包；二进制位于解压目录的 `target/release/` 下（Windows 为 `target\release\keyseal.exe`），替换旧的 `keyseal` 可执行文件；
4. 如使用浏览器自动填充，一并更新解压目录 `target/release/` 中的 `keyseal-native-host`，然后在解压目录运行安装脚本：
   - Windows：`powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1`
   - macOS：`./packaging/macos/install-native-host.sh`
   - 安装脚本按仓库目录结构查找 `target/release/keyseal-native-host*`，因此请保持压缩包目录结构，或在解压目录内执行；
5. 如需系统凭据提供程序（仅 Windows），使用新压缩包里的 `target\release\keyseal_win_provider.dll`，并以管理员 PowerShell 重新运行 `packaging\windows\install-credential-provider.ps1`；
6. 保险库文件（`vault.keyseal`）与主密码保持不变，升级后直接解锁即可。

## 常见问题

### 检查更新一直失败 / 超时

- 确认本机能通过 HTTPS 访问 `api.github.com`；
- 代理环境下设置系统代理或 `HTTPS_PROXY`；
- 检查系统时间是否正确（TLS 握手依赖时间）；
- 私有仓库必须设置 `KEYSEAL_GITHUB_TOKEN`。

### 稳定版通道看不到 alpha / beta

这是预期行为。切换到「测试版」通道后再点击「检查更新」。注意通道只在点击「保存设置」后生效并写入配置文件。

### 我打了新 tag，但客户端没有提示

确认 tag 符合约定，并且 GitHub Actions 的对应 workflow 已经成功发布 Release：

- 稳定版：`v0.2.0`（纯 `v<major>.<minor>.<patch>`）
- 预发布：`v0.2.0-alpha.1`、`v0.2.0-beta.2` 等包含 `alpha` / `beta` 的 tag

同时 `Cargo.toml` 中的 workspace `version` 必须与 tag 的基础版本一致（例如 tag `v0.2.0-beta.1` 对应 `version = "0.2.0"`）。详见 [发布流程](/dev/release)。
