<div align="center">

<a href="https://ipaste.app/ja/"><img src="../src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**無料で使える、オープンソースの多機能クリップボード管理アプリ。使いやすく、複数のプラットフォームに対応。**

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![ダウンロード数](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![プラットフォーム: macOS, Windows, Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Built with Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![ライセンス](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](../LICENSE)&nbsp;[![LINUX DO](assets/linux-do.svg)](https://linux.do/)

**[iPaste をダウンロード](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [公式サイトと使い方](https://ipaste.app/ja/) &nbsp;·&nbsp; [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)

[English](../README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md)<br>
[Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</div>

<p align="center">
  <a href="assets/screenshots/ja/clipboard-menu.webp"><img src="assets/screenshots/ja/clipboard-menu.webp" width="420" alt="画像のコンテキストメニューを開いた iPaste のクリップボードパネル"></a>
</p>

## 主な機能

- **クリップボード履歴：** テキスト、リンク、カラー値、HTML スニペット、画像、ファイルを自動で記録します。
- **カテゴリ管理：** よく使う内容をカテゴリに保存し、必要に応じて切り替えられます。保存した内容は履歴を消去しても残ります。
- **ピン留め：** よく使う内容をクリップボード一覧の上部に固定できます。
- **追記コピー：** 複数のテキストをコピーした順に連結できます。
- **画像の文字認識（OCR）：** macOS と Windows で画像内の文字を認識し、選択した部分をコピーできます。
- **LAN 共有：** クリップボードの内容やライトドキュメントをローカルネットワークで共有できます。
- **アプリセンター**
  - **ライトドキュメント：** グローバルショートカットでフローティングメモを開き、テキストや画像を記録して LAN で共有できます。
  - **認証アプリ：** 2 要素認証のアカウントをインポートし、自動更新される認証コード（TOTP）をパネルから貼り付けられます。

## よく使うショートカット

| 操作 | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| クリップボード一覧を開く | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| アプリセンターを開く | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| スクリーンショット・GIF・動画の撮影ツールを開く | `Alt + S` | `Option + S` |
| 認証アプリを開く | `Ctrl + Alt + A` | `Cmd + Option + A` |
| ライトドキュメントを開く | `Ctrl + Alt + N` | `Cmd + Option + N` |
| 検索欄にフォーカスする | `Ctrl + F` | `Cmd + F` |
| 履歴（1）またはカテゴリ（2～9）に切り替える | `Ctrl + 1–9` | `Cmd + 1–9` |
| カードをプレビューする（カーソルを合わせて長押し） | `Ctrl` | `Cmd` |
| クリップボードのカード間を移動する | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 選択した内容を貼り付ける | `Enter` | `Enter` |
| パネルやメニューを閉じる | `Esc` | `Esc` |
| 撮影範囲を 1 ピクセル移動する | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 撮影を終了する（編集を破棄する前に確認） | `Esc` | `Esc` |

## コントリビューション

不具合の報告や改善の提案は [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) にお寄せください。プルリクエストを送る前に、[コントリビューションガイド](CONTRIBUTING.md) の手順で確認してください。

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
