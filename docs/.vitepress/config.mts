import { defineConfig } from 'vitepress'

export default defineConfig({
  lang: 'zh-CN',
  title: 'Keyseal 钥印',
  description: '本地优先的密码管理器、TOTP 验证码与 Passkey 通行密钥文档',
  base: process.env.DOCS_BASE || '/',
  cleanUrls: true,
  lastUpdated: true,
  head: [
    ['meta', { name: 'theme-color', content: '#0a84ff' }],
    ['meta', { name: 'og:type', content: 'website' }],
    ['meta', { name: 'og:title', content: 'Keyseal 钥印文档' }],
    ['meta', { name: 'og:description', content: 'Rust + egui 本地密码管理器，支持密码、TOTP、Passkey 与浏览器自动填充。' }]
  ],
  themeConfig: {
    logo: '/logo.svg',
    siteTitle: 'Keyseal 钥印',
    nav: [
      { text: '指南', link: '/guide/getting-started' },
      { text: '安装', link: '/guide/installation' },
      { text: '浏览器填充', link: '/guide/browser-extension' },
      { text: '安全', link: '/guide/security' },
      { text: '开发', link: '/dev/architecture' },
      { text: 'GitHub', link: 'https://github.com/vincent-clan/keyseal' }
    ],
    sidebar: {
      '/guide/': [
        {
          text: '开始使用',
          items: [
            { text: '项目介绍', link: '/guide/getting-started' },
            { text: '安装与构建', link: '/guide/installation' },
            { text: '首次启动与界面导览', link: '/guide/first-run' }
          ]
        },
        {
          text: '核心功能',
          items: [
            { text: '密码管理', link: '/guide/passwords' },
            { text: 'TOTP 验证码与恢复码', link: '/guide/totp' },
            { text: 'Passkey 通行密钥', link: '/guide/passkeys' },
            { text: '安全笔记与密码生成器', link: '/guide/notes-and-generator' }
          ]
        },
        {
          text: '浏览器自动填充',
          items: [
            { text: '扩展与本机桥接安装', link: '/guide/browser-extension' },
            { text: '密码自动填充', link: '/guide/password-autofill' },
            { text: 'TOTP 自动填充', link: '/guide/totp-autofill' },
            { text: 'Passkey 自动填充', link: '/guide/passkey-autofill' }
          ]
        },
        {
          text: '安全与维护',
          items: [
            { text: '备份、恢复与迁移', link: '/guide/backup' },
            { text: '软件更新', link: '/guide/updates' },
            { text: '安全模型与隐私', link: '/guide/security' },
            { text: '平台与浏览器支持', link: '/guide/platform-support' },
            { text: 'Windows Credential Provider', link: '/guide/windows-credential-provider' },
            { text: '常见问题与排错', link: '/guide/troubleshooting' },
            { text: 'FAQ', link: '/guide/faq' },
            { text: '验收清单', link: '/guide/acceptance' }
          ]
        }
      ],
      '/dev/': [
        {
          text: '开发文档',
          items: [
            { text: '架构与代码结构', link: '/dev/architecture' },
            { text: 'Native Host 协议', link: '/dev/native-host-protocol' },
            { text: '构建与测试', link: '/dev/testing' },
            { text: '发布流程与 CI', link: '/dev/release' },
            { text: '文档站开发', link: '/dev/docs' },
            { text: '路线图与移动端扩展', link: '/dev/roadmap' }
          ]
        }
      ]
    },
    outline: {
      level: [2, 3],
      label: '本页目录'
    },
    search: {
      provider: 'local',
      options: {
        translations: {
          button: {
            buttonText: '搜索文档',
            buttonAriaLabel: '搜索文档'
          },
          modal: {
            displayDetails: '显示详情',
            resetButtonTitle: '清除搜索',
            backButtonTitle: '关闭搜索',
            noResultsText: '没有找到相关结果',
            footer: {
              selectText: '选择',
              navigateText: '切换',
              closeText: '关闭'
            }
          }
        }
      }
    },
    docFooter: {
      prev: '上一篇',
      next: '下一篇'
    },
    footer: {
      message: 'Keyseal 文档 · 本地优先，不包含云同步',
      copyright: 'MIT License · vincent-clan/keyseal'
    }
  }
})
