# iPaste

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](https://github.com/iPaste-app/iPaste/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![License](https://img.shields.io/badge/license-Apache--2.0-green)](../LICENSE)

iPaste 是一款免费、开源、好用的跨平台剪贴板管理应用。支持 macOS、Windows 和 Linux。

**[下载 iPaste](https://github.com/iPaste-app/iPaste/releases)** · [官网与使用指南](https://ipaste.app/zh-CN/) · [自部署分类同步](sync/README.zh-CN.md)

<details>
<summary>其他语言</summary>

[English](../README.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</details>

![iPaste 剪贴板面板，显示图片的右键菜单](assets/screenshots/zh-CN/clipboard-menu.webp)

## 主要特性

- **剪贴板历史：** 自动记录文本、链接、颜色值、HTML 片段、图片和文件。
- **分类管理：** 常用内容加入分类，可按需切换。分类中的内容独立保存，清理历史后仍可使用。
- **剪贴内容置顶：** 将常用内容固定在剪贴板列表顶部，方便快速取用。
- **追加复制：** 按复制顺序执行多次文本复制并合并成一段文本。
- **图片文字识别（OCR）：** 在 macOS 和 Windows 上识别图片中的文字，并复制所选内容。
- **局域网分享：** 剪贴板和轻文档内容均可在局域网内进行分享。
- **应用中心**
  - **轻文档：** 通过全局快捷键打开贴边文档，随手记录图文，并允许在局域网内快速分享。
  - **身份验证器：** 管理双因素认证账号的全新体验，导入 - 自动刷新 -  打开面板 - 快速粘贴验证码（TOTP）

## 常用快捷键

| 操作 | 默认快捷键 |
| --- | --- |
| 打开剪贴板列表 | `Ctrl / Cmd + Shift + V` |
| 打开应用中心 | `Ctrl / Cmd + Shift + A` |
| 打开身份验证器 | `Ctrl / Cmd + Alt + A` |
| 打开轻文档 | `Ctrl / Cmd + Alt + N` |
| 聚焦搜索 | `Ctrl / Cmd + F` |
| 在剪贴板卡片之间移动 | `↑` `↓` `←` `→` |
| 粘贴选中内容 | `Enter` |
| 关闭面板或菜单 | `Esc` |

## 贡献

欢迎在 [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) 反馈问题、提出建议。提交 PR 前可参考[贡献指南](CONTRIBUTING.md)运行构建检查。

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
