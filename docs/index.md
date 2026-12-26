---
layout: home
title: Keyseal 钥印文档
hero:
  name: Keyseal 钥印
  text: 本地优先的密码保险库
  tagline: Rust + egui 桌面客户端，数据只保存在本机；支持 Windows / macOS / Linux，以及 Chrome / Edge / Brave 浏览器自动填充。
  actions:
    - theme: brand
      text: 快速开始
      link: /guide/getting-started
    - theme: alt
      text: 安装与构建
      link: /guide/installation
    - theme: alt
      text: 浏览器自动填充
      link: /guide/browser-extension
features:
  - title: 本地加密保险库
    details: Argon2id 主密码派生 + XChaCha20-Poly1305 加密，原子写入与 Unix 0600 权限；支持导出 `.keyseal` 并在另一台电脑导入，不含网络同步或遥测。
  - title: 普通密码管理
    details: 网站、用户名、密码、备注、收藏、搜索与分类；一键复制、密码显示与自动清除剪贴板。
  - title: TOTP 与恢复码
    details: 扫描二维码图片、剪贴板识别、粘贴 otpauth:// 链接或手动输入 Base32；支持 SHA1/256/512、6/7/8 位与多周期，实时验证码与恢复码。
  - title: Passkey 通行密钥
    details: 生成 ES256（P-256）WebAuthn 凭据，保存 COSE/SPKI、credential ID 与签名计数；支持编辑、导出 .passkey.json 与导入校验。
  - title: 浏览器自动填充
    details: Manifest V3 扩展 + Rust native host：密码填充、TOTP 实时验证码与页面浮标、Passkey 注册与登录断言，网页标准 WebAuthn 结果对象。
  - title: 跨平台
    details: Windows 支持 Chrome / Edge / Chromium，另有 Windows Credential UI 的 Credential Provider；macOS 支持 Chrome / Edge / Brave / Chromium。
---

<div class="home-screens">
  <figure>
    <img src="/screenshots/lock-dark.png" alt="Keyseal 解锁界面">
    <figcaption>解锁界面</figcaption>
  </figure>
  <figure>
    <img src="/screenshots/main-dark.png" alt="Keyseal 主界面">
    <figcaption>主界面：密码、TOTP、Passkey 与安全笔记</figcaption>
  </figure>
  <figure>
    <img src="/screenshots/browser-autofill.png" alt="浏览器扩展弹窗">
    <figcaption>扩展弹窗：密码与实时 TOTP</figcaption>
  </figure>
  <figure>
    <img src="/screenshots/passkey-overlay.png" alt="网页 Passkey 弹窗">
    <figcaption>网页 Passkey 注册 / 登录弹窗</figcaption>
  </figure>
</div>

## 从这里开始

- 第一次使用：阅读 [项目介绍](/guide/getting-started) 和 [安装与构建](/guide/installation)。
- 想了解浏览器自动填充：直接阅读 [扩展与本机桥接安装](/guide/browser-extension)。
- 准备验收或交付：按 [验收清单](/guide/acceptance) 逐项检查。
- 想继续开发或移植移动端：查看 [架构与代码结构](/dev/architecture) 与 [路线图](/dev/roadmap)。
