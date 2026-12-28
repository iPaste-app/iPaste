<div align="center">

<a href="https://ipaste.app/zh-TW/"><img src="../src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**免費、開源、好用的多功能跨平台剪貼簿管理應用程式**

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![下載次數](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![平台: macOS, Windows, Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![授權條款](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](../LICENSE)&nbsp;[![LINUX DO](assets/linux-do.svg)](https://linux.do/)

**[下載 iPaste](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [官方網站與使用指南](https://ipaste.app/zh-TW/) &nbsp;·&nbsp; [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)

[English](../README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md)<br>
[Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</div>

<p align="center">
  <a href="assets/screenshots/zh-TW/clipboard-menu.webp"><img src="assets/screenshots/zh-TW/clipboard-menu.webp" width="420" alt="iPaste 剪貼簿面板，已開啟圖片的右鍵選單"></a>
</p>

## 功能

- **剪貼簿記錄：** 自動記錄文字、連結、顏色值、HTML 片段、圖片和檔案。
- **分類管理：** 將常用內容存入分類，依需求切換。清除歷史記錄後，分類中的內容仍可使用。
- **剪貼內容置頂：** 將常用內容固定在剪貼簿清單頂端，方便快速取用。
- **追加複製：** 依照複製順序，將多段文字合併為一段。
- **圖片文字辨識（OCR）：** 在 macOS 和 Windows 上辨識圖片中的文字，並複製選取的範圍。
- **區域網路分享：** 剪貼簿和輕文件的內容均可透過區域網路分享。
- **應用程式中心**
  - **輕文件：** 使用全域快速鍵開啟貼邊浮動視窗，隨手記錄圖文，並透過區域網路分享。
  - **驗證器：** 匯入雙因素驗證帳號，在面板中快速貼上自動更新的驗證碼（TOTP）。

## 常用快速鍵

| 操作 | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| 開啟剪貼簿清單 | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| 開啟應用程式中心 | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| 開啟截圖工具（截圖、錄製 GIF 或影片） | `Alt + S` | `Option + S` |
| 開啟驗證器 | `Ctrl + Alt + A` | `Cmd + Option + A` |
| 開啟輕文件 | `Ctrl + Alt + N` | `Cmd + Option + N` |
| 將焦點移至搜尋欄 | `Ctrl + F` | `Cmd + F` |
| 切換至歷史記錄（1）或分類（2–9） | `Ctrl + 1–9` | `Cmd + 1–9` |
| 預覽卡片（游標停在卡片上時按住） | `Ctrl` | `Cmd` |
| 在剪貼簿卡片之間移動 | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 貼上選取的內容 | `Enter` | `Enter` |
| 關閉面板或選單 | `Esc` | `Esc` |
| 移動截圖選取範圍（每次 1 像素） | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 結束截圖（捨棄編輯前會要求確認） | `Esc` | `Esc` |

## 參與貢獻

歡迎在 [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) 回報問題或提出建議。送出 PR 前，請依照[貢獻指南](CONTRIBUTING.md)執行建置檢查。

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
