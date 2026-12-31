use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub admin_user: String,
    pub admin_pass_hash: String,
}

pub fn hash_secret(secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"ingun-office-salt-v1:");
    hasher.update(secret.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn init_db(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS releases (
            id TEXT PRIMARY KEY,
            version TEXT NOT NULL,
            app TEXT NOT NULL,
            title TEXT NOT NULL,
            summary TEXT NOT NULL,
            notes_json TEXT NOT NULL,
            download_url TEXT NOT NULL,
            mandatory INTEGER NOT NULL DEFAULT 0,
            released_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS webboard_posts (
            id TEXT PRIMARY KEY,
            category TEXT NOT NULL,
            app TEXT NOT NULL,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            author_name TEXT NOT NULL,
            is_official INTEGER NOT NULL DEFAULT 0,
            pinned INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'open',
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS webboard_replies (
            id TEXT PRIMARY KEY,
            post_id TEXT NOT NULL,
            author_name TEXT NOT NULL,
            body TEXT NOT NULL,
            is_official INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            FOREIGN KEY(post_id) REFERENCES webboard_posts(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS feedback_tickets (
            id TEXT PRIMARY KEY,
            app TEXT NOT NULL,
            version TEXT NOT NULL,
            category TEXT NOT NULL,
            author_name TEXT NOT NULL,
            contact_email TEXT,
            title TEXT NOT NULL,
            message TEXT NOT NULL,
            os_info TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'open',
            staff_reply TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS admin_sessions (
            token TEXT PRIMARY KEY,
            username TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
    )?;

    seed_initial_data(&conn)?;
    Ok(conn)
}

fn seed_initial_data(conn: &Connection) -> Result<()> {
    let settings_defaults = [
        ("trial_active", "true"),
        ("single_app_thb", "459"),
        ("bundle_all_three_thb", "1090"),
        (
            "trial_notice_th",
            "เปิดให้ทดลองใช้งานฟรีครบทั้ง 3 โปรแกรมในช่วงเปิดตัว จนกว่าจะมีการแจ้งเปลี่ยนเป็นระบบชำระเงิน",
        ),
        ("latest_version", "0.1.0"),
    ];
    for (k, v) in settings_defaults {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            params![k, v],
        )?;
    }

    let release_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM releases", [], |r| r.get(0))?;
    if release_count == 0 {
        let now = Utc::now().to_rfc3339();
        let notes = serde_json::to_string(&vec![
            "เปิดตัว IngUn Office ตัวติดตั้งและตัวอัปเดตกลาง รองรับเลือกติดตั้งทั้งหมดหรือแยกเป็นรายการ",
            "IngUn Kean (เขียน): รองรับ .docx/.docm/.dotx/.dotm, ตัดคำไทยตามพจนานุกรมราชบัณฑิตยสถาน และจัดคำกระจายแบบไทย",
            "IngUn Kid (คิด): คำนวณสูตร Excel 50+ ฟังก์ชัน รวมถึง BAHTTEXT, นำเข้า/ส่งออก .xlsx และ .sql",
            "IngUn Kui (คุย): ออกแบบสไลด์สไตล์ Canva รองรับ .pptx และตรวจจับโปรแกรมต้นทาง PDF (Word/Excel/PPT/Kean/Kid/Kui)",
            "ทั้ง 3 โปรแกรมส่งออกไฟล์ PDF ได้ พร้อมฝัง Metadata สำหรับแก้ไขต่อได้ละเอียด",
        ])?;
        conn.execute(
            "INSERT INTO releases (id, version, app, title, summary, notes_json, download_url, mandatory, released_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                Uuid::new_v4().to_string(),
                "0.1.0",
                "IngUn Office Suite",
                "เปิดตัว IngUn Office v0.1.0 (ช่วงทดลองใช้งานฟรี)",
                "ชุดโปรแกรมจัดการเอกสารสำนักงานภาษาไทยเต็มรูปแบบ พัฒนาด้วย Rust เพื่อความเบา เร็ว และกินทรัพยากรน้อย",
                notes,
                "https://github.com/erkawit/IngUn-Office/releases",
                0,
                now
            ],
        )?;
    }

    let post_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM webboard_posts", [], |r| r.get(0))?;
    if post_count == 0 {
        let now = Utc::now().to_rfc3339();
        let welcome_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO webboard_posts (id, category, app, title, body, author_name, is_official, pinned, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                welcome_id,
                "update",
                "office",
                "ยินดีต้อนรับสู่เว็บบอร์ดชุมชน IngUn Office (เปิดทดลองใช้งานฟรี)",
                "ทุกคนสามารถสอบถามการใช้งาน แจ้งปัญหา เสนอฟีเจอร์ใหม่ และติดตามรายละเอียดการอัปเดตของ IngUn Kean, IngUn Kid, IngUn Kui และ IngUn Office ได้ที่นี่ ทีมงาน IngUn Soft Tech จะเข้ามาตอบกลับและอัปเดตสถานะอย่างต่อเนื่องครับ",
                "ทีมงาน IngUn Soft Tech",
                1,
                1,
                "resolved",
                now
            ],
        )?;
        conn.execute(
            "INSERT INTO webboard_replies (id, post_id, author_name, body, is_official, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                welcome_id,
                "ทีมงาน IngUn Soft Tech",
                "หากพบคำภาษาไทยที่ตัดคำไม่ตรงตามพจนานุกรมราชบัณฑิตยสถาน สามารถแจ้งเข้ามาได้เลย ทีมงานจะอัปเดตเข้าพจนานุกรมของ IngUn Thai ในรุ่นถัดไปทันทีครับ",
                1,
                now
            ],
        )?;

        let q_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO webboard_posts (id, category, app, title, body, author_name, is_official, pinned, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                q_id,
                "qa",
                "kui",
                "IngUn Kui แก้ไขไฟล์ PDF ที่สร้างจาก Microsoft Word หรือ Excel ได้ไหมครับ?",
                "อยากทราบว่าถ้ามีไฟล์ PDF เก่าที่สร้างมาจาก Word/Excel เมื่อนำมาเปิดใน IngUn Kui ระบบจะรู้ต้นทางและแก้ไขได้แค่ไหนครับ?",
                "คุณสมชาย (ผู้ทดลองใช้)",
                0,
                0,
                "resolved",
                now
            ],
        )?;
        conn.execute(
            "INSERT INTO webboard_replies (id, post_id, author_name, body, is_official, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                q_id,
                "ทีมงาน IngUn Soft Tech",
                "ได้ครับ! IngUn Kui จะอ่าน Metadata (Info Dictionary & XMP) ของไฟล์ PDF เพื่อระบุว่ามาจาก Word, Excel, PowerPoint, IngUn Kean, IngUn Kid หรือ IngUn Kui แล้วแนะนำตัวแก้ไขและดึงบล็อกข้อความให้แก้ไขได้อย่างละเอียดครับ",
                1,
                now
            ],
        )?;
    }

    let fb_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM feedback_tickets", [], |r| r.get(0))?;
    if fb_count == 0 {
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO feedback_tickets (id, app, version, category, author_name, contact_email, title, message, os_info, status, staff_reply, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                Uuid::new_v4().to_string(),
                "IngUn Kid",
                "0.1.0",
                "suggestion",
                "คุณนภาพร",
                "napa@example.com",
                "อยากได้เทมเพลตใบเสร็จและใบกำกับภาษีไทย",
                "สูตร BAHTTEXT ใช้งานได้ดีมากครับ อยากให้เพิ่มแม่แบบใบเสร็จรับเงินและใบเสนอราคาสำเร็จรูปใน IngUn Kid ด้วยครับ",
                "macOS arm64",
                "investigating",
                "รับเรื่องไว้แล้วครับ ทีมงานกำลังจัดทำเทมเพลตเอกสารบัญชีไทยชุดแรกสำหรับเวอร์ชัน 0.2.0",
                now,
                now
            ],
        )?;
    }

    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str, fallback: &str) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .unwrap_or_else(|_| fallback.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn init_cloud_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ingun_accounts (
            id TEXT PRIMARY KEY,
            email TEXT UNIQUE NOT NULL,
            name TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS cloud_sessions (
            token TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS cloud_files (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            app TEXT NOT NULL,
            title TEXT NOT NULL,
            content_html TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );",
    )?;
    Ok(())
}
