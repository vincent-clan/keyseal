# 安装与构建

Keyseal 目前以源码构建为主，没有提供图形化安装包。下面按平台给出完整步骤。

## 环境要求

| 项目 | 要求 |
| --- | --- |
| Rust | 1.95 或更高（workspace 的 `rust-version` 为 1.95；macOS 已用 Rust 1.100.1 验证） |
| Cargo | 随 Rust 工具链安装 |
| Git | 拉取仓库；私有仓库需要可访问 GitHub 的凭据 |
| 平台构建工具 | Windows：MSVC Build Tools；macOS：Xcode Command Line Tools；Linux：桌面开发库（见下文） |
| Bun | 仅构建本文档站需要，运行桌面端不需要（建议 1.2+，已验证 1.4.4） |

先确认 Rust 工具链：

```bash
rustc --version
cargo --version
```

如果提示找不到 `cargo`，先安装 Rust 工具链：

<details>
<summary>Windows：安装 rustup 与 MSVC Build Tools</summary>

1. 安装 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，勾选「使用 C++ 的桌面开发」工作负载（至少包含 MSVC v143 与 Windows SDK）。
2. 安装 [rustup](https://rustup.rs/)（下载并运行 `rustup-init.exe`），选择默认的 `x86_64-pc-windows-msvc` 工具链。
3. 重新打开 PowerShell，执行 `rustc --version` 和 `cargo --version` 确认。

</details>

<details>
<summary>macOS：安装 Xcode Command Line Tools 与 rustup</summary>

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustc --version
cargo --version
```

macOS 还需要可用的窗口与系统框架环境；若使用自定义网络镜像，可在 `~/.cargo/config.toml` 中配置 crates.io 镜像后再构建。

</details>

<details>
<summary>Linux：安装构建依赖与 rustup</summary>

Debian / Ubuntu 示例：

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev \
  libwayland-dev libx11-dev libxcb1-dev libxrandr-dev libxi-dev \
  libxcursor-dev libgtk-3-dev libudev-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

其他发行版请安装对应的 X11 / Wayland、xkbcommon、GTK3 与 pkg-config 开发包。

</details>

## 获取源码

```bash
git clone git@github.com:vincent-clan/keyseal.git
cd keyseal
```

如果使用 HTTPS：

```bash
git clone https://github.com/vincent-clan/keyseal.git
cd keyseal
```

> 仓库为私有仓库，克隆前需要已登录 GitHub 或配置好 SSH key / PAT。

## 构建并运行桌面端

### 推荐：release 构建

```bash
cargo build --release -p keyseal-desktop
```

构建完成后：

| 平台 | 可执行文件 |
| --- | --- |
| Windows | `target\release\keyseal.exe` |
| macOS / Linux | `target/release/keyseal` |

直接运行：

```powershell
# Windows
.\target\release\keyseal.exe
```

```bash
# macOS / Linux
./target/release/keyseal
```

也可以开发运行（不生成 release 优化）：

```bash
cargo run -p keyseal-desktop
# 或
cargo run --release -p keyseal-desktop
```

首次启动会引导你创建主密码，详见 [首次启动与界面导览](/guide/first-run)。

### 构建浏览器自动填充需要的本机桥接

`keyseal-native-host` 是浏览器扩展调用的 Native Messaging 可执行文件。仅安装桌面端不需要构建它；要启用浏览器自动填充时再构建：

```bash
cargo build --release -p keyseal-native-host
```

产物路径：

| 平台 | 路径 |
| --- | --- |
| Windows | `target\release\keyseal-native-host.exe` |
| macOS / Linux | `target/release/keyseal-native-host` |

构建完成后，按平台运行安装脚本：

- Windows：
  ```powershell
  powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1
  ```
- macOS（Google Chrome / Microsoft Edge / Chromium / Brave）：
  ```bash
  ./packaging/macos/install-native-host.sh
  ```

> macOS 上请先启动一次 Edge / Brave 等目标浏览器再运行安装脚本，使浏览器创建其 `Application Support` 数据目录；未就绪的浏览器会被脚本跳过并提示，之后重跑即可补写。

然后把 `browser-extension/` 作为未打包扩展加载到浏览器。完整步骤见 [扩展与本机桥接安装](/guide/browser-extension)。

### 构建 Windows Credential Provider（仅 Windows）

```powershell
cargo build --release -p keyseal-win-provider
powershell -ExecutionPolicy Bypass -File packaging\windows\install-credential-provider.ps1
```

该安装需要管理员 PowerShell，详见 [Windows Credential Provider](/guide/windows-credential-provider)。macOS / Linux 上 `keyseal-win-provider` 为空库，不影响 `cargo check --workspace` 或桌面端构建。

## 首次启动后数据在哪里

| 平台 | 默认保险库路径 |
| --- | --- |
| Windows | `%USERPROFILE%\Documents\Keyseal\vault.keyseal` |
| macOS | `~/Documents/Keyseal/vault.keyseal` |
| Linux | `~/Documents/Keyseal/vault.keyseal` |

同一目录下还会保存 `config.json`，其中只包含界面主题与上次打开的保险库路径，不包含密码、密钥或 TOTP 密钥。

### 保险库文件图标与双击打开

桌面端启动时会为当前用户注册 `.keyseal` 文件类型（无需管理员权限），让保险库文件显示 Keyseal 图标并支持双击打开：

- Windows：在 `HKCU\Software\Classes` 注册 `.keyseal` 与 `Keyseal.Vault`（图标缓存在 `%LOCALAPPDATA%\Keyseal\keyseal.ico`），并通知资源管理器刷新；
- macOS：为当前保险库文件设置 Finder 自定义图标（`NSWorkspace`，图标保存在文件扩展属性中）；
- Linux：写入 `~/.local/share/mime/packages/keyseal.xml`、hicolor 图标与 `keyseal.desktop`，并调用 `update-mime-database` / `update-desktop-database`。

图标资源位于 `assets/icons/`（`keyseal.ico`、`keyseal-*.png`、`logo.svg`），并已编入桌面端二进制。

可以在「设置 → 文件图标」中点击「取消注册图标」立即移除关联与图标（偏好会保存在 `config.json` 的 `register_file_icon` 中，之后启动不会再次注册）；也可随时点击「重新注册图标」恢复。卸载时对应的清理脚本为：

- Windows：`packaging\windows\uninstall-desktop.ps1`
- macOS：`packaging/macos/uninstall-desktop.sh`（清理 `~/Documents/Keyseal/*.keyseal` 或指定文件的自定义图标）
- Linux：`packaging/linux/uninstall-desktop.sh`

这些脚本只移除文件类型关联、图标与桌面项，不会删除保险库、`config.json` 或浏览器 native host；也可以运行 `keyseal --unregister-file-icon` 完成同样的清理。

### 自定义保险库位置

- 解锁界面点击「打开其他保险库…」，选择已有 `.keyseal` 文件；
- 创建保险库时点击「更改保存位置…」，选择新的保存路径；
- 或设置环境变量 `KEYSEAL_DATA_DIR`：
  ```bash
  KEYSEAL_DATA_DIR=/path/to/keyseal-data ./target/release/keyseal
  ```
  用于便携模式或验收隔离。

## 更新与卸载

### 更新

优先使用 GitHub Release 下载新版压缩包（详见 [软件更新](/guide/updates)），或从源码更新：

```bash
git pull origin main
cargo build --release -p keyseal-desktop
# 如使用浏览器自动填充，同步更新 native host
cargo build --release -p keyseal-native-host
```

macOS 更新 native host 后需要重新运行安装脚本；Windows 也建议重新运行 `install-native-host.ps1`，确保 `%LOCALAPPDATA%\Keyseal\bin\keyseal-native-host.exe` 是最新版本。

### 卸载

1. 关闭 Keyseal 桌面端和浏览器。
2. 备份需要保留的保险库（见 [备份、恢复与迁移](/guide/backup)）。
3. 移除本机桥接：
   - Windows：
     ```powershell
     powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-native-host.ps1
     ```
   - macOS：
     ```bash
     ./packaging/macos/uninstall-native-host.sh
     ```
4. 如安装过 Windows Credential Provider，使用管理员 PowerShell 运行：
   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-credential-provider.ps1
   ```
5. 在浏览器扩展管理页移除 Keyseal 扩展。
6. 清理 `.keyseal` 文件关联与图标（也可在「设置 → 文件图标」中点击「取消注册图标」）：
   - Windows：
     ```powershell
     powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-desktop.ps1
     ```
   - macOS：
     ```bash
     ./packaging/macos/uninstall-desktop.sh
     ```
   - Linux：
     ```bash
     ./packaging/linux/uninstall-desktop.sh
     ```
7. 删除可执行文件；如确认不再需要数据，再手动删除保险库目录（**不可恢复**，请先备份）：
   - Windows：`%USERPROFILE%\Documents\Keyseal\`
   - macOS：`~/Documents/Keyseal/`
   - Linux：`~/Documents/Keyseal/`

卸载脚本不会删除保险库或浏览器扩展。

## 常见构建问题

### 找不到链接器 / `link.exe`（Windows）

安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载，并在新终端中重试。

### Linux 缺少 `xkbcommon` / `wayland` / `gtk` 开发包

按上文安装 `libxkbcommon-dev`、`libwayland-dev`、`libgtk-3-dev` 等依赖后重新运行 `cargo build`。

### macOS 提示找不到命令行工具

运行 `xcode-select --install`，完成安装后重试。

### crates.io 下载缓慢或超时

可在 `~/.cargo/config.toml` 配置可用的 crates.io 镜像，或使用已有代理环境变量后重新构建。

### 编译内存不足

尝试关闭其它应用，或使用 `cargo build -p keyseal-desktop -j 2` 降低并行度。构建 release 时 `lto = "thin"` 会使用更多内存，可先验证 debug 构建。

> 若仍无法解决，请查看 [常见问题与排错](/guide/troubleshooting) 或在仓库提交 issue（不要附带主密码或保险库文件）。
