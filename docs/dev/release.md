# 发布流程与 GitHub Actions

仓库包含两个独立的发布 workflow，都监听 `v*` tag push，通过分类步骤决定是否执行：

| Workflow | 文件 | 触发条件 | 发布类型 |
| --- | --- | --- | --- |
| Stable Release | `.github/workflows/release-stable.yml` | tag 匹配 `^v<major>.<minor>.<patch>$`（不含任何后缀） | 正式 Release，`prerelease: false` |
| Pre-release | `.github/workflows/release-prerelease.yml` | tag 包含 `alpha` 或 `beta`（大小写不敏感），且形如 `v<major>.<minor>.<patch>-...` | Pre-release，`prerelease: true` |

两个 workflow 在不符合自身条件时会跳过构建与发布，不会产生重复 Release。

## 版本号约定

- 构建时通过环境变量 `KEYSEAL_BUILD_VERSION` 把 tag 版本注入桌面端二进制（`crates/keyseal-desktop/build.rs` 生成 `KEYSEAL_VERSION`），因此客户端「设置 → 关于 / 软件更新」显示的是 tag 版本（含 `-alpha.N` / `-beta.N` 后缀）；
- 本地构建未设置该变量时回退到 `Cargo.toml` 的 workspace 版本；
- workflow 会校验 tag 版本与 `Cargo.toml` 的 workspace `version` 一致，不一致则直接失败并提示先升级版本号：
  - 稳定版：`v0.2.0` 对应 `version = "0.2.0"`；
  - 预发布：`v0.2.0-beta.1` 对应 `version = "0.2.0"`（比较基础版本）。

## 构建矩阵与产物

每个 workflow 在以下 runner 上构建 release 二进制：

| Runner | 产物 |
| --- | --- |
| `windows-latest` | `keyseal-<version>-windows-x64.zip`（`target/release/keyseal.exe`、`keyseal-native-host.exe`、`keyseal_win_provider.dll`、安装脚本、扩展、README、LICENSE） |
| `macos-latest` | `keyseal-<version>-macos-universal.tar.gz`（Universal 2 二进制，同时支持 Apple Silicon 与 Intel Mac；包含 `target/release/keyseal`、`keyseal-native-host`、macOS 安装脚本、扩展、README、LICENSE） |
| `ubuntu-latest` | `keyseal-<version>-linux-x64.tar.gz`（`target/release/keyseal`、`keyseal-native-host`、扩展、README、LICENSE） |

> 压缩包保持仓库的相对目录结构（`target/release/`、`packaging/windows/` 或 `packaging/macos/`、`browser-extension/`），这样安装脚本无需修改即可直接使用。
>
> macOS 构建会分别编译 `aarch64-apple-darwin` 与 `x86_64-apple-darwin` 两个目标，再用 `lipo -create` 合并 `keyseal` 和 `keyseal-native-host`，打包前用 `lipo -archs` 校验两个架构都存在。

各 runner 先上传 artifact，最后一个 `release` job 合并全部产物并通过 `softprops/action-gh-release@v2` 创建 Release，自动生成 Release Notes。

## 发布步骤

1. 更新版本号：修改根目录 `Cargo.toml` 中 `[workspace.package] version`；
2. 提交变更并推送 `main`；
3. 创建并推送 tag：

   ```bash
   # 正式版
   git tag v0.2.0
   git push origin v0.2.0

   # 预发布版
   git tag v0.2.0-beta.1
   git push origin v0.2.0-beta.1
   ```

4. 在 GitHub Actions 页面确认对应的 workflow 成功完成；
5. 在 Releases 页面确认发布类型（正式版 / Pre-release）与三个压缩包；
6. 客户端更新检测会立即按通道规则识别新 Release：
   - 正式 Release 同时出现在 Stable 与 Beta 通道；
   - Pre-release 只出现在 Beta 通道。

## 客户端更新检测

桌面端 `crates/keyseal-desktop/src/update.rs` 请求：

```text
GET https://api.github.com/repos/vincent-clan/keyseal/releases?per_page=30
```

- 设置页「软件更新」提供「稳定版 / 测试版」通道选择，保存在 `config.json` 的 `update_channel` 字段；
- 请求在后台线程执行，不阻塞 UI；超时 12 秒；
- 私有仓库需要环境变量 `KEYSEAL_GITHUB_TOKEN`（`Contents: Read`）；公开后可省略；
- 只展示元数据与 Release 页面链接，不自动下载或安装；
- 版本比较遵循语义化版本优先级（数字核心段 + prerelease 标识逐段比较），相关单元测试位于 `update.rs`。

用户侧使用说明见 [软件更新](/guide/updates)。
