# 文档站开发

Keyseal 用户与开发文档使用 VitePress 构建，源文件位于 `docs/`。

## 本地运行

环境要求：Bun 1.2+（本项目验证使用 Bun 1.4.4）。

如果尚未安装 Bun：

```bash
# macOS / Linux
curl -fsSL https://bun.sh/install | bash

# Windows PowerShell
powershell -c "irm bun.sh/install.ps1 | iex"

bun --version
```

安装文档依赖并启动开发服务器：

```bash
cd docs
bun install
bun run docs:dev
```

默认开发地址由 VitePress 输出（通常为 `http://localhost:5173`）。修改 Markdown 或 `.vitepress/config.mts` 后会自动热更新。

## 构建与预览

```bash
cd docs
bun run docs:build
bun run docs:preview
```

静态产物输出到 `docs/.vitepress/dist/`，预览服务器会展示生产构建结果。

如果需要部署到子路径（例如 GitHub Pages 的 `/keyseal/`）：

```bash
DOCS_BASE=/keyseal/ bun run docs:build
```

`DOCS_BASE` 会写入 VitePress 的 `base`。

## 目录结构

```text
docs/
├── index.md                     # 首页
├── guide/                       # 用户指南
│   ├── getting-started.md
│   ├── installation.md
│   ├── first-run.md
│   ├── passwords.md
│   ├── totp.md
│   ├── passkeys.md
│   ├── notes-and-generator.md
│   ├── browser-extension.md
│   ├── password-autofill.md
│   ├── totp-autofill.md
│   ├── passkey-autofill.md
│   ├── backup.md
│   ├── security.md
│   ├── platform-support.md
│   ├── windows-credential-provider.md
│   ├── troubleshooting.md
│   ├── faq.md
│   └── acceptance.md
├── dev/                         # 开发文档
│   ├── architecture.md
│   ├── native-host-protocol.md
│   ├── testing.md
│   ├── docs.md
│   └── roadmap.md
├── screenshots/                 # README 引用的截图
├── public/
│   ├── logo.svg
│   └── screenshots/             # 文档站静态截图（与 docs/screenshots 同步）
└── .vitepress/
    ├── config.mts               # 导航、侧边栏、搜索、站点配置
    └── theme/
        ├── index.ts
        └── custom.css
```

## 新增页面

1. 在 `docs/guide/` 或 `docs/dev/` 新建 `.md`；
2. 在 `docs/.vitepress/config.mts` 对应 `sidebar` 中添加 `{ text, link }`；
3. 使用站内绝对路径链接，例如 `[安装](/guide/installation)`；
4. 运行 `bun run docs:build` 检查死链与构建错误。

## 图片

- 文档站图片放在 `docs/public/screenshots/`，Markdown 中用 `/screenshots/文件名.png` 引用；
- 根目录 `README.md` 使用 `docs/screenshots/en/`（英文界面截图），`README.zh-CN.md` 使用 `docs/screenshots/`（中文界面截图）；
- 不要在图片中包含真实账号、密码、主密码、TOTP 密钥、恢复码或 Passkey 私钥。

## 写作约定

- 使用简体中文，命令/文件名/产品名保留英文原文；
- 安装步骤必须给出完整命令、预期结果与常见错误；
- 浏览器自动填充明确区分 Windows（Chrome / Edge / Chromium）、macOS（Chrome / Edge / Brave / Chromium）与 Linux（暂无安装脚本）；
- 不把未验证平台写成“已验证”；未测试内容标注限制；
- 不展示真实敏感数据；
- 每个功能页至少包含：前提、操作步骤、结果确认、限制或排错。

## 站点配置

- `themeConfig.search.provider = 'local'`：内置本地搜索；
- `themeConfig.sidebar`：指南与开发文档分组；
- `cleanUrls: true`：生成无 `.html` 后缀的路径；
- `lastUpdated: true`：显示最后更新时间；
- 自定义样式：`docs/.vitepress/theme/custom.css`（品牌色、表格、图片圆角、首页截图网格）。
