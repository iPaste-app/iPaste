<div align="center">

<a href="https://ipaste.app/th/"><img src="../src-tauri/icons/128x128@2x.png" width="108" height="108" alt="iPaste"></a>

# iPaste

**แอปจัดการคลิปบอร์ดข้ามแพลตฟอร์มแบบโอเพนซอร์ส ใช้ฟรี ใช้งานง่าย และมีฟังก์ชันหลากหลาย**

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release&logo=github&labelColor=30363D&color=2563EB)](https://github.com/iPaste-app/iPaste/releases/latest)&nbsp;[![ยอดดาวน์โหลด](https://img.shields.io/github/downloads/iPaste-app/iPaste/total?label=downloads&labelColor=30363D&color=0F766E)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![แพลตฟอร์ม: macOS, Windows, Linux](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-30363D)](https://github.com/iPaste-app/iPaste/releases)&nbsp;[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=24C8DB&labelColor=30363D)](https://tauri.app/)&nbsp;[![สัญญาอนุญาต](https://img.shields.io/badge/license-Apache--2.0-6366F1?labelColor=30363D)](../LICENSE)&nbsp;[![LINUX DO](assets/linux-do.svg)](https://linux.do/)

**[ดาวน์โหลด iPaste](https://github.com/iPaste-app/iPaste/releases/latest)** &nbsp;·&nbsp; [เว็บไซต์และคู่มือ](https://ipaste.app/th/) &nbsp;·&nbsp; [GitHub Issues](https://github.com/iPaste-app/iPaste/issues)

[English](../README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md)<br>
[Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md) · **ไทย**

</div>

<p align="center">
  <a href="assets/screenshots/th/clipboard-menu.webp"><img src="assets/screenshots/th/clipboard-menu.webp" width="420" alt="คลิปบอร์ดของ iPaste ขณะเปิดเมนูคลิกขวาของรูปภาพ"></a>
</p>

## คุณสมบัติ

- **ประวัติคลิปบอร์ด:** บันทึกข้อความ ลิงก์ ค่าสี โค้ด HTML รูปภาพ และไฟล์โดยอัตโนมัติ
- **หมวดหมู่:** บันทึกเนื้อหาที่ใช้บ่อยไว้ในหมวดหมู่และสลับหมวดได้ตามต้องการ เนื้อหาที่บันทึกไว้ยังอยู่หลังล้างประวัติ
- **ปักหมุดเนื้อหา:** ปักหมุดเนื้อหาที่ใช้บ่อยไว้ด้านบนสุดของรายการคลิปบอร์ด
- **การคัดลอกต่อท้าย:** รวมข้อความหลายส่วนเข้าด้วยกันตามลำดับที่คัดลอก
- **การรู้จำข้อความจากภาพ (OCR):** อ่านข้อความในรูปภาพบน macOS และ Windows แล้วคัดลอกส่วนที่เลือก
- **แชร์ผ่านเครือข่ายท้องถิ่น:** แชร์เนื้อหาจากคลิปบอร์ดและโน้ตจาก Light Docs ให้กับอุปกรณ์ในเครือข่ายเดียวกัน
- **ศูนย์แอป**
  - **Light Docs:** เปิดโน้ตลอยด้วยคีย์ลัดที่ใช้ได้ทั้งระบบ บันทึกข้อความและรูปภาพ แล้วแชร์ผ่านเครือข่ายท้องถิ่น
  - **แอปยืนยันตัวตน:** นำเข้าบัญชีที่ใช้การยืนยันตัวตนแบบสองปัจจัย แล้ววางรหัสยืนยัน (TOTP) จากแผงได้ทันที รหัสจะอัปเดตอัตโนมัติ

## คีย์ลัดที่ใช้บ่อย

| การทำงาน | Windows / Linux (X11) | macOS |
| --- | --- | --- |
| เปิดรายการคลิปบอร์ด | `Ctrl + Shift + V` | `Cmd + Shift + V` |
| เปิดศูนย์แอป | `Ctrl + Shift + A` | `Cmd + Shift + A` |
| เปิดเครื่องมือจับภาพหน้าจอ บันทึก GIF หรือวิดีโอ | `Alt + S` | `Option + S` |
| เปิดแอปยืนยันตัวตน | `Ctrl + Alt + A` | `Cmd + Option + A` |
| เปิด Light Docs | `Ctrl + Alt + N` | `Cmd + Option + N` |
| ไปที่ช่องค้นหา | `Ctrl + F` | `Cmd + F` |
| สลับไปยังประวัติ (1) หรือหมวดหมู่ (2–9) | `Ctrl + 1–9` | `Cmd + 1–9` |
| ดูตัวอย่างการ์ด (กดปุ่มค้างไว้ขณะชี้ที่การ์ด) | `Ctrl` | `Cmd` |
| เลื่อนระหว่างการ์ดคลิปบอร์ด | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| วางเนื้อหาที่เลือก | `Enter` | `Enter` |
| ปิดแผงหรือเมนู | `Esc` | `Esc` |
| เลื่อนพื้นที่จับภาพทีละ 1 พิกเซล | `←` `↑` `↓` `→` | `←` `↑` `↓` `→` |
| ออกจากการจับภาพ (ขอการยืนยันก่อนทิ้งการแก้ไข) | `Esc` | `Esc` |

## ร่วมพัฒนา

รายงานปัญหาและเสนอการปรับปรุงได้ที่ [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) ก่อนเปิด pull request ให้ทำตามขั้นตอนตรวจสอบใน [คู่มือการร่วมพัฒนา](CONTRIBUTING.md)

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
