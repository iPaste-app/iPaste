# iPaste

> 로컬 우선, 키보드 친화적인 데스크톱 클립보드 관리자입니다. 임시 복사 내용을 검색 가능하고, 정리 가능하며, 재사용 가능한 워크플로 조각으로 바꿉니다.

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![플랫폼](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](#지원-플랫폼)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![라이선스](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)

iPaste는 시스템 트레이에 상주하며 클립보드 기록을 로컬에 저장합니다. 전역 단축키로 패널을 열고, 이전 내용을 검색하고, Enter로 붙여넣거나, 자주 쓰는 스니펫을 카테고리에 저장해 장기적으로 재사용할 수 있습니다.

## 화면 미리보기

![고정한 링크, 이미지, 색상 견본, PDF 파일 등 클립보드 항목 6개가 두 열로 표시된 기록 화면](docs/assets/screenshots/ko/clipboard.webp)

<details>
<summary>로컬 네트워크 공유</summary>

![QR 코드, 공유 링크, 만료까지 남은 시간을 보여 주는 로컬 네트워크 공유 창](docs/assets/screenshots/ko/lan-share.webp)

</details>

<details>
<summary>인증 앱</summary>

![인증기에 등록된 계정 6개의 6자리 코드와 남은 시간을 보여 주는 원형 타이머](docs/assets/screenshots/ko/authenticator.webp)

</details>

[공식 웹사이트에서 직접 사용해 보기](https://ipaste.app/ko/#features)

## 주요 기능

하루 종일 채팅, 브라우저, 터미널, 디자인 도구, 노트, 코드 에디터를 오가는 사람들을 위해 만들어졌습니다. 링크, 명령어, 색상 값, 프롬프트, 답장 템플릿, 스크린샷 텍스트를 임시 파일이나 오래된 채팅 스레드 속에 묻어둘 필요가 없습니다.

- 로컬 우선: 클립보드 기록은 현재 기기의 로컬 SQLite 데이터베이스에 저장됩니다.
- 빠른 접근: <kbd>Command</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd>로 패널을 열 수 있으며, 설정에서 단축키를 변경할 수 있습니다.
- 다양한 콘텐츠 유형: 텍스트, 링크, 색상, HTML 스니펫, 이미지, 파일 클립보드 항목을 지원합니다.
- 검색과 키보드 흐름: 빠른 조회, 선택, Enter 붙여넣기에 최적화되어 있습니다.
- 저장 카테고리: 코드, 명령어, 주소, 답장 템플릿, 프롬프트 등 재사용 가능한 스니펫을 보관합니다.
- 이미지 뷰어에서 미리보기, 확대·축소, 회전, 복사를 할 수 있습니다. macOS와 Windows에서는 이미지 속 글자도 추출할 수 있습니다.
- 이어붙여 복사: 자료를 모으는 동안 여러 번 복사한 텍스트를 하나의 스니펫으로 임시 병합할 수 있습니다.
- 텍스트, 이미지 또는 파일을 우클릭해 공유하세요. 같은 로컬 네트워크에서는 iPaste를 설치하지 않아도 QR 코드나 링크로 열 수 있습니다. 창을 닫아도 공유 시작 후 5분 동안 링크가 유지됩니다. 더 일찍 중지하려면 ‘공유 종료’를 선택하세요.
- 내장 인증기는 오프라인에서 6자리 코드를 생성합니다. 계정을 선택하고 Enter를 누르면 해당 코드를 붙여넣을 수 있습니다.
- 설정 가능한 환경설정: 보존 기간, 패널 레이아웃, 기본 열기 동작, 전역 단축키, 언어, Windows용 OCR 모드를 설정할 수 있습니다.
- 선택적 셀프 호스팅 동기화: 저장 카테고리와 저장된 텍스트 계열 콘텐츠만 동기화하며, 원본 클립보드 기록은 로컬에 유지됩니다.
- 서명된 업데이트: GitHub Releases 또는 Cloudflare R2로 배포되는 릴리스를 위한 내장 Tauri updater를 지원합니다.

## 다운로드

최신 빌드는 [Releases](https://github.com/iPaste-app/iPaste/releases/latest)에서 다운로드하세요.

현재 릴리스 대상:

| 플랫폼 | 아키텍처 | 참고 사항 |
| --- | --- | --- |
| Windows | x64 | 시스템 WebView2 Runtime을 사용합니다. 없다면 먼저 설치하세요. |
| macOS | Apple Silicon | 자동 붙여넣기에는 손쉬운 사용 권한이 필요합니다. |
| macOS | Intel | 자동 붙여넣기에는 손쉬운 사용 권한이 필요합니다. |
| Linux | x86_64 | `.deb` / AppImage |

X11에서는 전역 단축키로 패널을 열고 Enter를 눌러 이전 앱에 붙여넣을 수 있습니다. Wayland에서는 트레이나 앱 목록에서 iPaste를 열고 항목을 선택한 다음 대상 앱에서 직접 붙여넣으세요. 백그라운드 클립보드 기록은 컴포지터의 지원 여부에 따라 달라집니다.

## 시작하기

1. iPaste를 실행합니다. 트레이에 상주하며 클립보드 감시를 시작합니다.
2. 평소처럼 텍스트, 링크, 색상, 이미지를 복사합니다.
3. macOS에서는 <kbd>⌘⇧V</kbd>, Windows와 X11에서는 <kbd>Ctrl+Shift+V</kbd>로 패널을 엽니다. Wayland에서는 앱 목록이나 트레이에서 iPaste를 엽니다.
4. 항목을 검색하고 선택한 뒤 Enter를 누릅니다. Wayland에서는 대상 앱에서 직접 붙여넣습니다.
5. 장기적으로 재사용할 콘텐츠는 카테고리에 저장하고 워크플로에 맞게 정리합니다.

macOS의 자동 붙여넣기에는 손쉬운 사용 권한이 필요합니다. Windows의 이미지 OCR은 Settings에서 PP-OCRv6 Tiny 또는 Small 모델을 다운로드해야 합니다.

설정에서 **일반 → 언어** 항목을 열면 17개 언어 중 하나를 선택할 수 있습니다.

## 개인정보 및 데이터

iPaste는 기본적으로 로컬 우선입니다.

- 자동으로 캡처된 클립보드 기록은 업로드되거나 동기화되지 않습니다.
- 로컬 데이터는 시스템 앱 데이터 디렉터리 아래의 SQLite 데이터베이스에 저장됩니다.
- 클라우드 동기화를 활성화하면 카테고리와 저장된 텍스트, 링크, 색상, HTML 항목만 동기화됩니다.
- 이미지와 파일 스니펫은 현재 클라우드 동기화 페이로드에서 제외됩니다.
- 클라우드 동기화에는 직접 준비한 API 주소와 API 키가 필요합니다.
- updater는 설치 전에 서명된 릴리스 아티팩트를 검증합니다.

클립보드에 비밀번호, 키, 고객 데이터, 회사 내부 콘텐츠가 자주 포함된다면, 어떤 클립보드 관리자든 사용하기 전에 팀 보안 규칙을 확인하세요.

## 지원 플랫폼

| 플랫폼 | 지원 상태 | 참고 사항 |
| --- | --- | --- |
| macOS | 지원 | OCR은 시스템 Vision framework를 사용하며, 자동 붙여넣기에는 손쉬운 사용 권한이 필요합니다. |
| Windows | 지원 | OCR은 내장 ONNX Runtime과 다운로드 가능한 PP-OCRv6 모델을 사용합니다. |
| Linux | X11 및 Wayland | 이미지 OCR은 macOS와 Windows에서만 사용할 수 있습니다. |

## 기술 스택

- Tauri 2: 데스크톱 셸, 트레이, 창, updater, 시스템 통합.
- Rust: 클립보드 캡처, SQLite 저장소, 전역 단축키, 붙여넣기 자동화, OCR 파이프라인, 동기화 오케스트레이션.
- Vue 3, TypeScript, Pinia, Vite, Tailwind CSS 4: 앱 UI.
- `rusqlite`: 로컬 SQLite 영속성.
- Cloudflare Pages/Workers 호환 API: 선택적 동기화 서비스.

## 개발

### 요구 사항

- Node.js 22 이상.
- npm 10 이상.
- 안정 버전 Rust 툴체인.
- 사용 중인 운영체제에 필요한 Tauri 2 플랫폼 의존성.

macOS 개발에는 Xcode Command Line Tools가 필요합니다. Windows 개발에는 Microsoft C++ Build Tools가 필요하며, WebView2 Runtime이 없다면 함께 설치하세요.

Ubuntu 22.04 / Debian 12

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev libxkbcommon-dev libxkbcommon-x11-dev patchelf xdg-utils file
```

### 의존성 설치

```bash
npm install
```

### 웹 미리보기

```bash
npm run dev
```

브라우저 미리보기는 네이티브 Tauri API를 사용할 수 없을 때 mock data를 사용합니다. UI 작업에는 유용하지만 실제 시스템 클립보드를 캡처하지는 않습니다.

### 데스크톱 앱 개발

```bash
npm run tauri dev
```

### 빌드

```bash
npm run build
npm run tauri build
```

빠른 네이티브 컴파일 확인:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## 프로젝트 구조

```text
.
├── src/                  # Vue 앱, 스토어, 컴포넌트, 프런트엔드 API 래퍼
├── src-tauri/            # Tauri 설정 및 Rust 데스크톱 백엔드
├── scripts/              # 릴리스, 버전 관리, 업데이트 배포 도구
├── docs/                 # 운영 문서 및 프로젝트 노트
├── key/                  # 업데이트 검증용 공개 키. 개인 키는 커밋하지 않음
└── .github/workflows/    # 데스크톱 릴리스 빌드 및 서명 워크플로
```

## 작동 방식

### 클립보드 기록

Rust 백엔드는 시스템 클립보드를 감시하고, 지원되는 콘텐츠를 정규화해 SQLite에 기록하며, Vue 패널에 업데이트를 보냅니다. 텍스트 계열 스니펫은 콘텐츠 해시로 중복 제거됩니다. 이미지 스니펫은 로컬 앱 데이터 리소스로 저장되고 Tauri resource protocol을 통해 렌더링됩니다.

### 스니펫 붙여넣기

iPaste는 선택한 항목을 시스템 클립보드에 복사합니다. Windows, macOS, X11에서는 이어서 붙여넣기 단축키를 보냅니다. Wayland에서는 대상 앱에서 직접 붙여넣으세요. macOS에서 자동으로 붙여넣으려면 손쉬운 사용 권한이 필요합니다.

### 저장된 카테고리

기록 항목과 저장 카테고리 항목은 서로 다른 개념입니다. 기록 항목은 보존 정책에 따라 만료됩니다. 저장 카테고리 항목은 명시적으로 저장한 스냅샷이며 삭제할 때까지 유지됩니다.

### 클라우드 동기화

데스크톱 앱은 Preferences에서 API 주소와 API 키를 설정해 셀프 호스팅 iPaste sync API에 연결할 수 있습니다. 동기화 범위에는 카테고리와 저장된 텍스트 계열 카테고리 항목이 포함됩니다. 동기화 서비스 소스는 준비되는 대로 오픈 소스로 공개될 예정입니다.

### 이미지 문자 인식

macOS는 시스템 Vision framework를 사용합니다. Windows는 ONNX Runtime으로 PaddleOCR PP-OCRv6를 프로세스 내에서 실행하며 환경설정에서 Tiny 또는 Small 모델을 설치할 수 있습니다.

## 기여하기

Issue, 아이디어, Pull Request를 환영합니다.

Pull Request를 제출하기 전에 최소한 다음을 실행하세요.

```bash
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

프로젝트를 로컬 우선, 개인정보 보호 중심으로 유지하고, 사용자 데이터를 동기화하는 변경에는 신중해 주세요. 큰 기능은 먼저 Issue를 열어 범위와 상호작용 설계를 논의하세요.

## 라이선스

이 프로젝트는 Apache License 2.0에 따라 라이선스가 부여됩니다. [LICENSE](LICENSE)와 [NOTICE](NOTICE)를 참고하세요.

재배포할 때는 라이선스, 저작권, NOTICE 정보를 유지해야 하며, 수정된 파일은 변경 사항을 문서화해야 합니다.
