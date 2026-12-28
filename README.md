<div align="center">

<a href="https://ipaste.app/"><img src="src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**A free, open-source, cross-platform clipboard manager that’s versatile and easy to use.**

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![Downloads](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Platform: macOS, Windows, Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Built with Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![License](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](LICENSE)&nbsp;[![LINUX DO](docs/assets/linux-do.svg)](https://linux.do/)

**[Download iPaste](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [Website and guides](https://ipaste.app/) &nbsp;·&nbsp; [Self-host category sync](docs/sync/README.md) &nbsp;·&nbsp; [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)

**English** · [简体中文](docs/README.zh-CN.md) · [繁體中文](docs/README.zh-TW.md) · [日本語](docs/README.ja.md) · [한국어](docs/README.ko.md) · [Español](docs/README.es.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [Português (Brasil)](docs/README.pt-BR.md)<br>
[Italiano](docs/README.it.md) · [Русский](docs/README.ru.md) · [Polski](docs/README.pl.md) · [Türkçe](docs/README.tr.md) · [Nederlands](docs/README.nl.md) · [Bahasa Indonesia](docs/README.id.md) · [Tiếng Việt](docs/README.vi.md) · [ไทย](docs/README.th.md)

</div>

<p align="center">
  <a href="docs/assets/screenshots/en/clipboard-menu.webp"><img src="docs/assets/screenshots/en/clipboard-menu.webp" width="420" alt="iPaste clipboard with the context menu for an image open"></a>
</p>

## Features

- **Clipboard history:** Automatically records text, links, color values, HTML snippets, images, and files.
- **Categories:** Save frequently used content in categories and switch between them. Saved content stays available after you clear the history.
- **Pin clipboard content:** Keep frequently used content at the top of the clipboard list.
- **Append copy:** Combine multiple text copies into one block in the order you copied them.
- **Image OCR:** Recognize text in images on macOS and Windows and copy the selected text.
- **LAN sharing:** Share clipboard content and Light Docs over your local network.
- **App Center**
  - **Screen capture:** Open the app card to change the shortcut or reorder and hide toolbar items. Capture a region or window and nudge the selection one pixel at a time with the arrow keys. For a scrolling page, choose Scroll capture, scroll up or down inside the region, then select the checkmark to copy or the pen to edit. Add handwritten notes, pin images, apply styles, extract text, add to Light Docs, or combine images from files and clipboard history.
  - **Region recording:** Select **Record GIF** or **Record video** to preview pointer and click effects, set frame rate, size, quality and countdown, then start. Set defaults in **App Center → Screen capture → Recording settings**. The recording bar has a temporary pen, arrows and rectangles. Videos are silent MP4/H.264 using Media Foundation on Windows, AVFoundation on macOS or GStreamer on Linux X11. If the selected settings cannot be encoded, choose a smaller size or explicitly switch to AVI for this recording. Shortcut hints are off by default.
    - During MP4 recording, hover over the measured frame rate to see the target and recent capture, composition and encoder submission times. On Windows, single-display recordings prefer DXGI capture and hardware encoding.
  - **Light Docs:** Open a floating note with a global shortcut. Capture text and images and share them over your local network.
  - **Authenticator:** Import two-factor authentication accounts and paste their automatically refreshed verification codes (TOTP) from the panel.

## Common keyboard shortcuts

| Action | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| Open clipboard list | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| Open App Center | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| Open capture tools for screenshots, GIFs, or video | `Alt + S` | `Option + S` |
| Open Authenticator | `Ctrl + Alt + A` | `Cmd + Option + A` |
| Open Light Docs | `Ctrl + Alt + N` | `Cmd + Option + N` |
| Focus search | `Ctrl + F` | `Cmd + F` |
| Switch to history (1) or a category (2–9) | `Ctrl + 1–9` | `Cmd + 1–9` |
| Preview a card (hold while hovering) | `Ctrl` | `Cmd` |
| Move between clipboard cards | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| Paste the selected content | `Enter` | `Enter` |
| Close panel or menu | `Esc` | `Esc` |
| Move the capture region by 1 pixel | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| Exit capture (asks before discarding edits) | `Esc` | `Esc` |

## Contributing

Report bugs and suggest improvements in [GitHub Issues](https://github.com/iPaste-app/iPaste/issues). Run the checks in the [contributing guide](docs/CONTRIBUTING.md) before opening a pull request.

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
