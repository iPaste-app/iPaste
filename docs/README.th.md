# iPaste

[![GitHub Releases](https://img.shields.io/github/v/release/iPaste-app/iPaste?label=release)](https://github.com/iPaste-app/iPaste/releases/latest)
[![แพลตฟอร์ม](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-blue)](https://github.com/iPaste-app/iPaste/releases)
[![Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)](https://tauri.app/)
[![สัญญาอนุญาต](https://img.shields.io/badge/license-Apache--2.0-green)](../LICENSE)

iPaste เป็นแอปจัดการคลิปบอร์ดฟรีและโอเพนซอร์สสำหรับ macOS, Windows และ Linux

**[ดาวน์โหลด iPaste](https://github.com/iPaste-app/iPaste/releases)** · [เว็บไซต์และคู่มือ](https://ipaste.app/th/)

<details>
<summary>ภาษาอื่น</summary>

[English](../README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Português (Brasil)](README.pt-BR.md) · [Italiano](README.it.md) · [Русский](README.ru.md) · [Polski](README.pl.md) · [Türkçe](README.tr.md) · [Nederlands](README.nl.md) · [Bahasa Indonesia](README.id.md) · [Tiếng Việt](README.vi.md)

</details>

![คลิปบอร์ดของ iPaste ขณะเปิดเมนูคลิกขวาของรูปภาพ](assets/screenshots/th/clipboard-menu.webp)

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

| การทำงาน | คีย์ลัดเริ่มต้น |
| --- | --- |
| เปิดรายการคลิปบอร์ด | `Ctrl / Cmd + Shift + V` |
| เปิดศูนย์แอป | `Ctrl / Cmd + Shift + A` |
| เปิดแอปยืนยันตัวตน | `Ctrl / Cmd + Alt + A` |
| เปิด Light Docs | `Ctrl / Cmd + Alt + N` |
| ไปที่ช่องค้นหา | `Ctrl / Cmd + F` |
| เลื่อนระหว่างการ์ดคลิปบอร์ด | `↑` `↓` `←` `→` |
| วางเนื้อหาที่เลือก | `Enter` |
| ปิดแผงหรือเมนู | `Esc` |

## ร่วมพัฒนา

รายงานปัญหาและเสนอการปรับปรุงได้ที่ [GitHub Issues](https://github.com/iPaste-app/iPaste/issues) ก่อนเปิด pull request ให้ทำตามขั้นตอนตรวจสอบใน [คู่มือการร่วมพัฒนา](CONTRIBUTING.md)

[Apache License 2.0](../LICENSE) · [NOTICE](../NOTICE)
