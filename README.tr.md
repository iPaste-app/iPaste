# iPaste

> Windows ve macOS için ücretsiz, açık kaynaklı pano yöneticisi. Yerel geçmiş, yerel ağda paylaşım, dosya yapıştırma, çevrimdışı OCR ve yerleşik kimlik doğrulayıcı.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · **Türkçe** · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#desteklenen-platformlar)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Lisans](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste kopyaladıklarınızı otomatik olarak kaydeder. Ana paneli açın, bir öğe seçin ve Enter’a basarak kullandığınız uygulamaya yapıştırın.

## Ekran görüntüleri

![Pano geçmişinde iki sütuna dizilmiş altı öğe arasında sabitlenmiş bir bağlantı, bir görsel, bir renk örneği ve bir PDF dosyası](docs/assets/screenshots/tr/clipboard.webp)

<details>
<summary>Yerel ağda paylaş</summary>

![QR kodunu, paylaşım bağlantısını ve kalan süreyi gösteren yerel ağ paylaşım penceresi](docs/assets/screenshots/tr/lan-share.webp)

</details>

<details>
<summary>Kimlik doğrulayıcı</summary>

![Doğrulayıcıdaki altı hesabın altı haneli kodları ve kalan süreyi gösteren halkalar](docs/assets/screenshots/tr/authenticator.webp)

</details>

[Panelleri iPaste sitesinde deneyin](https://ipaste.app/tr/#features)

## Özellikler

iPaste metinleri, bağlantıları, renkleri, HTML içeriğini, görselleri ve dosyaları tanır.

- **Yerel pano geçmişi** — Kopyalanan içerik, yinelenen öğeler ayıklanarak otomatik kaydedilir. Geçmişin kaç gün saklanacağını seçebilir veya kaydı gerektiğinde duraklatabilirsiniz.
- **Sık kullandığınız içerikleri sabitleyin** — Bir öğeye sağ tıklayıp Sabitle’yi seçin. Öğeyi yenilerin üstünde görürsünüz. Geçmişi temizlediğinizde de kalır.
- **Kayıtlı içerikleri düzenleyin** — Sık kullandığınız komut ve yanıtları renklerle ayrılmış kategorilerde saklayın. Geçmişi temizlediğinizde kayıtlı parçalar korunur.
- **Dosya başvuruları** — iPaste bir defada yalnızca bir dosyanın konumunu kaydeder. Özgün dosya erişilebilir olduğu sürece dosyayı veya yolunu yapıştırabilirsiniz.
- **Eklemeli kopyalama** — Bu seçenek açıkken belirlenen süre içinde kopyalanan metin parçaları tek öğede birleşir.
- **Yerel ağda paylaşın** — Bir metne, görsele veya dosyaya sağ tıklayarak paylaşın. Aynı yerel ağdakiler iPaste olmadan QR kodunu tarayabilir veya bağlantıyı açabilir. Pencereyi kapatsanız bile bağlantı beş dakika geçerlidir. Daha erken sonlandırmak için Paylaşımı bitir’i seçin.
- **Kimlik doğrulayıcı** — Gizli anahtarla veya QR koduyla hesap ekleyin ve çevrimdışı altı haneli kodlar üretin. Hesabı seçtikten sonra kodu yapıştırmak için Enter’a basın veya çift tıklayın.
- **Görsel OCR (macOS / Windows)** — Görseli görüntüleyicide büyütebilir veya döndürebilirsiniz. Tanıma tamamlandığında sözcükleri doğrudan görsel üzerinden seçip kopyalayabilirsiniz.

## İndirme

[iPaste’i indir](https://github.com/iPaste-app/iPaste/releases/latest)

Uygulama, güncellemeyi yüklemeden önce imzasını doğrular.

## Desteklenen platformlar

| Platform | Mimari | Durum |
| --- | --- | --- |
| Windows | x64 | Destekleniyor |
| macOS | Apple Silicon, Intel | Destekleniyor |
| Linux | x86_64 | X11 ve Wayland · `.deb` / AppImage |

X11 oturumunda genel kısayol paneli açar ve Enter seçilen öğeyi önceki uygulamaya yapıştırır. Wayland oturumunda iPaste’i sistem tepsisinden veya uygulama menüsünden açın, bir öğe seçin ve hedef uygulamaya yapıştırın. Panonun arka planda izlenmesi birleştiricinin desteğine bağlıdır. Görüntülerdeki metinleri tanıma özelliği macOS ve Windows’ta kullanılabilir.

Windows’ta eksikse WebView2 Runtime’ı yükleyin. macOS’ta başka uygulamalara yapıştırmak için Erişilebilirlik izni verin.

## İlk adımlar

1. iPaste arka planda çalışırken her zamanki gibi kopyalayın. Oturum açtığınızda çalışması için ayarlarda Oturum açarken başlat seçeneğini açın.
2. Paneli <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd> ile açın. Wayland’da iPaste’i uygulama menüsünden veya sistem tepsisinden açın. Aramak için <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> tuşlarına basın.
3. Bir öğe seçin ve Enter’a basın ya da çift tıklayın. Wayland’da öğeyi ardından hedef uygulamaya yapıştırın.

Ayarlarda **Genel → Dil** bölümünden 17 arayüz dili arasından seçim yapabilirsiniz.

## Gizlilik ve veriler

Pano geçmişi ve kayıtlı kategoriler cihazınızdaki SQLite veritabanında saklanır. Kategori eşitlemesi açık olsa bile otomatik kaydedilen pano geçmişi sunucuya gönderilmez.

Kaydedilen kategorilerdeki metinleri, bağlantıları, renkleri ve HTML içeriğini eşitlemek için ayarlara kendi sunucunuzun API adresini ve anahtarını girin. Görseller ve dosya başvuruları cihazda kalır.

Hesaplar yerel SQLite veritabanında kalır ve eşitlenmez. TOTP kodları çevrimdışı üretilir. Kimlik doğrulayıcıdan kopyalanan veya yapıştırılan kodlar iPaste geçmişine eklenmez.

## Teknolojiler

iPaste, sistem tepsisi, genel kısayollar ve pano erişimi için Tauri 2 ve Rust kullanır. Veriler rusqlite ile SQLite veritabanına yazılır. Arayüz Vue 3, TypeScript, Pinia, Vite ve Tailwind CSS 4 ile geliştirilmiştir.

## Geliştirme

### Gereksinimler

Node.js 22 veya üzeri, npm 10 veya üzeri ve kararlı Rust sürümü gerekir. macOS üzerinde Xcode Command Line Tools paketini, Windows üzerinde Microsoft C++ Build Tools ve WebView2 Runtime bileşenlerini kurun.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Bağımlılıkları yükleme

```bash
npm install
```

### Tarayıcıda önizleme

```bash
npm run dev
```

Tarayıcı önizlemesinde hazır veriler gösterilir. Sistem panosuna erişmek için masaüstü uygulamasını çalıştırın.

### Masaüstü uygulamasını çalıştırma

```bash
npm run tauri dev
```

### Derleme

```bash
npm run build
npm run tauri build
```

## Proje yapısı

- `src/` — Vue arayüzü ve uygulama durumu
- `src-tauri/` — Tauri yapılandırması ve Rust kodu
- `scripts/` — Sürüm ve dağıtım araçları
- `docs/` — Belgeler ve ekran görüntüleri
- `key/` — Güncellemeleri doğrulayan açık anahtar
- `.github/workflows/` — Masaüstü sürümlerini derleme ve imzalama

## Nasıl çalışır

Rust kodu sistem panosunu izler, metin girdilerindeki tekrarları içerik özetine göre belirler ve verileri SQLite’a yazar. Değişiklikler Vue paneline iletilir. Görseller uygulamanın veri dizinine kaydedilir.

Bir parçayı yapıştırdığınızda iPaste onu sistem panosuna yazar ve daha önce kullandığınız uygulamaya yapıştırma kısayolunu gönderir.

macOS, sistemin Vision altyapısını kullanır. Windows üzerinde ayarlardan PP-OCRv6 Tiny veya Small modelini indirin. ONNX Runtime, indirilen modeli çevrimdışı çalıştırır.

## Katkıda bulunma

Hata bildirebilir veya pull request gönderebilirsiniz. Kapsamlı değişiklikleri önce bir issue açarak görüşün. Pull request göndermeden önce aşağıdaki komutları çalıştırın.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Lisans

iPaste, Apache 2.0 lisansıyla dağıtılır. Yeniden dağıtımda [lisansı](LICENSE), telif hakkı bildirimlerini ve [NOTICE](NOTICE) dosyasını koruyun. Değiştirdiğiniz dosyaları belirtin.
