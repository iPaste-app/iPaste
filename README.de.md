# iPaste

> Ein local-first, tastaturfreundlicher Desktop-Clipboard-Manager, der temporäre Kopien in durchsuchbare, organisierte und wiederverwendbare Workflow-Bausteine verwandelt.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch** · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Plattform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#unterstützte-plattformen)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Lizenz](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste lebt in der Systemablage und speichert den Clipboard-Verlauf lokal. Öffne das Panel mit einem globalen Shortcut, suche frühere Inhalte, drücke Enter zum Einfügen oder speichere häufig genutzte Snippets in Kategorien, um sie langfristig wiederzuverwenden.

## Bildschirmfotos

![Sechs Einträge im Zwischenablageverlauf in zwei Spalten, darunter ein angehefteter Link, ein Bild, ein Farbmuster und eine PDF-Datei](docs/assets/screenshots/de/clipboard.webp)

<details>
<summary>Im LAN teilen</summary>

![LAN-Freigabe mit QR-Code, Link und verbleibender Gültigkeitsdauer](docs/assets/screenshots/de/lan-share.webp)

</details>

<details>
<summary>Authenticator</summary>

![Sechs Konten im Authenticator mit sechsstelligen Codes und Ringen, die die verbleibende Zeit anzeigen](docs/assets/screenshots/de/authenticator.webp)

</details>

[Die Bedienung auf der iPaste-Website ausprobieren](https://ipaste.app/de/#features)

## Funktionen

Es ist für Menschen gebaut, die den ganzen Tag zwischen Chat, Browsern, Terminals, Design-Tools, Notizen und Code-Editoren wechseln. Links, Befehle, Farbwerte, Prompts, Antwortvorlagen und Screenshot-Text müssen nicht in temporären Dateien oder alten Chat-Verläufen verschwinden.

- Local-first: Der Clipboard-Verlauf wird in einer lokalen SQLite-Datenbank auf dem aktuellen Gerät gespeichert.
- Schneller Zugriff: Öffne das Panel mit <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> oder passe den Shortcut in den Einstellungen an.
- Mehrere Inhaltstypen: Text, Links, Farben, HTML-Snippets, Bilder und Datei-Clipboard-Einträge.
- Suche und Tastaturfluss: Optimiert für schnelles Nachschlagen, Auswählen und Einfügen mit Enter.
- Gespeicherte Kategorien: Bewahre wiederverwendbare Snippets für Code, Befehle, Adressen, Antwortvorlagen, Prompts und mehr auf.
- Im Bildbetrachter kannst du Bilder ansehen, zoomen, drehen und kopieren. Unter macOS und Windows kannst du auch Text aus Bildern extrahieren.
- Anhängendes Kopieren: Führe mehrere Textkopien vorübergehend zu einem Snippet zusammen, während du Material sammelst.
- Teile einen Text, ein Bild oder eine Datei per Rechtsklick. Geräte im selben lokalen Netz können den QR-Code scannen oder den Link ohne iPaste öffnen. Der Link gilt auch bei geschlossenem Fenster fünf Minuten. Mit „Freigabe beenden“ schaltest du ihn früher ab.
- Der integrierte Authenticator erzeugt sechsstellige Codes offline. Wähle ein Konto aus und drücke die Eingabetaste, um den Code einzufügen.
- Konfigurierbare Einstellungen: Aufbewahrungsdauer, Panel-Layout, Standard-Öffnungsverhalten, globaler Shortcut, Sprache und OCR-Modus (unter Windows).
- Optionale selbst gehostete Synchronisierung: Synchronisiert nur gespeicherte Kategorien und gespeicherte textähnliche Inhalte; der rohe Clipboard-Verlauf bleibt lokal.
- Signierte Updates: Eingebaute Unterstützung für den Tauri updater für Releases, die über GitHub Releases oder Cloudflare R2 verteilt werden.

## Download

Lade den neuesten Build über [Releases](https://github.com/iPaste-app/iPaste/releases/latest) herunter.

Aktuelle Release-Ziele:

| Plattform | Architektur | Hinweise |
| --- | --- | --- |
| Windows | x64 | Verwendet die WebView2 Runtime des Systems; installiere sie zuerst, falls sie fehlt. |
| macOS | Apple Silicon | Automatisches Einfügen erfordert die Bedienungshilfen-Berechtigung. |
| macOS | Intel | Automatisches Einfügen erfordert die Bedienungshilfen-Berechtigung. |
| Linux | x86_64 | `.deb` / AppImage |

Unter X11 öffnet das globale Tastenkürzel das Fenster. Mit Enter fügst du den Eintrag in die vorherige Anwendung ein. Unter Wayland öffnest du iPaste über das Tray oder das Anwendungsmenü, wählst einen Eintrag und fügst ihn in der Zielanwendung selbst ein. Ob die Zwischenablage im Hintergrund erfasst wird, hängt vom Compositor ab.

## Erste Schritte

1. Starte iPaste. Es bleibt in der Ablage und beginnt, das Clipboard zu überwachen.
2. Kopiere Text, Links, Farben oder Bilder wie gewohnt.
3. Öffne das Panel unter macOS mit <kbd>⌘⇧V</kbd>, unter Windows und X11 mit <kbd>Ctrl+Shift+V</kbd>. Unter Wayland öffnest du iPaste über das Anwendungsmenü oder den Systembereich.
4. Suche einen Eintrag und drücke Enter. Unter Wayland fügst du ihn anschließend in der Zielanwendung ein.
5. Speichere langfristig wiederverwendbare Inhalte in Kategorien und organisiere sie passend zu deinem Workflow.

Automatisches Einfügen unter macOS erfordert die Bedienungshilfen-Berechtigung. Bild-OCR unter Windows erfordert ein PP-OCRv6-Tiny- oder Small-Modell aus Settings.

In den Einstellungen kannst du unter **Allgemein → Sprache** aus 17 Anzeigesprachen wählen.

## Datenschutz und Daten

iPaste ist standardmäßig local-first.

- Automatisch erfasster Clipboard-Verlauf wird nicht hochgeladen oder synchronisiert.
- Lokale Daten werden in einer SQLite-Datenbank im App-Datenverzeichnis des Systems gespeichert.
- Wenn Cloud-Sync aktiviert ist, werden nur Kategorien sowie gespeicherte Text-, Link-, Farb- und HTML-Einträge synchronisiert.
- Bild- und Datei-Snippets sind derzeit von der Cloud-Sync-Nutzlast ausgeschlossen.
- Cloud-Sync erfordert deine eigene API-Adresse und deinen eigenen API-Schlüssel.
- Der updater prüft signierte Release-Artefakte vor der Installation.

Wenn dein Clipboard häufig Passwörter, Schlüssel, Kundendaten oder interne Unternehmensinhalte enthält, bestätige die Sicherheitsregeln deines Teams, bevor du einen Clipboard-Manager verwendest.

## Unterstützte Plattformen

| Plattform | Status | Hinweise |
| --- | --- | --- |
| macOS | Unterstützt | OCR nutzt das systemeigene Vision framework; automatisches Einfügen erfordert die Bedienungshilfen-Berechtigung. |
| Windows | Unterstützt | OCR nutzt die integrierte ONNX Runtime und herunterladbare PP-OCRv6-Modelle. |
| Linux | X11 und Wayland | Bild-OCR ist unter macOS und Windows verfügbar. |

## Technologien

- Tauri 2: Desktop-Shell, Ablage, Fenster, updater und Systemintegration.
- Rust: Clipboard-Erfassung, SQLite-Speicher, globale Shortcuts, Einfügeautomatisierung, OCR-Pipeline und Synchronisierungs-Orchestrierung.
- Vue 3, TypeScript, Pinia, Vite, Tailwind CSS 4: App-UI.
- `rusqlite`: lokale SQLite-Persistenz.
- Cloudflare Pages/Workers-kompatible API: optionaler Synchronisierungsdienst.

## Entwicklung

### Voraussetzungen

- Node.js 22 oder neuer.
- npm 10 oder neuer.
- Stabile Rust-Toolchain.
- Tauri 2 Plattformabhängigkeiten für dein Betriebssystem.

macOS-Entwicklung erfordert Xcode Command Line Tools. Windows-Entwicklung erfordert Microsoft C++ Build Tools; installiere auch WebView2 Runtime, falls sie fehlt.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Abhängigkeiten installieren

```bash
npm install
```

### Vorschau im Browser

```bash
npm run dev
```

Die Browser-Vorschau verwendet mock data, wenn native Tauri-APIs nicht verfügbar sind. Sie ist nützlich für UI-Arbeit, erfasst aber nicht das echte System-Clipboard.

### Desktop-App entwickeln

```bash
npm run tauri dev
```

### Build

```bash
npm run build
npm run tauri build
```

Schneller nativer Compile-Check:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## Projektstruktur

```text
.
├── src/                  # Vue-App, Store, Komponenten und API-Anbindung
├── src-tauri/            # Tauri-Konfiguration und nativer Rust-Code
├── scripts/              # Werkzeuge für Versionierung, Veröffentlichung und Updates
├── docs/                 # Betriebsdokumentation und Projektnotizen
├── key/                  # Öffentlicher Update-Schlüssel. Der private Schlüssel bleibt außerhalb von Git
└── .github/workflows/    # Desktop-Versionen bauen und signieren
```

## Funktionsweise

### Zwischenablage erfassen

Das Rust-Backend überwacht das System-Clipboard, normalisiert unterstützte Inhalte, schreibt sie in SQLite und sendet Updates an das Vue-Panel. Textähnliche Snippets werden per Content-Hash dedupliziert. Bild-Snippets werden als lokale App-Datenressourcen gespeichert und über das Tauri resource protocol gerendert.

### Textbausteine einfügen

iPaste schreibt den ausgewählten Eintrag in die Zwischenablage. Unter Windows, macOS und X11 sendet iPaste anschließend das Einfüge-Tastenkürzel. Unter Wayland fügst du den Eintrag in der Zielanwendung selbst ein. Unter macOS benötigt iPaste dazu die Berechtigung für Bedienungshilfen.

### Gespeicherte Kategorien

Verlaufseinträge und gespeicherte Kategorieeinträge sind unterschiedliche Konzepte. Verlaufseinträge laufen gemäß der Aufbewahrungsrichtlinie ab. Gespeicherte Kategorieeinträge sind explizite Snapshots, die erhalten bleiben, bis du sie löschst.

### Cloud-Synchronisierung

Die Desktop-App kann sich über eine API-Adresse und einen API-Schlüssel in Preferences mit einer selbst gehosteten iPaste sync API verbinden. Der Synchronisierungsumfang umfasst Kategorien und gespeicherte textähnliche Kategorieeinträge. Der Quellcode des Synchronisierungsdienstes wird open source veröffentlicht, sobald er bereit ist.

### Texterkennung in Bildern

macOS nutzt das systemeigene Vision framework. Windows führt PaddleOCR PP-OCRv6 mit ONNX Runtime im Prozess aus; Tiny- und Small-Modelle können in den App-Einstellungen installiert werden.

## Mitwirken

Issues, Ideen und Pull Requests sind willkommen.

Führe vor dem Einreichen eines Pull Requests mindestens Folgendes aus:

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

Bitte halte das Projekt local-first, datenschutzbewusst und vorsichtig bei jeder Änderung, die Nutzerdaten synchronisiert. Öffne für größere Funktionen zuerst ein Issue, um Grenzen und Interaktionsdesign zu besprechen.

## Lizenz

Dieses Projekt ist unter der Apache License 2.0 lizenziert. Siehe [LICENSE](LICENSE) und [NOTICE](NOTICE).

Bei der Weiterverteilung müssen Lizenz, Copyright und NOTICE-Informationen erhalten bleiben; geänderte Dateien müssen ihre Änderungen dokumentieren.
