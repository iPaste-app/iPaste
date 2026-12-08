# iPaste

> 本地优先、键盘友好的桌面剪贴板管理器。把临时复制变成可搜索、可整理、可再次使用的工作流。

[English](README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#平台支持)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![License](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste 常驻系统托盘，在本机记录剪贴板历史。你可以用全局快捷键快速唤出面板，搜索旧内容，回车粘贴，也可以把常用片段保存到分类里长期复用。

## 界面预览

![剪贴板历史分两列显示 6 条记录，包括置顶链接、图片、色值和 PDF 文件](docs/assets/screenshots/zh-CN/clipboard.webp)

<details>
<summary>局域网分享</summary>

![局域网分享窗口中的二维码、分享链接和剩余有效时间](docs/assets/screenshots/zh-CN/lan-share.webp)

</details>

<details>
<summary>身份验证器</summary>

![身份验证器中的 6 个账号，各自显示六位验证码和倒计时环](docs/assets/screenshots/zh-CN/authenticator.webp)

</details>

[在官网体验这些功能](https://ipaste.app/zh-CN/#features)

## 特性

它适合经常在聊天、浏览器、终端、设计工具、笔记和代码编辑器之间切换的人：复制过的链接、命令、色值、提示词、回复模板、截图文字，不必再靠临时文件或反复翻聊天记录找回来。

- 本地优先：剪贴板历史存储在当前设备的本地 SQLite 数据库中。
- 快速唤出：默认使用 <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> 打开面板，也可以在设置里修改。
- 多类型记录：支持文本、链接、颜色、HTML 片段、图片和文件类剪贴板内容。
- 搜索与键盘操作：面板为快速查找和回车粘贴优化，适合高频使用。
- 保存分类：把常用片段保存为分类条目，用于代码片段、命令、地址、回复模板和提示词。
- 图片查看：支持预览、缩放、旋转和复制图片。macOS 和 Windows 还可以识别并复制图中文字。
- 追加复制：可把多次文本复制临时合并为一个片段，适合收集多段资料。
- 文档速记：从应用中心管理文档，或按 `Ctrl+Alt+N`（macOS：`⌘⌥N`）打开鼠标附近的置顶编辑窗。支持图文、目录、贴边收起、HTML / Markdown 导出，以及整篇或选段的局域网分享。可在文档库左下角更改快捷键。
- 局域网分享：右键分享文本、图片或文件，接收设备扫码或打开链接即可复制、下载。一次分享一条，关闭弹窗后继续分享，5 分钟后自动结束。
- 内置身份验证器可以离线生成六位验证码，选中账号后按回车即可粘贴。
- 可配置偏好：支持历史保留时长、面板布局、打开行为、全局快捷键、语言，并可在 Windows 上切换 OCR 模式。
- 可选自托管同步：只同步保存分类和已保存的类文本内容，原始剪贴板历史始终留在本机。
- 签名更新：内置 Tauri 更新器支持，发布产物可通过 GitHub Releases 或 Cloudflare R2 分发。

## 下载

前往 [Releases](https://github.com/iPaste-app/iPaste/releases/latest) 下载最新版本。

当前发布流程面向：

| 平台 | 架构 | 说明 |
| --- | --- | --- |
| Windows | x64 | 使用系统 WebView2 Runtime；没有时需要先安装。 |
| macOS | Apple Silicon | 自动粘贴需要授予辅助功能权限。 |
| macOS | Intel | 自动粘贴需要授予辅助功能权限。 |
| Linux | x86_64 | `.deb` / AppImage |

在 X11 下可以用全局快捷键唤出面板，按回车粘贴回原应用。在 Wayland 下，从托盘或应用启动器打开 iPaste，选择条目后到目标应用手动粘贴。后台记录剪贴板取决于桌面环境的剪贴板支持。

## 快速上手

1. 启动 iPaste，它会常驻托盘并开始监听剪贴板。
2. 像平时一样复制文本、链接、颜色或图片。
3. macOS 按 <kbd>⌘⇧V</kbd>，Windows 和 X11 按 <kbd>Ctrl+Shift+V</kbd> 打开面板。Wayland 下从应用启动器或托盘打开 iPaste。
4. 搜索并选中条目，按回车即可。Wayland 下再到目标应用粘贴。
5. 对长期复用的内容，保存到分类并按自己的工作流整理。

macOS 上的自动粘贴需要辅助功能权限。Windows 上的图片 OCR 需要在设置中下载 PP-OCRv6 Tiny 或 Small 模型。

iPaste 提供 17 种界面语言，可在设置的 **常规 → 语言** 中选择。

## 隐私与数据

iPaste 的默认模型是本地优先。

- 自动捕获的剪贴板历史不会被上传或同步。
- 本地数据保存在系统应用数据目录下的 SQLite 数据库中。
- 启用云同步时，只同步分类和已保存的文本、链接、颜色、HTML 内容。
- 图片和文件片段目前不在云同步载荷中。
- 云同步需要你自己配置 API 地址和 API Key。
- 更新器会在安装前校验已签名的发布产物。

如果你的剪贴板经常包含密码、密钥、客户资料或公司内部内容，请在使用任何剪贴板管理器前确认团队安全规范。

## 平台支持

| 平台 | 状态 | 备注 |
| --- | --- | --- |
| macOS | 已支持 | OCR 使用系统 Vision 框架；自动粘贴需要辅助功能权限。 |
| Windows | 已支持 | OCR 使用内置 ONNX Runtime 和可下载的 PP-OCRv6 模型。 |
| Linux | X11 和 Wayland | 图片 OCR 仅在 macOS 和 Windows 上提供。 |

## 技术栈

- Tauri 2：桌面外壳、托盘、窗口、更新器和系统集成。
- Rust：剪贴板捕获、SQLite 存储、全局快捷键、粘贴自动化、OCR 管线和同步编排。
- Vue 3、TypeScript、Pinia、Vite、Tailwind CSS 4：应用界面。
- `rusqlite`：本地 SQLite 持久化。
- Cloudflare Pages/Workers 兼容 API：可选同步服务。

## 开发

### 环境要求

- Node.js 22 或更高版本。
- npm 10 或更高版本。
- Rust stable 工具链。
- 当前操作系统所需的 Tauri 2 平台依赖。

macOS 开发需要 Xcode Command Line Tools。Windows 开发需要 Microsoft C++ Build Tools；如果系统没有 WebView2 Runtime，也需要一并安装。

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### 安装依赖

```bash
npm install
```

### Web 预览

```bash
npm run dev
```

浏览器预览会在原生 Tauri API 不可用时使用模拟数据，适合做界面开发，但不会捕获真实系统剪贴板。

### 桌面开发

```bash
npm run tauri dev
```

### 构建

```bash
npm run build
npm run tauri build
```

快速检查原生编译：

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## 项目结构

```text
.
├── src/                  # Vue 应用、store、组件和前端 API 封装
├── src-tauri/            # Tauri 配置和 Rust 桌面后端
├── scripts/              # 发布、版本和更新器分发工具
├── docs/                 # 运维文档和项目笔记
├── key/                  # 公开更新器公钥；私钥不得进入 git
└── .github/workflows/    # 已签名桌面构建的发布工作流
```

## 工作原理

### 剪贴板捕获

Rust 后端在后台监听系统剪贴板，对受支持的内容进行规范化，写入 SQLite，并把更新事件发送给 Vue 面板。类文本片段会按内容哈希去重。图片片段会作为本地应用数据资源保存，并通过 Tauri 资源协议渲染。

### 应用片段

iPaste 会把选中的条目写入系统剪贴板。Windows、macOS 和 X11 可以自动粘贴回原应用，macOS 需要辅助功能权限。Wayland 下请在目标应用中手动粘贴。

### 保存分类

历史片段和保存分类条目是两个不同概念。历史条目会根据保留策略过期；保存分类条目是用户明确保存的快照，会一直保留到用户删除为止。

### 云同步

桌面应用可以在偏好设置中配置 API 地址和 API Key，连接到自托管的 iPaste 同步 API。同步范围包括分类和已保存的类文本分类条目。同步服务源码待就绪后开源。

### 图片 OCR

macOS 使用系统 Vision 框架。Windows 通过 ONNX Runtime 在进程内运行 PaddleOCR PP-OCRv6，可在应用偏好设置中安装 Tiny 或 Small 模型。

## 贡献

欢迎提交 Issue、讨论想法或发起 Pull Request。

提交 Pull Request 前请至少运行：

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

请保持项目本地优先、尊重隐私，并谨慎处理任何会同步用户数据的改动。较大的功能建议先开 Issue 讨论边界和交互。

## 许可证

本项目采用 Apache License 2.0 许可。详见 [LICENSE](LICENSE) 和 [NOTICE](NOTICE)。

再分发时请保留许可证、版权和 NOTICE 信息；修改过的文件需要说明改动。
