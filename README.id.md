# iPaste

> Pengelola papan klip gratis dan sumber terbuka untuk Windows dan macOS, dengan riwayat lokal, berbagi lewat jaringan lokal, penempelan berkas, OCR luring, dan autentikator bawaan.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · **Bahasa Indonesia** · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#platform-yang-didukung)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Lisensi](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste otomatis mencatat apa yang Anda salin. Buka panel utama, pilih item, lalu tekan Enter untuk menempelkannya kembali ke aplikasi yang sedang digunakan.

## Tangkapan layar

![Enam item riwayat papan klip dalam dua kolom, termasuk tautan yang disematkan, gambar, sampel warna, dan berkas PDF](docs/assets/screenshots/id/clipboard.webp)

<details>
<summary>Bagikan lewat jaringan lokal</summary>

![Jendela berbagi di jaringan lokal dengan kode QR, tautan, dan sisa masa berlaku](docs/assets/screenshots/id/lan-share.webp)

</details>

<details>
<summary>Autentikator</summary>

![Enam akun di autentikator, masing-masing dengan kode enam digit dan indikator waktu berbentuk lingkaran](docs/assets/screenshots/id/authenticator.webp)

</details>

[Coba panel di situs iPaste](https://ipaste.app/id/#features)

## Fitur

iPaste mengenali teks, tautan, warna, HTML, gambar, dan berkas.

- **Riwayat papan klip lokal** — Konten yang disalin tersimpan otomatis tanpa duplikat. Tentukan berapa hari riwayat disimpan atau jeda pencatatan saat diperlukan.
- **Sematkan konten yang sering dipakai** — Klik kanan sebuah item dan pilih Sematkan. Item itu tetap di atas item baru dan tidak ikut terhapus saat riwayat dibersihkan.
- **Atur konten tersimpan** — Kelompokkan perintah dan balasan yang sering digunakan dalam kategori berwarna. Cuplikan tersimpan tetap tersedia setelah riwayat dihapus.
- **Referensi berkas** — iPaste mencatat lokasi satu berkas setiap kali, bukan isinya. Selama berkas asli masih dapat diakses, Anda bisa menempelkan berkas atau jalurnya.
- **Salin gabung** — Saat aktif, cuplikan teks yang disalin dalam selang waktu yang ditentukan digabungkan menjadi satu item.
- **Berbagi lewat jaringan lokal** — Klik kanan teks, gambar, atau berkas untuk membagikannya. Pengguna di jaringan lokal yang sama dapat memindai kode QR atau membuka tautan tanpa iPaste. Tautan berlaku lima menit meskipun jendela ditutup. Pilih Akhiri berbagi untuk berhenti lebih awal.
- **Autentikator** — Tambahkan akun dengan kunci rahasia atau kode QR dan buat kode enam digit secara luring. Pilih akun, lalu tekan Enter atau klik dua kali untuk menempelkan kodenya.
- **OCR gambar (macOS / Windows)** — Anda dapat memperbesar atau memutar gambar di penampil. Setelah teks dikenali, pilih dan salin kata langsung dari gambar.

## Unduhan

[Unduh iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

Aplikasi memverifikasi tanda tangan pembaruan sebelum memasangnya.

## Platform yang didukung

| Platform | Arsitektur | Status |
| --- | --- | --- |
| Windows | x64 | Didukung |
| macOS | Apple Silicon, Intel | Didukung |
| Linux | x86_64 | X11 dan Wayland · `.deb` / AppImage |

Di X11, pintasan global membuka panel dan Enter menempelkan item ke aplikasi sebelumnya. Di Wayland, buka iPaste dari baki sistem atau menu aplikasi, pilih item, lalu tempelkan di aplikasi tujuan. Perekaman papan klip di latar belakang bergantung pada dukungan kompositor. OCR gambar tersedia di macOS dan Windows.

Di Windows, pasang WebView2 Runtime jika belum terpasang. Di macOS, berikan izin Aksesibilitas agar dapat menempel ke aplikasi lain.

## Memulai

1. Biarkan iPaste berjalan di latar belakang, lalu salin seperti biasa. Agar aplikasi terbuka saat Anda masuk, aktifkan opsi Jalankan saat masuk di pengaturan.
2. Buka panel dengan <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. Di Wayland, buka iPaste dari menu aplikasi atau baki sistem. Gunakan <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> untuk mencari.
3. Pilih item, lalu tekan Enter atau klik dua kali. Di Wayland, tempelkan item tersebut di aplikasi tujuan.

Di pengaturan, buka **Umum → Bahasa** untuk memilih salah satu dari 17 bahasa antarmuka.

## Privasi dan data

Riwayat papan klip dan kategori tersimpan berada di basis data SQLite pada perangkat Anda. Riwayat papan klip yang dicatat otomatis tidak diunggah, meskipun sinkronisasi kategori diaktifkan.

Untuk menyinkronkan teks, tautan, warna, dan HTML dalam kategori tersimpan, masukkan alamat API dan kunci server Anda di pengaturan. Gambar dan referensi berkas tetap berada di perangkat.

Akun tetap tersimpan di basis data SQLite lokal dan tidak disinkronkan. Kode TOTP dibuat secara luring dan tidak masuk ke riwayat iPaste saat disalin atau ditempel dari autentikator.

## Teknologi

iPaste menggunakan Tauri 2 dan Rust untuk mengakses baki sistem, pintasan global, dan papan klip. Data disimpan di SQLite melalui rusqlite. Antarmuka dibangun dengan Vue 3, TypeScript, Pinia, Vite, dan Tailwind CSS 4.

## Pengembangan

### Persyaratan

Siapkan Node.js 22 atau lebih baru, npm 10 atau lebih baru, dan Rust versi stabil. Di macOS, pasang Xcode Command Line Tools. Di Windows, pasang Microsoft C++ Build Tools dan WebView2 Runtime.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Memasang dependensi

```bash
npm install
```

### Pratinjau di peramban

```bash
npm run dev
```

Pratinjau di peramban menggunakan data bawaan. Jalankan aplikasi desktop untuk mengakses papan klip sistem.

### Menjalankan aplikasi desktop

```bash
npm run tauri dev
```

### Membangun aplikasi

```bash
npm run build
npm run tauri build
```

## Struktur proyek

- `src/` — Antarmuka Vue dan status aplikasi
- `src-tauri/` — Konfigurasi Tauri dan kode Rust
- `scripts/` — Alat pengelolaan versi dan distribusi
- `docs/` — Dokumentasi dan tangkapan layar
- `key/` — Kunci publik untuk memverifikasi pembaruan
- `.github/workflows/` — Build dan penandatanganan rilis desktop

## Cara kerja

Kode Rust memantau papan klip, mengenali entri teks yang sama melalui hash konten, lalu mencatat data di SQLite. Panel Vue menerima pembaruan. Gambar disimpan di direktori data aplikasi.

Saat Anda menempelkan cuplikan, iPaste menulisnya kembali ke papan klip sistem dan mengirim pintasan tempel ke aplikasi yang sebelumnya aktif.

macOS menggunakan kerangka kerja Vision bawaan. Di Windows, unduh model PP-OCRv6 Tiny atau Small dari pengaturan. Setelah itu ONNX Runtime dapat mengenali teks secara luring.

## Berkontribusi

Anda dapat melaporkan masalah atau mengajukan pull request. Untuk perubahan besar, buka issue terlebih dahulu. Jalankan perintah berikut sebelum mengajukan pull request.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Lisensi

iPaste menggunakan lisensi Apache 2.0. Saat mendistribusikan ulang, sertakan [lisensi](LICENSE), pemberitahuan hak cipta, dan berkas [NOTICE](NOTICE). Tandai berkas yang telah diubah.
