# iPaste

> Gestore degli appunti gratuito e open source per Windows e macOS, con cronologia locale, condivisione in rete locale, incolla di file, OCR offline e autenticatore integrato.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · **Italiano** · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Piattaforma](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#piattaforme-supportate)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licenza](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste registra automaticamente ciò che copi. Apri il pannello principale, seleziona un elemento e premi Invio per incollarlo nell’app che stavi usando.

## Schermate

![Sei elementi degli appunti su due colonne, tra cui un link fissato, un’immagine, un campione di colore e un PDF](docs/assets/screenshots/it/clipboard.webp)

<details>
<summary>Condividi in rete locale</summary>

![Finestra di condivisione in rete locale con codice QR, link e tempo residuo](docs/assets/screenshots/it/lan-share.webp)

</details>

<details>
<summary>Autenticatore</summary>

![Sei account nell’autenticatore, ciascuno con un codice a sei cifre e un indicatore circolare del tempo residuo](docs/assets/screenshots/it/authenticator.webp)

</details>

[Prova i pannelli sul sito di iPaste](https://ipaste.app/it/#features)

## Funzionalità

iPaste riconosce testi, link, colori, HTML, immagini e file.

- **Cronologia locale degli appunti** — Il contenuto copiato viene salvato automaticamente, senza duplicati. Scegli per quanti giorni conservare la cronologia o sospendi la registrazione quando serve.
- **Fissa i contenuti che usi spesso** — Fai clic con il tasto destro su un elemento e scegli Fissa. Resterà sopra gli elementi nuovi e non verrà rimosso quando svuoti la cronologia.
- **Organizza i contenuti salvati** — Raccogli comandi e risposte frequenti in categorie contraddistinte da colori. I frammenti salvati restano disponibili quando svuoti la cronologia.
- **Riferimenti a file** — iPaste salva la posizione di un file alla volta, non il suo contenuto. Puoi incollare il file o il suo percorso finché l’originale è accessibile.
- **Copia cumulativa** — Quando attivi questa opzione, i frammenti di testo copiati nell’intervallo impostato vengono riuniti in un solo elemento.
- **Condividi in rete locale** — Fai clic con il tasto destro su un testo, un’immagine o un file per condividerlo. Chi è sulla stessa rete può scansionare il codice QR o aprire il link senza iPaste. Il link dura cinque minuti, anche se chiudi la finestra. Scegli Termina condivisione per interromperla prima.
- **Autenticatore** — Aggiungi account con una chiave segreta o un codice QR e genera codici a sei cifre offline. Seleziona un account, poi premi Invio o fai doppio clic per incollarne il codice.
- **OCR immagini (macOS / Windows)** — Nel visualizzatore puoi ingrandire e ruotare le immagini. Dopo il riconoscimento puoi selezionare e copiare il testo direttamente dall’immagine.

## Download

[Scarica iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

Prima dell’installazione viene verificata la firma dell’aggiornamento.

## Piattaforme supportate

| Piattaforma | Architettura | Stato |
| --- | --- | --- |
| Windows | x64 | Supportata |
| macOS | Apple Silicon, Intel | Supportata |
| Linux | x86_64 | X11 e Wayland · `.deb` / AppImage |

Su X11 la scorciatoia globale apre il pannello e Invio incolla nell’app precedente. Su Wayland apri iPaste dall’area di notifica o dal menu delle applicazioni, scegli un elemento e incollalo nell’app di destinazione. L’acquisizione in background dipende dal compositore. L’OCR delle immagini è disponibile su macOS e Windows.

Su Windows, installa WebView2 Runtime se manca. Su macOS, concedi il permesso di Accessibilità per incollare in altre app.

## Primi passi

1. Con iPaste in esecuzione in background, copia come al solito. Per avviarlo quando accedi, attiva Avvia all’accesso nelle impostazioni.
2. Apri il pannello con <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. Su Wayland apri iPaste dal menu delle applicazioni o dall’area di notifica. Per cercare usa <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd>.
3. Seleziona un elemento e premi Invio o fai doppio clic. Su Wayland incollalo nell’app di destinazione.

Nelle impostazioni, apri **Generali → Lingua** per scegliere una delle 17 lingue dell’interfaccia.

## Privacy e dati

La cronologia e le categorie salvate risiedono in un database SQLite sul tuo dispositivo. La cronologia registrata automaticamente non viene caricata su un server, anche se attivi la sincronizzazione delle categorie.

Per sincronizzare testi, link, colori e HTML delle categorie salvate, inserisci nelle impostazioni l’indirizzo API e la chiave del tuo server. Immagini e riferimenti ai file restano sul dispositivo.

Gli account restano nel database SQLite locale e non vengono sincronizzati. I codici TOTP sono generati offline e non compaiono nella cronologia di iPaste se copiati o incollati dall’autenticatore.

## Tecnologie

iPaste usa Tauri 2 e Rust per l’area di notifica, le scorciatoie globali e gli appunti di sistema. I dati sono salvati in SQLite tramite rusqlite. L’interfaccia usa Vue 3, TypeScript, Pinia, Vite e Tailwind CSS 4.

## Sviluppo

### Requisiti

Servono Node.js 22 o successivo, npm 10 o successivo e Rust stabile. Su macOS installa gli Xcode Command Line Tools. Su Windows installa Microsoft C++ Build Tools e WebView2 Runtime.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Installare le dipendenze

```bash
npm install
```

### Anteprima nel browser

```bash
npm run dev
```

L’anteprima nel browser usa dati predefiniti. Per accedere agli appunti di sistema avvia l’app desktop.

### Sviluppo dell’app desktop

```bash
npm run tauri dev
```

### Compilazione

```bash
npm run build
npm run tauri build
```

## Struttura del progetto

- `src/` — Interfaccia Vue e stato dell’app
- `src-tauri/` — Configurazione Tauri e codice nativo Rust
- `scripts/` — Strumenti per le versioni e la distribuzione
- `docs/` — Documentazione e schermate
- `key/` — Chiave pubblica degli aggiornamenti
- `.github/workflows/` — Compilazione e firma delle versioni desktop

## Come funziona

Il codice Rust monitora gli appunti, riconosce i testi duplicati tramite l’hash del contenuto e scrive le voci in SQLite. Il pannello Vue riceve gli aggiornamenti. Le immagini vengono salvate nella directory dei dati dell’app.

Quando incolli un frammento, iPaste lo scrive negli appunti di sistema e invia la scorciatoia per incollare all’app che stavi usando.

macOS usa il framework Vision. Su Windows scarica il modello PP-OCRv6 Tiny o Small dalle impostazioni. ONNX Runtime esegue il riconoscimento offline.

## Come contribuire

Puoi segnalare problemi e proporre pull request. Per modifiche estese, apri prima una issue. Prima di inviare una pull request, esegui questi comandi.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Licenza

iPaste è distribuito con licenza Apache 2.0. In caso di ridistribuzione, conserva la [licenza](LICENSE), gli avvisi di copyright e il file [NOTICE](NOTICE). Indica quali file hai modificato.
