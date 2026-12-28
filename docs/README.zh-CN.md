<div align="center">

<a href="https://ipaste.app/zh-CN/"><img src="../src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**免费、开源、好用的多功能跨平台剪贴板管理应用**

[![最新版本](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![下载量](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![支持 macOS、Windows 和 Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![Apache 2.0 许可证](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](../LICENSE)&nbsp;[![LINUX DO](assets/linux-do.svg)](https://linux.do/)

**[下载 iPaste](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [官网与使用指南](https://ipaste.app/zh-CN/) &nbsp;·&nbsp; [自部署分类同步](sync/README.zh-CN.md) &nbsp;·&nbsp; [反馈问题](https://github.com/iPaste-app/iPaste/issues)

[English](../README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md)<br>
[Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</div>

<p align="center">
  <a href="assets/screenshots/zh-CN/clipboard-menu.webp"><img src="assets/screenshots/zh-CN/clipboard-menu.webp" width="420" alt="iPaste 剪贴板面板，显示图片的右键菜单"></a>
</p>

## 主要特性

- **剪贴板历史：** 自动记录文本、链接、颜色值、HTML 片段、图片和文件。
- **分类管理：** 常用内容加入分类，可按需切换。分类中的内容独立保存，清理历史后仍可使用。
- **剪贴内容置顶：** 将常用内容固定在剪贴板列表顶部，方便快速取用。
- **追加复制：** 按复制顺序执行多次文本复制并合并成一段文本。
- **图片文字识别（OCR）：** 在 macOS 和 Windows 上识别图片中的文字，并复制所选内容。
- **局域网分享：** 剪贴板和轻文档内容均可在局域网内进行分享。
- **应用中心**
  - **截图：** 点击应用卡片可设置唤起快捷键、拖动排列工具、切换显隐。框选后用方向键逐像素微调，双击复制。选择「滚动长截图」后，在选区内上下滚动，点勾复制长图或点画笔继续标注。支持手写文字、钉图、美化、提取文字、插入轻文档，也可从本地和剪贴板选图拼接。
  - **选区录制：** 框选后点「录制 GIF」或「屏幕录制」，预览鼠标和点击效果，调好帧率、尺寸、画质和倒计时，再点「开始录制」。可在「应用中心 → 截图 → 录制设置」设置默认值。录制中支持临时画笔、箭头和矩形，快捷键提示默认关闭。视频默认录制为无声 MP4（H.264），Windows 使用 Media Foundation，macOS 使用 AVFoundation，Linux X11 使用 GStreamer。编码检查不通过时，可调低参数重试或手动选择本次改用 AVI。
    - MP4 录制条显示实际帧率。将鼠标悬停在帧率上，可查看目标帧率及最近的采集、合成和编码提交耗时。Windows 单屏录制优先使用 DXGI 采集和硬件编码。
  - **轻文档：** 通过全局快捷键打开贴边文档，随手记录图文，并允许在局域网内快速分享。
  - **身份验证器：** 管理双因素认证账号的全新体验，导入 - 自动刷新 -  打开面板 - 快速粘贴验证码（TOTP）

## 常用快捷键

| 操作 | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| 打开剪贴板列表 | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| 打开应用中心 | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| 打开截图工具（截图、录制 GIF 或视频） | `Alt + S` | `Option + S` |
| 打开身份验证器 | `Ctrl + Alt + A` | `Cmd + Option + A` |
| 打开轻文档 | `Ctrl + Alt + N` | `Cmd + Option + N` |
| 聚焦搜索 | `Ctrl + F` | `Cmd + F` |
| 切换到历史（1）或分类（2–9） | `Ctrl + 1–9` | `Cmd + 1–9` |
| 预览卡片（鼠标悬停时按住） | `Ctrl` | `Cmd` |
| 在剪贴板卡片之间移动 | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 粘贴选中内容 | `Enter` | `Enter` |
| 关闭面板或菜单 | `Esc` | `Esc` |
| 移动截图选区（每次 1 像素） | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 退出截图（有编辑时先确认） | `Esc` | `Esc` |

## 贡献

欢迎在 [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) 反馈问题、提出建议。提交 PR 前可参考[贡献指南](CONTRIBUTING.md)运行构建检查。

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
