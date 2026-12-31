# IngUn Office (Kean • Kid • Kui)

ชุดโปรแกรมจัดการเอกสารสำนักงานภาษาไทยโดย **IngUn Soft Tech** — พัฒนาหลักด้วยภาษา **Rust** (`Rust Core + Tauri v2 + Axum + SQLite`) รองรับ **Windows, macOS, Linux และ Android**

## โครงสร้างทั้ง 4 โปรแกรมภายใน Workspace

| โปรแกรม | บทบาท | โลโก้ | ราคา (ซื้อขาด อัปเดตตลอดชีพ) |
| --- | --- | --- | --- |
| **IngUn Kean (เขียน)** | เอกสารเทียบเท่า Microsoft Word + ตัดคำไทยตามพจนานุกรมราชบัณฑิตยสถาน + จัดคำกระจายแบบไทย | `assets/logos/ingun-kean.png` | 459 บาท |
| **IngUn Kid (คิด)** | ตารางคำนวณเทียบเท่า Microsoft Excel + สูตร 50+ ฟังก์ชัน (`BAHTTEXT`, `SUMIF`, `VLOOKUP`, `PMT` ฯลฯ) + `.sql`/`.csv` | `assets/logos/ingun-kid.png` | 459 บาท |
| **IngUn Kui (คุย)** | นำเสนอสไตล์ PowerPoint + Canva พร้อมแก้ไข PDF ละเอียดและตรวจจับโปรแกรมต้นทาง | `assets/logos/ingun-kui.png` | 459 บาท |
| **IngUn Office** | ตัวติดตั้งแบบเลือกได้ (ทั้งหมดหรือแยกเป็นรายการ) + ตัวอัปเดตกลาง + ส่งข้อเสนอแนะถึงทีมงาน | `assets/logos/ingun-office.png` | รวมในชุด |

> **ราคาชุดสุดคุ้ม:** ครบทั้ง 3 โปรแกรม **1,090 บาท** (ประหยัด 287 บาท) — **ช่วงเปิดตัวเปิดให้ทดลองใช้งานฟรี** จนกว่าจะมีการแจ้งเปลี่ยนเป็นระบบชำระเงิน

## โครงสร้างโค้ด (Rust Workspace)

```text
IngUn-Office/
├── crates/
│   ├── ingun-thai/          # ตัดคำไทยด้วยพจนานุกรม ICU (Unicode ICU4X) + รายการคำ ORST ที่เพิ่มเองได้ + จัดคำกระจายแบบไทย
│   ├── ingun-core/          # Parser/Writer .docx (เก็บไฟล์ต้นฉบับ Word ไว้ครบ) /.xlsx/.pptx/.sql + PDF export/inspect + ตรวจจับต้นทาง + legacy binary inspector
│   ├── ingun-kid-engine/    # เอนจินคำนวณสูตร Excel 50+ ฟังก์ชัน + BAHTTEXT ภาษาไทย + cycle detection
│   ├── ingun-server/        # Axum + SQLite: เว็บผลิตภัณฑ์, เว็บบอร์ดชุมชน, หลังบ้าน Admin, Feedback API, Update API, IngUn Kean บนเว็บ (/kean/ + /api/kean/*)
│   └── ingun-office-app/    # แอปหลัก Tauri v2 (Win/Mac/Linux/Android) รวม Office/Kean/Kid/Kui ในหนึ่งเดียว
├── assets/logos/            # โลโก้ต้นฉบับครบทั้ง 4 ตัว
└── ingun-soft-tech-integration/ # แพ็กเกจสำหรับนำเข้าหมวด "แอพพลิเคชั่น" ของเว็บบริษัท ingun-soft-tech
```

## สถานะการรองรับไฟล์แต่ละนามสกุล (v0.1.0)

- **รองรับอ่าน/เขียนโดยตรง (Native Read/Write):** `.docx`, `.docm`, `.dotx`, `.dotm`, `.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.sql`, `.csv`, `.pptx`, `.pptm`, `.potx`, `.potm`, `.ppsx`, `.ppsm`
- **PDF (ส่งออก + ตรวจสอบต้นทาง + แก้ไขบล็อกข้อความ):** `.pdf` (ทั้ง 3 โปรแกรมส่งออก PDF พร้อม Metadata & XMP + `/IngUnSource` สำหรับแก้ไขย้อนกลับ, IngUn Kui ตรวจจับได้ว่าเคยสร้างจาก Microsoft Word, Excel, PowerPoint, IngUn Kean, IngUn Kid หรือ IngUn Kui)
- **ไฟล์ไบนารีรุ่นเก่า (ตรวจสอบโครงสร้างหัวไฟล์ & แนะนำการแปลง):** `.doc`, `.xls`, `.xlsb`, `.ppt`, `.mdb` (ตรวจ OLE2/CFB, BIFF12 ZIP, Jet/ACE DB พร้อมดึงข้อความเบื้องต้น)

## ไฟล์ Word และภาษาไทย (สิ่งที่ระบบทำ)

- **เปิดแล้วบันทึกไฟล์จาก Microsoft Word:** ระบบเก็บไฟล์ต้นฉบับไว้ ตอนบันทึกจะคัดลอกทุกส่วนของไฟล์เดิม (สไตล์ หัวกระดาษ/ท้ายกระดาษ ลำดับเลข ตั้งค่าหน้า ตราครุฑและรูปลอย) และเขียนใหม่เฉพาะย่อหน้า ตาราง หรือช่องตารางที่ถูกแก้ ย่อหน้าที่ไม่ได้แตะจะเหมือนต้นฉบับทุกไบต์ (`crates/ingun-core/src/docx_write.rs`)
- **เอกสารใหม่:** เขียนไฟล์ .docx ครบ ตัวหนา/เอียง/ขีดเส้นใต้ สี ขนาด ฟอนต์ แท็บ รูป ตารางรวมเซลล์ ระยะขอบ และค่าเริ่มต้นภาษาไทย (TH SarabunPSK 16 pt, `w:lang w:bidi="th-TH"`)
- **การจัดแนว:** `thaiDistribute` (กระจายแบบไทย), `distribute`, `both` (เต็มแนว), ซ้าย กลาง ขวา บันทึกตรงตามที่ Word ใช้
- **ตัดคำไทยบนหน้าจอ:** `ui/thai-layout.js` ใส่เครื่องหมายรอยต่อคำ (U+200B) ด้วยตัวตัดคำ ICU ของเว็บวิวเอง และตั้ง `word-break: keep-all` ทำให้ขึ้นบรรทัดใหม่ตรงรอยต่อคำเท่านั้นทุกระบบ (เครื่องหมายนี้ไม่ถูกบันทึกลงไฟล์)
- **กระจายแบบไทยบนหน้าจอ:** ทุกบรรทัดยกเว้นบรรทัดสุดท้าย เติมช่องว่างเฉลี่ยทุกตัวอักษรให้ชนขอบขวาแบบ Word
- **ฟอนต์:** ถ้าเครื่องไม่มี TH SarabunPSK / TH SarabunIT๙ ตำแหน่งตัดบรรทัดบนจอจะต่างจาก Word (แอปแจ้งเตือน) ไฟล์ที่บันทึกยังใช้ฟอนต์เดิม
- **เพิ่มคำศัพท์เอง:** เพิ่มคำใน `crates/ingun-thai/data/thai_words.txt` เพื่อให้คำนั้นไม่ถูกตัดแยก

## ระบบที่รองรับ

แอปทั้ง 4 ตัวบิลด์ได้บน Windows, macOS, Linux และ Android (Tauri v2) บันทึกไฟล์ลงโฟลเดอร์ Downloads (หรือ Documents / โฟลเดอร์ของแอปบน Android) โดยไม่ทับไฟล์เดิม สั่งพิมพ์เปิด PDF ในโปรแกรมอ่าน PDF ของเครื่อง

**IngUn Kean บนเว็บ:** `cargo run -p ingun-server` แล้วเปิด `http://localhost:8787/kean/` เบราว์เซอร์จะเรียกใช้ตัวประมวลผลเอกสารชุดเดียวกับแอปผ่าน `/api/kean/*` (ประมวลผลในหน่วยความจำ ไม่เก็บไฟล์)

## วิธีรันและทดสอบ

### 1. ทดสอบ Rust Crates ทั้งหมด
```bash
cargo test -p ingun-thai -p ingun-core -p ingun-kid-engine
```

### 2. รันเว็บผลิตภัณฑ์ + เว็บบอร์ด + หลังบ้าน Admin + Update API
```bash
cargo run -p ingun-server
```
เปิดเบราว์เซอร์ที่:
- หน้าผลิตภัณฑ์: `http://localhost:8787/`
- เว็บบอร์ดชุมชน: `http://localhost:8787/webboard.html`
- หลังบ้าน Admin: `http://localhost:8787/admin.html` (ค่าเริ่มต้น dev: `admin` / `ingun2026` เปลี่ยนได้ด้วย env `INGUN_ADMIN_USER` / `INGUN_ADMIN_PASS`)

### 3. พัฒนาและบิลด์แอป Tauri v2 (Desktop & Android)
```bash
cargo check -p ingun-office
# เมื่อมี Tauri CLI:
# cargo install tauri-cli
# cd crates/ingun-office-app/src-tauri && cargo tauri dev
# Android: cargo tauri android init && cargo tauri android build
```

## อ้างอิงภาษาไทย
- พจนานุกรมราชบัณฑิตยสถาน: <https://dictionary.orst.go.th/>
- สามารถขยายคำศัพท์เพิ่มเติมได้ผ่าน `ThaiDictionary::load_word_list` หรือ `crates/ingun-thai/data/thai_words.txt`
