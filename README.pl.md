# iPaste

> Darmowy menedżer schowka z otwartym kodem źródłowym dla Windows i macOS. Lokalna historia, udostępnianie w sieci lokalnej, wklejanie plików, OCR offline i wbudowany uwierzytelniacz.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · **Polski** · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platforma](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#obsługiwane-platformy)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licencja](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste automatycznie zapisuje kopiowaną zawartość. Otwórz panel główny, wybierz wpis i naciśnij Enter, aby wkleić go z powrotem w używanej aplikacji.

## Zrzuty ekranu

![Sześć wpisów w historii schowka w dwóch kolumnach, w tym przypięty link, obraz, próbka koloru i plik PDF](docs/assets/screenshots/pl/clipboard.webp)

<details>
<summary>Udostępnij w sieci lokalnej</summary>

![Okno udostępniania w sieci lokalnej z kodem QR, linkiem i czasem pozostałym do jego wygaśnięcia](docs/assets/screenshots/pl/lan-share.webp)

</details>

<details>
<summary>Uwierzytelniacz</summary>

![Sześć kont w aplikacji uwierzytelniającej z sześciocyfrowymi kodami i okrągłymi wskaźnikami pozostałego czasu](docs/assets/screenshots/pl/authenticator.webp)

</details>

[Wypróbuj panele na stronie iPaste](https://ipaste.app/pl/#features)

## Funkcje

iPaste rozpoznaje tekst, linki, kolory, HTML, obrazy i pliki.

- **Lokalna historia schowka** — Kopiowana zawartość zapisuje się automatycznie, bez duplikatów. Wybierz, przez ile dni przechowywać historię, lub wstrzymaj zapisywanie, gdy tego potrzebujesz.
- **Przypinaj często używane treści** — Kliknij wpis prawym przyciskiem myszy i wybierz „Przypnij”. Wpis pozostanie nad nowszymi i nie zniknie po wyczyszczeniu historii.
- **Porządkuj zapisane treści** — Przechowuj często używane polecenia i odpowiedzi w kategoriach oznaczonych kolorami. Zapisane fragmenty pozostają dostępne po wyczyszczeniu historii.
- **Odwołania do plików** — iPaste zapisuje położenie jednego pliku naraz, nie jego zawartość. Dopóki oryginał jest dostępny, można wkleić plik lub jego ścieżkę.
- **Kopiowanie z dopisywaniem** — Po włączeniu tej funkcji fragmenty tekstu skopiowane w ustalonym czasie trafiają do jednego wpisu.
- **Udostępnianie w sieci lokalnej** — Kliknij prawym przyciskiem myszy tekst, obraz lub plik, aby go udostępnić. Każdy w tej samej sieci lokalnej może zeskanować kod QR lub otworzyć link bez iPaste. Link jest ważny przez pięć minut, nawet po zamknięciu okna. Aby przerwać wcześniej, wybierz „Zakończ udostępnianie”.
- **Uwierzytelniacz** — Dodaj konto przy użyciu klucza tajnego lub kodu QR i generuj sześciocyfrowe kody offline. Wybierz konto, a następnie naciśnij Enter lub kliknij dwukrotnie, aby wkleić jego kod.
- **OCR obrazów (macOS / Windows)** — W podglądzie możesz powiększać i obracać obrazy. Po rozpoznaniu tekstu zaznacz wybrane słowa bezpośrednio na obrazie i skopiuj je.

## Pobieranie

[Pobierz iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

Przed instalacją aktualizacji aplikacja sprawdza jej podpis.

## Obsługiwane platformy

| Platforma | Architektura | Stan |
| --- | --- | --- |
| Windows | x64 | Obsługiwana |
| macOS | Apple Silicon, Intel | Obsługiwana |
| Linux | x86_64 | X11 i Wayland · `.deb` / AppImage |

W sesji X11 globalny skrót otwiera panel, a Enter wkleja element do poprzedniej aplikacji. W sesji Wayland otwórz iPaste z zasobnika lub menu aplikacji, wybierz element i wklej go w aplikacji docelowej. Przechwytywanie schowka w tle zależy od kompozytora. Rozpoznawanie tekstu na obrazach jest dostępne w macOS i Windows.

W systemie Windows zainstaluj WebView2 Runtime, jeśli go brakuje. W macOS przyznaj uprawnienia w sekcji Dostępność, aby wklejać do innych aplikacji.

## Pierwsze kroki

1. Gdy iPaste działa w tle, kopiuj jak zwykle. Aby aplikacja włączała się po zalogowaniu, włącz „Uruchamiaj przy logowaniu” w ustawieniach.
2. Otwórz panel skrótem <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. W sesji Wayland otwórz iPaste z menu aplikacji lub zasobnika. Aby wyszukać wpis, naciśnij <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd>.
3. Wybierz wpis i naciśnij Enter lub kliknij go dwukrotnie. W sesji Wayland wklej go następnie w aplikacji docelowej.

W ustawieniach otwórz **Ogólne → Język**, aby wybrać jeden z 17 języków interfejsu.

## Prywatność i dane

Historia schowka i zapisane kategorie znajdują się w bazie danych SQLite na Twoim urządzeniu. Automatycznie zapisywana historia schowka nie trafia na serwer, nawet po włączeniu synchronizacji kategorii.

Aby synchronizować tekst, linki, kolory i HTML z zapisanych kategorii, podaj w ustawieniach adres API i klucz własnego serwera. Obrazy i odwołania do plików pozostają na urządzeniu.

Konta pozostają w lokalnej bazie SQLite i nie są synchronizowane. Kody TOTP powstają offline i nie trafiają do historii iPaste podczas kopiowania lub wklejania z uwierzytelniacza.

## Technologie

Tauri 2 i Rust obsługują zasobnik systemowy, globalne skróty klawiszowe i schowek. Dane trafiają do SQLite za pośrednictwem biblioteki rusqlite. Interfejs korzysta z Vue 3, TypeScript, Pinia, Vite i Tailwind CSS 4.

## Prace programistyczne

### Wymagania

Potrzebne są Node.js w wersji co najmniej 22, npm w wersji co najmniej 10 i stabilna wersja Rust. W macOS zainstaluj Xcode Command Line Tools. W Windows zainstaluj Microsoft C++ Build Tools i WebView2 Runtime.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Instalacja zależności

```bash
npm install
```

### Podgląd w przeglądarce

```bash
npm run dev
```

Podgląd w przeglądarce korzysta z przygotowanych danych. Aby uzyskać dostęp do schowka systemowego, uruchom aplikację desktopową.

### Uruchamianie aplikacji desktopowej

```bash
npm run tauri dev
```

### Budowanie aplikacji

```bash
npm run build
npm run tauri build
```

## Struktura projektu

- `src/` — Interfejs Vue i stan aplikacji
- `src-tauri/` — Konfiguracja Tauri i kod natywny w Rust
- `scripts/` — Narzędzia do wersjonowania i publikacji
- `docs/` — Dokumentacja i zrzuty ekranu
- `key/` — Klucz publiczny do weryfikacji aktualizacji
- `.github/workflows/` — Budowanie i podpisywanie wydań desktopowych

## Zasada działania

Kod w Rust obserwuje schowek, wykrywa powtarzające się wpisy tekstowe na podstawie skrótu treści i zapisuje dane w SQLite. Panel Vue otrzymuje powiadomienia o zmianach. Obrazy są zapisywane w katalogu danych aplikacji.

Podczas wklejania iPaste zapisuje wybrany fragment w schowku systemowym, a następnie wywołuje skrót wklejania w poprzednio używanej aplikacji.

W macOS rozpoznawanie tekstu obsługuje systemowy framework Vision. W Windows pobierz w ustawieniach model PP-OCRv6 Tiny lub Small. ONNX Runtime uruchamia go lokalnie.

## Jak pomóc w rozwoju projektu

Możesz zgłosić błąd lub przesłać pull request. Większe zmiany omów wcześniej w zgłoszeniu. Przed wysłaniem zmian wykonaj poniższe polecenia.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Licencja

iPaste jest udostępniany na licencji Apache 2.0. Przy dalszej dystrybucji zachowaj [licencję](LICENSE), informacje o prawach autorskich i plik [NOTICE](NOTICE). Oznacz zmodyfikowane pliki.
