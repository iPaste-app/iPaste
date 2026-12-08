# iPaste

> 適用於 Windows 與 macOS 的免費開源剪貼簿管理工具。支援本機歷史記錄、區域網路分享、檔案貼上與離線文字辨識，並內建驗證器。

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![平台](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#支援平台)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![授權條款](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste 會自動記錄你複製的內容。開啟主面板、選取項目，再按 Enter，即可貼回原本使用的應用程式。

## 介面預覽

![剪貼簿記錄分兩欄顯示 6 個項目，包括釘選的連結、圖片、色碼和 PDF 檔案](docs/assets/screenshots/zh-TW/clipboard.webp)

<details>
<summary>區域網路分享</summary>

![區域網路分享視窗中的 QR 碼、分享連結與剩餘時間](docs/assets/screenshots/zh-TW/lan-share.webp)

</details>

<details>
<summary>驗證器</summary>

![驗證器中的 6 個帳號，各自顯示六位數驗證碼與倒數計時環](docs/assets/screenshots/zh-TW/authenticator.webp)

</details>

[到官網體驗這些功能](https://ipaste.app/zh-TW/#features)

## 功能

iPaste 支援文字、連結、顏色、HTML、圖片與檔案。

- **本機剪貼簿歷史記錄** — 複製的內容會自動儲存，重複內容只保留一份。可以設定歷史記錄的保留天數，也能視需要暫停記錄。
- **固定常用內容** — 在項目上按滑鼠右鍵並選擇「固定」。固定的項目會排在新項目前面，清除歷史記錄時也會保留。
- **分類整理常用內容** — 用不同顏色的分類整理常用片段。即使清除剪貼簿歷史記錄，已儲存的片段仍會保留。
- **檔案參照** — iPaste 一次只記錄一個檔案的位置，不儲存檔案內容。只要原始檔案仍可存取，就能貼上檔案或它的路徑。
- **追加複製** — 開啟後，在設定時間內多次複製的文字會合併為一個項目。
- **區域網路分享** — 在文字項目、圖片或檔案上按滑鼠右鍵即可分享。同一區域網路上的人可以掃描 QR 碼或開啟連結，不必安裝 iPaste。連結有效 5 分鐘，關閉視窗也不會中斷。若要提前停止，請選「結束分享」。
- **驗證器** — 使用密鑰或 QR 碼新增帳號，離線產生 6 位數驗證碼。選取帳號後，按 Enter 或按兩下即可貼上驗證碼。
- **圖片文字辨識 (macOS / Windows)** — 在圖片中辨識文字後，即可直接選取並複製。圖片檢視器也支援縮放和旋轉。

## 下載

[下載 iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

更新程式會先驗證簽章，再安裝新版。

## 支援平台

| 平台 | 架構 | 狀態 |
| --- | --- | --- |
| Windows | x64 | 支援 |
| macOS | Apple Silicon, Intel | 支援 |
| Linux | x86_64 | X11 ／ Wayland · `.deb` / AppImage |

在 X11 下可用全域快速鍵開啟面板，按 Enter 貼回原來的應用程式。在 Wayland 下，從系統匣或應用程式選單開啟 iPaste，選取項目後到目標程式手動貼上。能否在背景記錄剪貼簿取決於桌面環境。 圖片文字辨識僅適用於 macOS 和 Windows。

Windows 若尚未安裝 WebView2 Runtime，請先安裝。macOS 需授予「輔助使用」權限，才能貼到其他應用程式。

## 快速入門

1. 讓 iPaste 在背景執行，然後照常複製。若希望登入系統時自動開啟，請在設定中開啟「登入時啟動」。
2. 用 <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd> 開啟面板，在 Wayland 下則從應用程式選單或系統匣開啟。按 <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> 即可搜尋。
3. 選取項目，按 Enter 或按兩下。Wayland 下請接著在目標程式貼上。

iPaste 提供 17 種介面語言，可在設定中的 **一般 → 語言** 選擇。

## 隱私與資料

剪貼簿歷史記錄和已儲存的分類都在裝置上的 SQLite 資料庫中。 即使開啟分類同步，自動記錄的剪貼簿歷史也不會上傳。

在設定中填入自架伺服器的 API 網址和金鑰，即可同步分類中儲存的文字、連結、顏色和 HTML。圖片和檔案參照保留在本機。

帳號保存在本機 SQLite 資料庫，不會同步。TOTP 驗證碼會離線產生，從驗證器複製或貼上時不會出現在 iPaste 歷史記錄中。

## 技術架構

iPaste 以 Tauri 2 和 Rust 整合系統托盤、全域快速鍵與剪貼簿，並透過 rusqlite 存取 SQLite。介面使用 Vue 3、TypeScript、Pinia、Vite 和 Tailwind CSS 4。

## 開發

### 環境需求

需要 Node.js 22 以上、npm 10 以上和穩定版 Rust。macOS 需安裝 Xcode Command Line Tools。Windows 需安裝 Microsoft C++ Build Tools 與 WebView2 Runtime。

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### 安裝相依套件

```bash
npm install
```

### 網頁預覽

```bash
npm run dev
```

網頁預覽使用內建資料。若要讀取系統剪貼簿，請啟動桌面版。

### 桌面版開發

```bash
npm run tauri dev
```

### 建置

```bash
npm run build
npm run tauri build
```

## 專案結構

- `src/` — Vue 介面與狀態管理
- `src-tauri/` — Tauri 設定與 Rust 原生程式碼
- `scripts/` — 版本與發佈工具
- `docs/` — 文件與介面截圖
- `key/` — 更新驗證公鑰
- `.github/workflows/` — 桌面版建置與簽署

## 運作方式

Rust 會監聽系統剪貼簿，以內容雜湊比對類文字項目，在 SQLite 中記錄資料，再通知 Vue 面板更新。圖片另存於應用程式的本機資料目錄。

選取片段並貼上時，iPaste 會先將片段寫回系統剪貼簿，再向原本使用的應用程式送出貼上快速鍵。

macOS 使用系統的 Vision 框架。Windows 透過 ONNX Runtime 執行 PP-OCRv6 Tiny 或 Small 模型，從設定下載後即可離線辨識。

## 參與貢獻

歡迎回報問題或提交 Pull Request。較大的變更可先開 Issue 討論。提交前請執行以下檢查。

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## 授權條款

iPaste 採用 Apache License 2.0 授權。散布時請保留 [LICENSE](LICENSE)、著作權聲明和 [NOTICE](NOTICE)，並註明修改過的檔案。
