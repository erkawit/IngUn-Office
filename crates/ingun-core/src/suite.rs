use crate::formats::AppId;
use serde::{Deserialize, Serialize};

/// The suite version, taken from the workspace version in Cargo.toml so it never goes stale.
pub const SUITE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SINGLE_APP_PRICE_THB: u32 = 459;
pub const BUNDLE_PRICE_THB: u32 = 1090;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteAppInfo {
    pub id: AppId,
    pub name: String,
    pub thai_name: String,
    pub tagline: String,
    pub version: String,
    pub price_thb: u32,
    pub license_model: String,
    pub primary_color: String,
    pub logo_path: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingInfo {
    pub currency: String,
    pub single_app_thb: u32,
    pub bundle_all_three_thb: u32,
    pub savings_thb: u32,
    pub license_type: String,
    pub lifetime_updates: bool,
    pub trial_active: bool,
    pub trial_notice_th: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRelease {
    pub version: String,
    pub app: String,
    pub title: String,
    pub summary: String,
    pub notes: Vec<String>,
    pub released_at: String,
    pub download_url: String,
    pub mandatory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallSelection {
    pub install_kean: bool,
    pub install_kid: bool,
    pub install_kui: bool,
    pub install_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackPayload {
    pub app: String,
    pub version: String,
    pub category: String,
    pub author_name: String,
    pub contact_email: Option<String>,
    pub title: String,
    pub message: String,
    pub os_info: String,
}

pub fn default_pricing() -> PricingInfo {
    PricingInfo {
        currency: "THB".to_string(),
        single_app_thb: SINGLE_APP_PRICE_THB,
        bundle_all_three_thb: BUNDLE_PRICE_THB,
        savings_thb: (SINGLE_APP_PRICE_THB * 3) - BUNDLE_PRICE_THB,
        license_type: "ซื้อขาด (One-time Purchase)".to_string(),
        lifetime_updates: true,
        trial_active: true,
        trial_notice_th: "เปิดให้ทดลองใช้งานฟรีทุกโปรแกรมในช่วงแรก จนกว่าจะมีประกาศเปลี่ยนเป็นระบบชำระเงิน".to_string(),
    }
}

pub fn default_apps() -> Vec<SuiteAppInfo> {
    vec![
        SuiteAppInfo {
            id: AppId::Kean,
            name: "IngUn Kean".to_string(),
            thai_name: "เขียน".to_string(),
            tagline: "โปรแกรมจัดการเอกสารเทียบเท่า Word พร้อมตัดคำและจัดกระจายแบบไทยตามพจนานุกรมราชบัณฑิตยสถาน".to_string(),
            version: SUITE_VERSION.to_string(),
            price_thb: SINGLE_APP_PRICE_THB,
            license_model: "ซื้อขาด อัปเดตตลอดชีพ".to_string(),
            primary_color: "#0284c7".to_string(),
            logo_path: "assets/ingun-kean.png".to_string(),
            extensions: vec![".doc", ".docx", ".docm", ".dotx", ".dotm", ".pdf"]
                .into_iter()
                .map(String::from)
                .collect(),
        },
        SuiteAppInfo {
            id: AppId::Kid,
            name: "IngUn Kid".to_string(),
            thai_name: "คิด".to_string(),
            tagline: "โปรแกรมตารางคำนวณและฐานข้อมูลเทียบเท่า Excel รองรับสูตรคำนวณครบครันและ BAHTTEXT ภาษาไทย".to_string(),
            version: SUITE_VERSION.to_string(),
            price_thb: SINGLE_APP_PRICE_THB,
            license_model: "ซื้อขาด อัปเดตตลอดชีพ".to_string(),
            primary_color: "#16a34a".to_string(),
            logo_path: "assets/ingun-kid.png".to_string(),
            extensions: vec![".mdb", ".sql", ".xls", ".xlsx", ".xlsb", ".xlsm", ".xltx", ".xltm", ".csv", ".pdf"]
                .into_iter()
                .map(String::from)
                .collect(),
        },
        SuiteAppInfo {
            id: AppId::Kui,
            name: "IngUn Kui".to_string(),
            thai_name: "คุย".to_string(),
            tagline: "โปรแกรมนำเสนอสไตล์ PowerPoint + Canva พร้อมแก้ไข PDF ละเอียดและตรวจจับโปรแกรมต้นทาง".to_string(),
            version: SUITE_VERSION.to_string(),
            price_thb: SINGLE_APP_PRICE_THB,
            license_model: "ซื้อขาด อัปเดตตลอดชีพ".to_string(),
            primary_color: "#f97316".to_string(),
            logo_path: "assets/ingun-kui.png".to_string(),
            extensions: vec![".ppt", ".pptx", ".pptm", ".potx", ".potm", ".ppsx", ".ppsm", ".pdf"]
                .into_iter()
                .map(String::from)
                .collect(),
        },
    ]
}

/// Simple SemVer comparison (`0.1.0` < `0.2.0`).
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let parse = |v: &str| -> Vec<u32> {
        v.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let a = parse(current);
    let b = parse(candidate);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if bv > av {
            return true;
        }
        if bv < av {
            return false;
        }
    }
    false
}
