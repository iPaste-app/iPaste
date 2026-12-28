<div align="center">

<a href="https://ipaste.app/ko/"><img src="../src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**무료로 사용할 수 있는 오픈 소스 크로스 플랫폼 클립보드 관리 앱으로, 다양한 기능을 손쉽게 이용할 수 있습니다.**

[![Release](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![다운로드 수](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![플랫폼: macOS, Windows, Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Built with Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![라이선스](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](../LICENSE)&nbsp;[![LINUX DO](assets/linux-do.svg)](https://linux.do/)

**[iPaste 다운로드](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [공식 웹사이트 및 가이드](https://ipaste.app/ko/) &nbsp;·&nbsp; [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)

[English](../README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md)<br>
[Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · [ไทย](README.th.md)

</div>

<p align="center">
  <a href="assets/screenshots/ko/clipboard-menu.webp"><img src="assets/screenshots/ko/clipboard-menu.webp" width="420" alt="이미지의 컨텍스트 메뉴가 열린 iPaste 클립보드 패널"></a>
</p>

## 주요 기능

- **클립보드 기록:** 텍스트, 링크, 색상 값, HTML 조각, 이미지, 파일을 자동으로 기록합니다.
- **분류 관리:** 자주 쓰는 내용을 분류에 저장하고 필요한 분류로 전환할 수 있습니다. 기록을 지워도 분류에 저장한 내용은 남습니다.
- **클립보드 내용 고정:** 자주 쓰는 내용을 클립보드 목록 상단에 고정합니다.
- **누적 복사:** 여러 텍스트를 복사한 순서대로 하나로 합칩니다.
- **이미지 텍스트 인식(OCR):** macOS와 Windows에서 이미지의 텍스트를 인식하고 선택한 부분을 복사합니다.
- **로컬 네트워크 공유:** 클립보드와 라이트 문서의 내용을 로컬 네트워크에서 공유합니다.
- **앱 센터**
  - **라이트 문서:** 전역 단축키로 플로팅 메모를 엽니다. 텍스트와 이미지를 기록하고 로컬 네트워크에서 공유할 수 있습니다.
  - **인증 앱:** 2단계 인증 계정을 가져오고, 자동 갱신되는 인증 코드(TOTP)를 패널에서 바로 붙여넣습니다.

## 자주 쓰는 단축키

| 동작 | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| 클립보드 목록 열기 | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| 앱 센터 열기 | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| 캡처 도구 열기(스크린샷, GIF, 동영상) | `Alt + S` | `Option + S` |
| 인증 앱 열기 | `Ctrl + Alt + A` | `Cmd + Option + A` |
| 라이트 문서 열기 | `Ctrl + Alt + N` | `Cmd + Option + N` |
| 검색창에 포커스 이동 | `Ctrl + F` | `Cmd + F` |
| 기록(1) 또는 카테고리(2–9)로 전환 | `Ctrl + 1–9` | `Cmd + 1–9` |
| 카드 미리 보기(마우스를 올리고 키를 길게 누르기) | `Ctrl` | `Cmd` |
| 클립보드 카드 사이 이동 | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 선택한 내용 붙여넣기 | `Enter` | `Enter` |
| 패널 또는 메뉴 닫기 | `Esc` | `Esc` |
| 캡처 영역을 1픽셀 이동 | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| 캡처 종료(편집 내용 삭제 전 확인) | `Esc` | `Esc` |

## 기여하기

버그 신고와 개선 제안은 [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)에 남겨 주세요. 풀 리퀘스트를 열기 전에 [기여 가이드](CONTRIBUTING.md)의 검사 절차를 실행해 주세요.

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
