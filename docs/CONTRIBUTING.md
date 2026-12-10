# Contributing to iPaste

Report bugs and discuss proposed changes in [GitHub Issues](https://github.com/iPaste-app/iPaste/issues).

## Set up your development environment

- Node.js 22 or newer and npm 10 or newer.
- The stable Rust toolchain.
- Xcode Command Line Tools on macOS.
- Microsoft C++ Build Tools and WebView2 Runtime on Windows.

Install the system dependencies on Ubuntu 22.04 or Debian 12 with the following command.

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

Install the project dependencies from the repository root.

```sh
npm install
```

Use `npm run dev` for the UI preview. Run `npm run tauri dev` to develop with the system clipboard and other native APIs.

## Check your changes

Run these checks before submitting a pull request.

```sh
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

Use `npm run tauri build` when you need a desktop installer.
