pub mod accounting;
pub mod admin;
pub mod auth;
pub mod operations;
pub mod portal;

use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
pub struct CompanyQuery {
    pub company_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct PeriodQuery {
    pub period: Option<String>,
}

pub fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const DEFAULT_APP_PUBLIC_URL: &str = "https://www.vertikaph.com";

pub fn default_app_public_url() -> String {
    std::env::var("APP_PUBLIC_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .unwrap_or_else(|| DEFAULT_APP_PUBLIC_URL.to_string())
}

pub fn normalize_portal_base_url(raw: &str) -> String {
    let base_url = raw.trim().trim_end_matches('/').to_string();
    if base_url.starts_with("https://") || base_url.starts_with("http://") {
        base_url
    } else {
        default_app_public_url()
    }
}

pub fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
