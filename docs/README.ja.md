# iPaste

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![プラットフォーム](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](https://github.com/iPaste-app/iPaste/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![ライセンス](https://img.shields.io/badge/license-Apache--2.0-green)](../LICENSE)

iPaste は macOS、Windows、Linux に対応した、無料のオープンソースのクリップボード管理アプリです。

**[iPaste をダウンロード](https://github.com/iPaste-app/iPaste/releases)** · [公式サイトと使い方](https://ipaste.app/ja/)

<details>
<summary>他の言語</summary>

[English](../README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</details>

![画像のコンテキストメニューを開いた iPaste のクリップボードパネル](assets/screenshots/ja/clipboard-menu.webp)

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

| 操作 | 既定のショートカット |
| --- | --- |
| クリップボード一覧を開く | `Ctrl / Cmd + Shift + V` |
| アプリセンターを開く | `Ctrl / Cmd + Shift + A` |
| 認証アプリを開く | `Ctrl / Cmd + Alt + A` |
| ライトドキュメントを開く | `Ctrl / Cmd + Alt + N` |
| 検索欄にフォーカスする | `Ctrl / Cmd + F` |
| クリップボードのカード間を移動する | `↑` `↓` `←` `→` |
| 選択した内容を貼り付ける | `Enter` |
| パネルやメニューを閉じる | `Esc` |

## コントリビューション

不具合の報告や改善の提案は [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) にお寄せください。プルリクエストを送る前に、[コントリビューションガイド](CONTRIBUTING.md) の手順で確認してください。

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
