# iPaste

> ローカルファーストでキーボード操作に強いデスクトップ向けクリップボードマネージャー。一時的なコピーを、検索でき、整理でき、再利用できるワークフローの部品に変えます。

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![プラットフォーム](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#対応プラットフォーム)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![ライセンス](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste はシステムトレイに常駐し、クリップボード履歴をローカルに記録します。グローバルショートカットでパネルを開き、過去の内容を検索し、Enter で貼り付けたり、よく使うスニペットをカテゴリに保存して長期的に再利用できます。

## スクリーンショット

![ピン留めしたリンク、画像、色見本、PDF など、6 件のクリップボード履歴が 2 列に並ぶ](docs/assets/screenshots/ja/clipboard.webp)

<details>
<summary>LAN で共有</summary>

![QR コード、共有リンク、有効期限までの時間を表示した LAN 共有画面](docs/assets/screenshots/ja/lan-share.webp)

</details>

<details>
<summary>認証アプリ</summary>

![認証アプリに並ぶ 6 つのアカウントと、それぞれの 6 桁のコード、残り時間を示すリング](docs/assets/screenshots/ja/authenticator.webp)

</details>

[公式サイトで操作を試す](https://ipaste.app/ja/#features)

## 主な機能

チャット、ブラウザ、ターミナル、デザインツール、ノート、コードエディタを一日中行き来する人のために作られています。リンク、コマンド、カラー値、プロンプト、返信テンプレート、スクリーンショット内のテキストを、一時ファイルや古いチャットスレッドに埋もれさせる必要はありません。

- ローカルファースト: クリップボード履歴は現在のデバイス上のローカル SQLite データベースに保存されます。
- すばやいアクセス: <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> でパネルを開けます。ショートカットは設定で変更できます。
- 複数のコンテンツタイプ: テキスト、リンク、カラー、HTML スニペット、画像、ファイルのクリップボード項目に対応します。
- 検索とキーボードフロー: すばやい検索、選択、Enter での貼り付けに最適化されています。
- 保存カテゴリ: コード、コマンド、住所、返信テンプレート、プロンプトなど、再利用するスニペットを保存できます。
- 画像ビューアでプレビュー、ズーム、回転、クリップボードへのコピーができます。macOS と Windows では画像内の文字も抽出できます。
- 追記コピー: 資料を集める間、複数回コピーしたテキストを一つのスニペットに一時的に結合できます。
- テキスト、画像、ファイルを右クリックして共有できます。同じ LAN 上の端末なら、iPaste を入れなくても QR コードやリンクから開けます。画面を閉じても共有開始から 5 分間は有効です。早めに止めるには「共有を終了」を選びます。
- 内蔵の認証アプリで 6 桁のコードをオフラインで生成できます。アカウントを選んで Enter を押すとコードを貼り付けられます。
- 設定可能な環境設定: 保持期間、パネルレイアウト、既定の起動動作、グローバルショートカット、言語、OCR モード（Windows のみ）を設定できます。
- 任意のセルフホスト同期: 保存カテゴリと保存済みのテキスト系コンテンツのみを同期し、生のクリップボード履歴はローカルに残します。
- 署名付きアップデート: GitHub Releases または Cloudflare R2 で配布されるリリース向けに、組み込みの Tauri updater をサポートします。

## ダウンロード

最新ビルドは [Releases](https://github.com/iPaste-app/iPaste/releases/latest) からダウンロードできます。

現在のリリース対象:

| プラットフォーム | アーキテクチャ | 備考 |
| --- | --- | --- |
| Windows | x64 | システムの WebView2 Runtime を使用します。ない場合は先にインストールしてください。 |
| macOS | Apple Silicon | 自動貼り付けにはアクセシビリティ権限が必要です。 |
| macOS | Intel | 自動貼り付けにはアクセシビリティ権限が必要です。 |
| Linux | x86_64 | `.deb` / AppImage |

X11 ではグローバルショートカットでパネルを開き、Enter で元のアプリに貼り付けられます。Wayland ではトレイまたはアプリ一覧から iPaste を開き、項目を選んでから貼り付け先で手動で貼り付けてください。バックグラウンドでのクリップボード取得はコンポジターの対応状況によります。

## はじめに

1. iPaste を起動します。トレイに常駐し、クリップボードの監視を開始します。
2. いつもどおりテキスト、リンク、カラー、画像をコピーします。
3. macOS では <kbd>⌘⇧V</kbd>、Windows と X11 では <kbd>Ctrl+Shift+V</kbd> でパネルを開きます。Wayland ではアプリ一覧またはトレイから iPaste を開きます。
4. 項目を検索して選び、Enter を押します。Wayland では続けて貼り付け先のアプリで貼り付けます。
5. 長期的に再利用する内容はカテゴリに保存し、自分のワークフローに合わせて整理します。

macOS での自動貼り付けにはアクセシビリティ権限が必要です。Windows で画像 OCR を使うには、Settings から PP-OCRv6 Tiny または Small モデルをダウンロードする必要があります。

設定の **一般 → 言語** で、17 種類の表示言語から選べます。

## プライバシーとデータ

iPaste は既定でローカルファーストです。

- 自動取得されたクリップボード履歴はアップロードも同期もされません。
- ローカルデータはシステムのアプリデータディレクトリ内の SQLite データベースに保存されます。
- クラウド同期を有効にした場合、カテゴリと保存済みのテキスト、リンク、カラー、HTML 項目のみが同期されます。
- 画像とファイルのスニペットは、現在クラウド同期のペイロードから除外されています。
- クラウド同期には、自分で用意した API アドレスと API キーが必要です。
- updater はインストール前に署名済みリリース成果物を検証します。

クリップボードにパスワード、キー、顧客データ、社内コンテンツが頻繁に含まれる場合は、クリップボードマネージャーを使用する前にチームのセキュリティルールを確認してください。

## 対応プラットフォーム

| プラットフォーム | 対応状況 | 備考 |
| --- | --- | --- |
| macOS | 対応 | OCR はシステムの Vision framework を使用します。自動貼り付けにはアクセシビリティ権限が必要です。 |
| Windows | 対応 | OCR は内蔵 ONNX Runtime とダウンロード可能な PP-OCRv6 モデルを使用します。 |
| Linux | X11・Wayland | 画像の文字認識は macOS と Windows で利用できます。 |

## 技術構成

- Tauri 2: デスクトップシェル、トレイ、ウィンドウ、updater、システム連携。
- Rust: クリップボード取得、SQLite ストレージ、グローバルショートカット、貼り付け自動化、OCR パイプライン、同期オーケストレーション。
- Vue 3、TypeScript、Pinia、Vite、Tailwind CSS 4: アプリ UI。
- `rusqlite`: ローカル SQLite 永続化。
- Cloudflare Pages/Workers 互換 API: 任意の同期サービス。

## 開発

### 必要な環境

- Node.js 22 以降。
- npm 10 以降。
- Rust stable toolchain。
- 使用している OS 向けの Tauri 2 プラットフォーム依存関係。

macOS での開発には Xcode Command Line Tools が必要です。Windows での開発には Microsoft C++ Build Tools が必要です。WebView2 Runtime がない場合は、あわせてインストールしてください。

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### 依存関係のインストール

```bash
npm install
```

### ブラウザーでのプレビュー

```bash
npm run dev
```

ネイティブ Tauri API が利用できない場合、ブラウザプレビューはモックデータを使用します。UI 作業には便利ですが、実際のシステムクリップボードは取得しません。

### デスクトップ版の開発

```bash
npm run tauri dev
```

### ビルド

```bash
npm run build
npm run tauri build
```

ネイティブの簡易コンパイルチェック:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## プロジェクト構成

```text
.
├── src/                  # Vue アプリ、ストア、コンポーネント、API ラッパー
├── src-tauri/            # Tauri の設定と Rust のデスクトップバックエンド
├── scripts/              # リリース、バージョン管理、更新配布のツール
├── docs/                 # 運用ドキュメントと開発ノート
├── key/                  # 更新検証用の公開鍵。秘密鍵はコミットしない
└── .github/workflows/    # デスクトップ版のビルドと署名のワークフロー
```

## 仕組み

### クリップボードの記録

Rust バックエンドはシステムクリップボードを監視し、対応しているコンテンツを正規化して SQLite に書き込み、Vue パネルへ更新を送信します。テキスト系スニペットはコンテンツハッシュで重複排除されます。画像スニペットはローカルのアプリデータリソースとして保存され、Tauri resource protocol 経由でレンダリングされます。

### スニペットの貼り付け

iPaste は選択した項目をシステムクリップボードにコピーします。Windows、macOS、X11 では続けて貼り付けのショートカットを送信します。Wayland では貼り付け先のアプリで手動で貼り付けます。macOS での自動貼り付けにはアクセシビリティ権限が必要です。

### 保存したカテゴリ

履歴項目と保存カテゴリ項目は別の概念です。履歴項目は保持ポリシーに従って期限切れになります。保存カテゴリ項目は明示的に保存されたスナップショットで、削除するまで保持されます。

### クラウド同期

デスクトップアプリは、Preferences で API アドレスと API キーを設定して、セルフホストの iPaste sync API に接続できます。同期範囲にはカテゴリと保存済みのテキスト系カテゴリ項目が含まれます。同期サービスのソースは準備ができ次第オープンソース化されます。

### 画像の文字認識

macOS はシステムの Vision framework を使用します。Windows は ONNX Runtime で PaddleOCR PP-OCRv6 をプロセス内実行し、環境設定から Tiny または Small モデルをインストールできます。

## コントリビューション

Issue、アイデア、Pull Request を歓迎します。

Pull Request を送る前に、少なくとも次を実行してください。

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

プロジェクトをローカルファースト、プライバシー重視に保ち、ユーザーデータを同期する変更には慎重に対応してください。大きな機能については、まず Issue を開いて境界とインタラクション設計を相談してください。

## ライセンス

このプロジェクトは Apache License 2.0 の下でライセンスされています。詳しくは [LICENSE](LICENSE) と [NOTICE](NOTICE) を参照してください。

再配布する場合は、ライセンス、著作権、NOTICE 情報を保持してください。変更したファイルには変更内容を記録する必要があります。
