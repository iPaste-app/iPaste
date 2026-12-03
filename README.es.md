# iPaste

> Un gestor de portapapeles de escritorio local-first y cómodo para teclado que convierte copias temporales en piezas de flujo de trabajo buscables, organizadas y reutilizables.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Plataforma](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-blue)](#plataformas-compatibles)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Licencia](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste vive en la bandeja del sistema y registra el historial del portapapeles de forma local. Abre el panel con un atajo global, busca contenido anterior, pulsa Enter para pegar o guarda fragmentos usados con frecuencia en categorías para reutilizarlos a largo plazo.

## Capturas de pantalla

![Seis elementos del portapapeles en dos columnas, entre ellos un enlace fijado, una imagen, una muestra de color y un PDF](docs/assets/screenshots/es/clipboard.webp)

<details>
<summary>Compartir en la red local</summary>

![Ventana para compartir en la red local con el código QR, el enlace y el tiempo de validez](docs/assets/screenshots/es/lan-share.webp)

</details>

<details>
<summary>Autenticador</summary>

![Seis cuentas del autenticador, cada una con un código de seis dígitos y un indicador circular del tiempo restante](docs/assets/screenshots/es/authenticator.webp)

</details>

[Probar los paneles en el sitio de iPaste](https://ipaste.app/es/#features)

## Funciones

Está pensado para personas que se mueven todo el día entre chats, navegadores, terminales, herramientas de diseño, notas y editores de código. Enlaces, comandos, valores de color, prompts, plantillas de respuesta y texto de capturas de pantalla no tienen por qué perderse en archivos temporales o hilos de chat antiguos.

- Local-first: el historial del portapapeles se guarda en una base de datos SQLite local en el dispositivo actual.
- Acceso rápido: abre el panel con <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd>, o personaliza el atajo en la configuración.
- Varios tipos de contenido: texto, enlaces, colores, fragmentos HTML, imágenes y entradas de archivos del portapapeles.
- Búsqueda y flujo de teclado: optimizado para consulta rápida, selección y pegado con Enter.
- Categorías guardadas: conserva fragmentos reutilizables para código, comandos, direcciones, plantillas de respuesta, prompts y más.
- Visor de imágenes: previsualiza, amplía, rota, copia de nuevo al portapapeles y extrae texto con OCR.
- Copia acumulativa: combina temporalmente varias copias de texto en un solo fragmento mientras recopilas material.
- Haz clic derecho en un texto, una imagen o un archivo para compartirlo. En la misma red local se puede escanear el QR o abrir el enlace sin instalar iPaste. El enlace dura cinco minutos aunque cierres la ventana. Elige «Dejar de compartir» para desactivarlo antes.
- El autenticador integrado genera códigos de seis dígitos sin conexión. Selecciona una cuenta y pulsa Intro para pegar su código.
- Preferencias configurables: periodo de retención, diseño del panel, comportamiento de apertura predeterminado, atajo global, idioma y modo OCR.
- Sincronización autohospedada opcional: sincroniza solo categorías guardadas y contenido guardado de tipo texto; el historial bruto del portapapeles permanece local.
- Actualizaciones firmadas: soporte integrado del Tauri updater para versiones distribuidas mediante GitHub Releases o Cloudflare R2.

## Descarga

Descarga la compilación más reciente desde [Releases](https://github.com/iPaste-app/iPaste/releases/latest).

Destinos de la versión actual:

| Plataforma | Arquitectura | Notas |
| --- | --- | --- |
| Windows | x64 | Usa WebView2 Runtime del sistema; instálalo primero si falta. |
| macOS | Apple Silicon | El pegado automático requiere permiso de Accesibilidad. |
| macOS | Intel | El pegado automático requiere permiso de Accesibilidad. |

Linux aún no es un destino oficial. Tauri es multiplataforma, pero este repositorio se centra actualmente en validar macOS y Windows.

## Primeros pasos

1. Inicia iPaste. Permanece en la bandeja y empieza a escuchar el portapapeles.
2. Copia texto, enlaces, colores o imágenes como de costumbre.
3. Pulsa <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> o <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> para abrir el panel.
4. Busca, selecciona un elemento y pulsa Enter para pegarlo de nuevo en la aplicación activa.
5. Guarda el contenido reutilizable a largo plazo en categorías y organízalo alrededor de tu flujo de trabajo.

El pegado automático en macOS requiere permiso de Accesibilidad. El OCR de imágenes en Windows requiere descargar un modelo PP-OCRv6 Tiny o Small desde Settings.

En los ajustes, abre **General → Idioma** para elegir entre 17 idiomas de interfaz.

## Privacidad y datos

iPaste es local-first de forma predeterminada.

- El historial del portapapeles capturado automáticamente no se sube ni se sincroniza.
- Los datos locales se guardan en una base de datos SQLite dentro del directorio de datos de la aplicación del sistema.
- Cuando la sincronización en la nube está activada, solo se sincronizan categorías y entradas guardadas de texto, enlaces, colores y HTML.
- Los fragmentos de imagen y archivo están actualmente excluidos de la carga de sincronización en la nube.
- La sincronización en la nube requiere tu propia dirección de API y clave de API.
- El updater verifica los artefactos de versión firmados antes de la instalación.

Si tu portapapeles suele contener contraseñas, claves, datos de clientes o contenido interno de la empresa, confirma las reglas de seguridad de tu equipo antes de usar cualquier gestor de portapapeles.

## Plataformas compatibles

| Plataforma | Estado | Notas |
| --- | --- | --- |
| macOS | Compatible | OCR usa el framework Vision del sistema; el pegado automático requiere permiso de Accesibilidad. |
| Windows | Compatible | OCR usa ONNX Runtime integrado y modelos PP-OCRv6 descargables. |
| Linux | Sin soporte oficial | Por el momento no hay versión oficial ni validación completa. |

## Tecnologías

- Tauri 2: shell de escritorio, bandeja, ventanas, updater e integración del sistema.
- Rust: captura del portapapeles, almacenamiento SQLite, atajos globales, automatización de pegado, pipeline de OCR y orquestación de sincronización.
- Vue 3, TypeScript, Pinia, Vite, Tailwind CSS 4: interfaz de la app.
- `rusqlite`: persistencia SQLite local.
- API compatible con Cloudflare Pages/Workers: servicio de sincronización opcional.

## Desarrollo

### Requisitos

- Node.js 22 o posterior.
- npm 10 o posterior.
- Versión estable de Rust.
- Dependencias de plataforma de Tauri 2 para tu sistema operativo.

El desarrollo en macOS requiere Xcode Command Line Tools. El desarrollo en Windows requiere Microsoft C++ Build Tools; instala también WebView2 Runtime si falta.

### Instalar dependencias

```bash
npm install
```

### Vista previa en el navegador

```bash
npm run dev
```

La vista previa en el navegador usa mock data cuando las API nativas de Tauri no están disponibles. Es útil para trabajo de UI, pero no captura el portapapeles real del sistema.

### Desarrollo de la aplicación de escritorio

```bash
npm run tauri dev
```

### Compilación

```bash
npm run build
npm run tauri build
```

Comprobación rápida de compilación nativa:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## Estructura del proyecto

```text
.
├── src/                  # Aplicación Vue, estado, componentes y acceso a la API
├── src-tauri/            # Configuración de Tauri y código nativo en Rust
├── scripts/              # Herramientas de versionado, publicación y distribución
├── docs/                 # Documentación operativa y notas del proyecto
├── key/                  # Clave pública de actualizaciones. La clave privada queda fuera de Git
└── .github/workflows/    # Compilación y firma de las versiones de escritorio
```

## Funcionamiento

### Captura del portapapeles

El backend de Rust escucha el portapapeles del sistema, normaliza el contenido admitido, lo escribe en SQLite y emite actualizaciones al panel de Vue. Los fragmentos de tipo texto se deduplican mediante hash de contenido. Los fragmentos de imagen se guardan como recursos de datos locales de la app y se renderizan mediante el Tauri resource protocol.

### Pegar fragmentos

Al pegar desde iPaste, la app escribe el fragmento seleccionado de nuevo en el portapapeles del sistema y luego dispara el atajo de pegado de la plataforma. El pegado directo en macOS requiere permiso de Accesibilidad.

### Categorías guardadas

Los elementos del historial y los elementos de categorías guardadas son conceptos distintos. Los elementos del historial caducan según la política de retención. Los elementos de categorías guardadas son capturas explícitas que se mantienen hasta que las elimines.

### Sincronización en la nube

La app de escritorio puede conectarse a una iPaste sync API autohospedada usando una dirección de API y una clave de API en Preferences. El alcance de la sincronización incluye categorías y elementos de categoría guardados de tipo texto. El código fuente del servicio de sincronización se publicará como open source cuando esté listo.

### Reconocimiento de texto en imágenes

macOS usa el framework Vision del sistema. Windows ejecuta PaddleOCR PP-OCRv6 dentro del proceso con ONNX Runtime; los modelos Tiny y Small se instalan desde las preferencias.

## Cómo contribuir

Se agradecen Issues, ideas y Pull Requests.

Antes de enviar un Pull Request, ejecuta al menos:

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

Mantén el proyecto local-first, consciente de la privacidad y cuidadoso con cualquier cambio que sincronice datos de usuario. Para funciones grandes, abre primero un Issue para discutir límites y diseño de interacción.

## Licencia

Este proyecto está licenciado bajo Apache License 2.0. Consulta [LICENSE](LICENSE) y [NOTICE](NOTICE).

Al redistribuir, conserva la licencia, el copyright y la información de NOTICE; los archivos modificados deben documentar sus cambios.
