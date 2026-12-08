# iPaste

> Trình quản lý bộ nhớ tạm miễn phí, mã nguồn mở cho Windows và macOS, có lịch sử cục bộ, chia sẻ qua mạng cục bộ, dán tệp, OCR ngoại tuyến và trình xác thực tích hợp.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · **Tiếng Việt** · [ไทย](README.th.md)

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![Nền tảng](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#nền-tảng-được-hỗ-trợ)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![Giấy phép](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste tự động ghi lại những gì bạn sao chép. Mở bảng chính, chọn một mục rồi nhấn Enter để dán lại vào ứng dụng bạn đang dùng.

## Ảnh chụp màn hình

![Sáu mục trong lịch sử bảng nhớ tạm được xếp thành hai cột, gồm liên kết đã ghim, hình ảnh, mẫu màu và tệp PDF](docs/assets/screenshots/vi/clipboard.webp)

<details>
<summary>Chia sẻ qua mạng cục bộ</summary>

![Cửa sổ chia sẻ qua mạng nội bộ với mã QR, liên kết và thời gian còn hiệu lực](docs/assets/screenshots/vi/lan-share.webp)

</details>

<details>
<summary>Trình xác thực</summary>

![Sáu tài khoản trong trình xác thực, mỗi tài khoản có mã sáu chữ số và vòng đếm ngược](docs/assets/screenshots/vi/authenticator.webp)

</details>

[Dùng thử các bảng điều khiển trên trang iPaste](https://ipaste.app/vi/#features)

## Tính năng

iPaste nhận diện văn bản, liên kết, màu, HTML, hình ảnh và tệp.

- **Lịch sử bộ nhớ tạm cục bộ** — Nội dung sao chép được lưu tự động và loại bỏ mục trùng lặp. Bạn có thể chọn số ngày lưu lịch sử hoặc tạm dừng ghi lại khi cần.
- **Ghim nội dung thường dùng** — Nhấp chuột phải vào một mục và chọn Ghim. Mục đó luôn nằm trên các mục mới và vẫn được giữ lại khi bạn xóa lịch sử.
- **Sắp xếp nội dung đã lưu** — Lưu lệnh và câu trả lời thường dùng vào các danh mục theo màu. Các đoạn đã lưu vẫn còn sau khi bạn xóa lịch sử.
- **Tham chiếu tệp** — iPaste lưu vị trí của một tệp mỗi lần, không lưu nội dung. Bạn có thể dán tệp hoặc đường dẫn của tệp khi vẫn còn truy cập được bản gốc.
- **Sao chép nối tiếp** — Khi bật tính năng này, các đoạn văn bản được sao chép trong khoảng thời gian đã đặt sẽ gộp thành một mục.
- **Chia sẻ qua mạng cục bộ** — Nhấp chuột phải vào văn bản, hình ảnh hoặc tệp để chia sẻ. Người dùng cùng mạng cục bộ có thể quét mã QR hoặc mở liên kết mà không cần iPaste. Liên kết có hiệu lực năm phút kể cả khi bạn đóng cửa sổ. Chọn Dừng chia sẻ để kết thúc sớm hơn.
- **Trình xác thực** — Thêm tài khoản bằng khóa bí mật hoặc mã QR, rồi tạo mã sáu chữ số ngoại tuyến. Chọn tài khoản và nhấn Enter hoặc nhấp đúp để dán mã.
- **OCR hình ảnh (macOS / Windows)** — Bạn có thể phóng to hoặc xoay ảnh trong trình xem. Sau khi nhận dạng, hãy chọn và sao chép chữ trực tiếp trên ảnh.

## Tải xuống

[Tải iPaste](https://github.com/iPaste-app/iPaste/releases/latest)

Ứng dụng xác minh chữ ký của bản cập nhật trước khi cài đặt.

## Nền tảng được hỗ trợ

| Nền tảng | Kiến trúc | Trạng thái |
| --- | --- | --- |
| Windows | x64 | Được hỗ trợ |
| macOS | Apple Silicon, Intel | Được hỗ trợ |
| Linux | x86_64 | X11 và Wayland · `.deb` / AppImage |

Trên X11, phím tắt toàn cục mở bảng và phím Enter dán mục đã chọn vào ứng dụng trước đó. Trên Wayland, mở iPaste từ khay hệ thống hoặc trình khởi chạy ứng dụng, chọn một mục rồi dán trong ứng dụng đích. Việc ghi lại bộ nhớ tạm trong nền phụ thuộc vào trình tổng hợp cửa sổ. Tính năng nhận dạng chữ trong ảnh có trên macOS và Windows.

Trên Windows, cài WebView2 Runtime nếu chưa có. Trên macOS, cấp quyền Trợ năng để dán vào ứng dụng khác.

## Bắt đầu

1. Khi iPaste chạy trong nền, hãy sao chép như bình thường. Để iPaste tự mở khi đăng nhập, bật Chạy khi đăng nhập trong phần cài đặt.
2. Mở bảng bằng <kbd>⌘⇧V</kbd> / <kbd>Ctrl+Shift+V</kbd>. Trên Wayland, mở iPaste từ trình đơn ứng dụng hoặc khay hệ thống. Nhấn <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> để tìm kiếm.
3. Chọn một mục rồi nhấn Enter hoặc nhấp đúp. Trên Wayland, sau đó dán mục vào ứng dụng đích.

Trong phần cài đặt, mở **Chung → Ngôn ngữ** để chọn một trong 17 ngôn ngữ giao diện.

## Quyền riêng tư và dữ liệu

Lịch sử bộ nhớ tạm và các danh mục đã lưu nằm trong cơ sở dữ liệu SQLite trên thiết bị của bạn. Lịch sử bộ nhớ tạm được ghi tự động không tải lên máy chủ, kể cả khi bật đồng bộ danh mục.

Để đồng bộ văn bản, liên kết, màu và HTML trong các danh mục đã lưu, hãy nhập địa chỉ API và khóa của máy chủ riêng trong phần cài đặt. Hình ảnh và tham chiếu đến tệp vẫn được giữ trên thiết bị.

Tài khoản chỉ nằm trong cơ sở dữ liệu SQLite cục bộ và không được đồng bộ. Mã TOTP được tạo ngoại tuyến và không xuất hiện trong lịch sử iPaste khi sao chép hoặc dán từ trình xác thực.

## Công nghệ

iPaste dùng Tauri 2 và Rust để tích hợp khay hệ thống, phím tắt toàn cục và bảng nhớ tạm. Dữ liệu được ghi vào SQLite qua rusqlite. Giao diện dùng Vue 3, TypeScript, Pinia, Vite và Tailwind CSS 4.

## Phát triển

### Yêu cầu

Cần Node.js từ phiên bản 22, npm từ phiên bản 10 và bản Rust ổn định. Trên macOS, cài Xcode Command Line Tools. Trên Windows, cài Microsoft C++ Build Tools và WebView2 Runtime.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### Cài đặt các gói phụ thuộc

```bash
npm install
```

### Xem trước trên trình duyệt

```bash
npm run dev
```

Bản xem trước trên trình duyệt hiển thị dữ liệu có sẵn. Hãy chạy ứng dụng máy tính để truy cập bảng nhớ tạm của hệ thống.

### Chạy ứng dụng máy tính

```bash
npm run tauri dev
```

### Biên dịch

```bash
npm run build
npm run tauri build
```

## Cấu trúc dự án

- `src/` — Giao diện Vue và trạng thái ứng dụng
- `src-tauri/` — Cấu hình Tauri và mã Rust
- `scripts/` — Công cụ quản lý phiên bản và phát hành
- `docs/` — Tài liệu và ảnh chụp màn hình
- `key/` — Khóa công khai để xác minh bản cập nhật
- `.github/workflows/` — Biên dịch và ký các bản phát hành

## Cách hoạt động

Mã Rust theo dõi bảng nhớ tạm, phát hiện các mục văn bản trùng nhau bằng mã băm nội dung rồi ghi vào SQLite. Bảng điều khiển Vue nhận thông báo khi dữ liệu thay đổi. Hình ảnh được lưu trong thư mục dữ liệu của ứng dụng.

Khi bạn dán một đoạn trích, iPaste ghi đoạn đó vào bảng nhớ tạm của hệ thống rồi gửi phím tắt dán đến ứng dụng đang dùng trước đó.

macOS dùng framework Vision của hệ thống. Trên Windows, tải mô hình PP-OCRv6 Tiny hoặc Small trong phần cài đặt. Sau khi tải, ONNX Runtime thực hiện nhận dạng ngoại tuyến.

## Đóng góp

Bạn có thể báo lỗi hoặc gửi pull request. Với thay đổi lớn, hãy mở issue để trao đổi trước. Chạy các lệnh sau trước khi gửi pull request.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

## Giấy phép

iPaste được phát hành theo giấy phép Apache 2.0. Khi phân phối lại, hãy giữ [giấy phép](LICENSE), thông báo bản quyền và tệp [NOTICE](NOTICE). Ghi rõ những tệp đã chỉnh sửa.
