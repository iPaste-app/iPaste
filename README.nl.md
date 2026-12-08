# iPaste

> Gratis, opensource klembordbeheerder voor Windows en macOS met lokale geschiedenis, delen via het lokale netwerk, bestanden plakken, offline tekstherkenning en een ingebouwde authenticator.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · **Nederlands** · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#ondersteunde-platforms)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licentie](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste houdt automatisch bij wat je kopieert. Open het hoofdvenster, selecteer een item en druk op Enter om het te plakken in de app die je gebruikte.

## Schermafbeeldingen

![Zes items uit de klembordgeschiedenis in twee kolommen, waaronder een vastgezette link, een afbeelding, een kleurstaal en een pdf](docs/assets/screenshots/nl/clipboard.webp)

<details>
<summary>Delen via lokaal netwerk</summary>

![Venster voor delen via het lokale netwerk met een QR-code, een link en de resterende tijd](docs/assets/screenshots/nl/lan-share.webp)

</details>

<details>
<summary>Authenticator</summary>

![Zes accounts in de authenticator, elk met een zescijferige code en een ring die de resterende tijd aangeeft](docs/assets/screenshots/nl/authenticator.webp)

</details>

[Probeer de panelen op de website van iPaste](https://ipaste.app/nl/#features)

## Functies

iPaste herkent tekst, links, kleuren, HTML, afbeeldingen en bestanden.

- **Lokale klembordgeschiedenis** — Gekopieerde inhoud wordt automatisch opgeslagen, zonder duplicaten. Kies hoeveel dagen je de geschiedenis wilt bewaren of pauzeer het bijhouden wanneer dat nodig is.
- **Zet veelgebruikte inhoud vast** — Klik met de rechtermuisknop op een item en kies Vastmaken. Het item blijft boven nieuwere items staan, ook als je de geschiedenis wist.
- **Orden bewaarde inhoud** — Bewaar veelgebruikte opdrachten en antwoorden in categorieën met een eigen kleur. De opgeslagen fragmenten blijven beschikbaar als je de geschiedenis wist.
- **Bestandsverwijzingen** — iPaste bewaart de locatie van één bestand tegelijk, niet de inhoud. Zolang het origineel toegankelijk is, kun je het bestand of het pad plakken.
- **Cumulatief kopiëren** — Als deze optie aanstaat, worden tekstfragmenten die je binnen de ingestelde tijd kopieert samengevoegd tot één item.
- **Deel via je lokale netwerk** — Klik met de rechtermuisknop op tekst, een afbeelding of een bestand om het te delen. Op hetzelfde lokale netwerk kan iedereen de QR-code scannen of de link openen zonder iPaste. De link blijft vijf minuten geldig, ook als je het venster sluit. Kies Delen stoppen om eerder te stoppen.
- **Authenticator** — Voeg accounts toe met een geheime sleutel of QR-code en maak offline zescijferige codes aan. Selecteer een account en druk op Enter of dubbelklik om de code te plakken.
- **Tekstherkenning (macOS / Windows)** — In de afbeeldingsviewer kun je zoomen en draaien. Na de tekstherkenning kun je woorden rechtstreeks in de afbeelding selecteren en kopiëren.

## Downloaden

[Download iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

De app controleert de handtekening van een update voordat deze wordt geïnstalleerd.

## Ondersteunde platforms

| Platform | Architectuur | Status |
| --- | --- | --- |
| Windows | x64 | Ondersteund |
| macOS | Apple Silicon, Intel | Ondersteund |
| Linux | x86_64 | X11 en Wayland · `.deb` / AppImage |

Op X11 open je het paneel met de globale sneltoets en plak je met Enter in de vorige app. Op Wayland open je iPaste via het systeemvak of het toepassingenmenu, kies je een item en plak je het zelf in de doelapp. Het bijhouden van het klembord op de achtergrond hangt af van de compositor. Tekstherkenning in afbeeldingen is beschikbaar op macOS en Windows.

Installeer op Windows het WebView2 Runtime als dit nog ontbreekt. Geef op macOS toestemming voor Toegankelijkheid om in andere apps te plakken.

## Aan de slag

1. Laat iPaste op de achtergrond draaien en kopieer zoals je gewend bent. Wil je iPaste automatisch openen bij het inloggen? Zet Starten bij inloggen aan in de instellingen.
2. Open het paneel met <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. Open iPaste op Wayland via het toepassingenmenu of het systeemvak. Zoek met <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd>.
3. Selecteer een item en druk op Enter of dubbelklik erop. Plak het op Wayland vervolgens in de doelapp.

Kies in de instellingen onder **Algemeen → Taal** uit 17 interfacetalen.

## Privacy en gegevens

De geschiedenis en de bewaarde categorieën staan in een SQLite-database op je apparaat. Automatisch vastgelegde klembordgeschiedenis wordt niet geüpload, ook niet als je categorieën synchroniseert.

Vul bij de instellingen het API-adres en de sleutel van je eigen server in om tekst, links, kleuren en HTML uit opgeslagen categorieën te synchroniseren. Afbeeldingen en bestandsverwijzingen blijven op het apparaat.

Accounts blijven in de lokale SQLite-database en worden niet gesynchroniseerd. TOTP-codes worden offline aangemaakt en komen niet in de iPaste-geschiedenis als je ze vanuit de authenticator kopieert of plakt.

## Technologie

iPaste gebruikt Tauri 2 en Rust voor het systeemvak, globale sneltoetsen en het klembord. Gegevens worden via rusqlite in SQLite opgeslagen. De interface gebruikt Vue 3, TypeScript, Pinia, Vite en Tailwind CSS 4.

## Ontwikkeling

### Vereisten

Installeer Node.js 22 of hoger, npm 10 of hoger en de stabiele versie van Rust. Installeer op macOS de Xcode Command Line Tools. Voor Windows zijn Microsoft C++ Build Tools en de WebView2 Runtime nodig.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Afhankelijkheden installeren

```bash
npm install
```

### Voorbeeld in de browser

```bash
npm run dev
```

De browserversie toont vooraf ingevulde gegevens. Start de desktopapp om het systeemklembord te gebruiken.

### De desktopapp starten

```bash
npm run tauri dev
```

### Bouwen

```bash
npm run build
npm run tauri build
```

## Projectstructuur

- `src/` — Vue-interface en applicatiestatus
- `src-tauri/` — Tauri-configuratie en native Rust-code
- `scripts/` — Hulpmiddelen voor versiebeheer en distributie
- `docs/` — Documentatie en schermafbeeldingen
- `key/` — Publieke sleutel voor updates
- `.github/workflows/` — Desktopversies bouwen en ondertekenen

## Werking

De Rust-code volgt het systeemklembord, herkent dubbele tekstfragmenten aan de hash van hun inhoud en schrijft de gegevens naar SQLite. Het Vue-paneel krijgt een melding bij wijzigingen. Afbeeldingen worden in de gegevensmap van de app bewaard.

Bij het plakken schrijft iPaste het gekozen fragment naar het systeemklembord en stuurt de sneltoets voor plakken naar de app waarin je werkte.

macOS gebruikt het Vision-framework van het systeem. Download in Windows het model PP-OCRv6 Tiny of Small via de instellingen. ONNX Runtime voert de tekstherkenning offline uit.

## Bijdragen

Foutmeldingen en pull requests zijn welkom. Bespreek grote wijzigingen eerst in een issue. Voer deze opdrachten uit voordat je een pull request indient.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Licentie

iPaste valt onder de Apache-licentie 2.0. Behoud bij herdistributie de [licentie](LICENSE), de auteursrechtvermeldingen en het bestand [NOTICE](NOTICE). Vermeld welke bestanden je hebt gewijzigd.
