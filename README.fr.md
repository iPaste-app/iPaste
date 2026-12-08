# iPaste

> Un gestionnaire de presse-papiers de bureau local-first et pensé pour le clavier, qui transforme les copies temporaires en éléments de workflow consultables, organisés et réutilisables.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Plateforme](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#plateformes-prises-en-charge)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licence](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste vit dans la zone de notification et enregistre l'historique du presse-papiers localement. Ouvrez le panneau avec un raccourci global, recherchez du contenu précédent, appuyez sur Enter pour coller, ou enregistrez les extraits utilisés fréquemment dans des catégories pour les réutiliser durablement.

## Captures d’écran

![Six éléments du presse-papiers répartis sur deux colonnes, dont un lien épinglé, une image, un échantillon de couleur et un PDF](docs/assets/screenshots/fr/clipboard.webp)

<details>
<summary>Partager sur le réseau local</summary>

![Fenêtre de partage sur le réseau local avec le code QR, le lien et le temps restant](docs/assets/screenshots/fr/lan-share.webp)

</details>

<details>
<summary>Authentificateur</summary>

![Six comptes dans l’authentificateur, chacun avec son code à six chiffres et un indicateur circulaire du temps restant](docs/assets/screenshots/fr/authenticator.webp)

</details>

[Essayer les panneaux sur le site d’iPaste](https://ipaste.app/fr/#features)

## Fonctionnalités

Il est conçu pour les personnes qui passent toute la journée entre messageries, navigateurs, terminaux, outils de design, notes et éditeurs de code. Liens, commandes, valeurs de couleur, prompts, modèles de réponse et texte de captures d'écran n'ont pas besoin de disparaître dans des fichiers temporaires ou d'anciens fils de discussion.

- Local-first: l'historique du presse-papiers est stocké dans une base SQLite locale sur l'appareil actuel.
- Accès rapide: ouvrez le panneau avec <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd>, ou personnalisez le raccourci dans les paramètres.
- Plusieurs types de contenu: texte, liens, couleurs, extraits HTML, images et entrées de fichiers du presse-papiers.
- Recherche et navigation au clavier: optimisé pour retrouver rapidement, sélectionner et coller avec Enter.
- Catégories enregistrées: conservez des extraits réutilisables pour du code, des commandes, des adresses, des modèles de réponse, des prompts et plus encore.
- La visionneuse permet de prévisualiser, agrandir, faire pivoter et copier les images. Sous macOS et Windows, elle permet aussi d’en extraire le texte.
- Copie par ajout: fusionnez temporairement plusieurs copies de texte en un seul extrait pendant que vous rassemblez du contenu.
- Faites un clic droit sur un texte, une image ou un fichier pour le partager. Sur le même réseau local, scannez le QR code ou ouvrez le lien sans installer iPaste. Le lien reste actif cinq minutes, même si vous fermez la fenêtre. Pour le couper plus tôt, choisissez « Arrêter le partage ».
- L’authentificateur intégré génère des codes à six chiffres hors ligne. Sélectionnez un compte et appuyez sur Entrée pour coller son code.
- Préférences configurables: durée de conservation, disposition du panneau, comportement d'ouverture par défaut, raccourci global, langue et mode OCR (sous Windows).
- Synchronisation autohébergée facultative: synchronise uniquement les catégories enregistrées et le contenu textuel enregistré; l'historique brut du presse-papiers reste local.
- Mises à jour signées: prise en charge du Tauri updater intégré pour les versions distribuées via GitHub Releases ou Cloudflare R2.

## Téléchargement

Téléchargez la dernière version depuis [Releases](https://github.com/iPaste-app/iPaste/releases/latest).

Cibles de la version actuelle:

| Plateforme | Architecture | Remarques |
| --- | --- | --- |
| Windows | x64 | Utilise WebView2 Runtime du système; installez-le d'abord s'il manque. |
| macOS | Apple Silicon | Le collage automatique nécessite l'autorisation Accessibilité. |
| macOS | Intel | Le collage automatique nécessite l'autorisation Accessibilité. |
| Linux | x86_64 | `.deb` / AppImage |

Sous X11, le raccourci global ouvre le panneau et la touche Entrée colle l’élément dans l’application précédente. Sous Wayland, ouvrez iPaste depuis la zone de notification ou le menu des applications, choisissez un élément et collez-le dans l’application cible. La capture en arrière-plan dépend du compositeur.

## Premiers pas

1. Lancez iPaste. Il reste dans la zone de notification et commence à écouter le presse-papiers.
2. Copiez du texte, des liens, des couleurs ou des images comme d'habitude.
3. Ouvrez le panneau avec <kbd>⌘⇧V</kbd> sur macOS ou <kbd>Ctrl+Shift+V</kbd> sous Windows et X11. Sous Wayland, ouvrez iPaste depuis le menu des applications ou la zone de notification.
4. Recherchez un élément, sélectionnez-le et appuyez sur Entrée. Sous Wayland, collez-le ensuite dans l’application cible.
5. Enregistrez le contenu réutilisable à long terme dans des catégories et organisez-le autour de votre workflow.

Le collage automatique sur macOS nécessite l'autorisation Accessibilité. L'OCR d'image sur Windows nécessite de télécharger un modèle PP-OCRv6 Tiny ou Small depuis Settings.

Dans les réglages, ouvrez **Général → Langue** pour choisir parmi les 17 langues de l’interface.

## Confidentialité et données

iPaste est local-first par défaut.

- L'historique du presse-papiers capturé automatiquement n'est ni téléversé ni synchronisé.
- Les données locales sont stockées dans une base SQLite sous le répertoire de données d'application du système.
- Lorsque la synchronisation cloud est activée, seules les catégories et les entrées enregistrées de texte, lien, couleur et HTML sont synchronisées.
- Les extraits d'image et de fichier sont actuellement exclus de la charge utile de synchronisation cloud.
- La synchronisation cloud nécessite votre propre adresse d'API et votre propre clé d'API.
- L'updater vérifie les artefacts de version signés avant l'installation.

Si votre presse-papiers contient souvent des mots de passe, clés, données client ou contenus internes à l'entreprise, confirmez les règles de sécurité de votre équipe avant d'utiliser un gestionnaire de presse-papiers.

## Plateformes prises en charge

| Plateforme | État | Remarques |
| --- | --- | --- |
| macOS | Prise en charge | L'OCR utilise le framework Vision du système; le collage automatique nécessite l'autorisation Accessibilité. |
| Windows | Prise en charge | L'OCR utilise ONNX Runtime intégré et des modèles PP-OCRv6 téléchargeables. |
| Linux | X11 et Wayland | La reconnaissance de texte dans les images est disponible sous macOS et Windows. |

## Technologies

- Tauri 2: shell de bureau, zone de notification, fenêtres, updater et intégration système.
- Rust: capture du presse-papiers, stockage SQLite, raccourcis globaux, automatisation du collage, pipeline OCR et orchestration de la synchronisation.
- Vue 3, TypeScript, Pinia, Vite, Tailwind CSS 4: interface de l'application.
- `rusqlite`: persistance SQLite locale.
- API compatible Cloudflare Pages/Workers: service de synchronisation facultatif.

## Développement

### Prérequis

- Node.js 22 ou plus récent.
- npm 10 ou plus récent.
- Version stable de Rust.
- Dépendances de plateforme Tauri 2 pour votre système d'exploitation.

Le développement sur macOS nécessite Xcode Command Line Tools. Le développement sur Windows nécessite Microsoft C++ Build Tools; installez aussi WebView2 Runtime s'il manque.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Installation des dépendances

```bash
npm install
```

### Aperçu dans le navigateur

```bash
npm run dev
```

L'aperçu navigateur utilise mock data lorsque les API natives Tauri ne sont pas disponibles. Il est utile pour le travail d'interface, mais il ne capture pas le vrai presse-papiers du système.

### Développement de l’application de bureau

```bash
npm run tauri dev
```

### Compilation

```bash
npm run build
npm run tauri build
```

Vérification rapide de compilation native:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## Structure du projet

```text
.
├── src/                  # Application Vue, état, composants et accès à l’API
├── src-tauri/            # Configuration de Tauri et code natif en Rust
├── scripts/              # Outils de versionnage, de publication et de distribution
├── docs/                 # Documentation d’exploitation et notes du projet
├── key/                  # Clé publique de mise à jour. La clé privée reste hors de Git
└── .github/workflows/    # Compilation et signature des versions de bureau
```

## Fonctionnement

### Capture du presse-papiers

Le backend Rust écoute le presse-papiers du système, normalise le contenu pris en charge, l'écrit dans SQLite et émet des mises à jour vers le panneau Vue. Les extraits de type texte sont dédupliqués par hash de contenu. Les extraits d'image sont stockés comme ressources de données locales de l'application et rendus via le Tauri resource protocol.

### Collage des extraits

iPaste copie l’extrait sélectionné dans le presse-papiers. Sous Windows, macOS et X11, l’application envoie ensuite le raccourci de collage. Sous Wayland, collez l’extrait dans l’application cible. Sous macOS, le collage automatique nécessite l’autorisation Accessibilité.

### Catégories enregistrées

Les éléments d'historique et les éléments de catégories enregistrées sont deux concepts différents. Les éléments d'historique expirent selon la politique de conservation. Les éléments de catégories enregistrées sont des instantanés explicites conservés jusqu'à leur suppression.

### Synchronisation dans le cloud

L'application de bureau peut se connecter à une iPaste sync API autohébergée en utilisant une adresse d'API et une clé d'API dans Preferences. Le périmètre de synchronisation inclut les catégories et les éléments de catégorie enregistrés de type texte. Le code source du service de synchronisation sera publié en open source lorsqu'il sera prêt.

### Reconnaissance de texte dans les images

macOS utilise le framework Vision du système. Windows exécute PaddleOCR PP-OCRv6 dans le processus avec ONNX Runtime ; les modèles Tiny et Small s'installent depuis les préférences.

## Contribuer

Les Issues, idées et Pull Requests sont les bienvenues.

Avant d'envoyer une Pull Request, exécutez au minimum:

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

Veuillez garder le projet local-first, respectueux de la vie privée et prudent avec tout changement qui synchronise des données utilisateur. Pour les fonctionnalités plus importantes, ouvrez d'abord une Issue afin de discuter des limites et du design d'interaction.

## Licence

Ce projet est sous licence Apache License 2.0. Consultez [LICENSE](LICENSE) et [NOTICE](NOTICE).

Lors de la redistribution, conservez la licence, le copyright et les informations NOTICE; les fichiers modifiés doivent documenter leurs changements.
