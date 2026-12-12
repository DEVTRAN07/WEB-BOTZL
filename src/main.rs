//! Website thuê + quản lý bot con JOHNTRAN-RS (rent-web).
//!
//! Chạy ĐỘC LẬP với bot (không phải panel localhost:8000): user build xong
//! rồi deploy lên tên miền của họ. Mọi URL/base URL lấy từ config
//! `[rent]` (website_url, website_port, panel_upstream_url...), KHÔNG
//! hard-code tên miền nào.
//!
//! - Trang thuê: xem gói 1/7/30 ngày, bảng giá, đăng ký thuê.
//! - Panel riêng từng bot: 1 bot = 1 panel (`/bots/:child_uid`), đủ 7 mục
//!   như panel hiện tại (Tổng quan, Zalo Chat, Quản lý nhóm, Danh mục lệnh,
//!   Quản lý API, Hồ sơ & dữ liệu, Giám sát hệ thống), lọc đúng bot đó.
//!   Tài khoản chưa thuê thì không thấy gì.
//! - Terminal web: chỉ admin, chạy lệnh từ xa trên máy host website
//!   (xem `terminal.rs` — allowlist, không shell).
//! - Liên kết tài khoản Zalo cho bot con: quét QR (cookie-getter nội bộ —
//!   cùng luồng QR login của bot) hoặc dán cookie JSON từ tool ngoài.

mod api;
mod auth;
mod childqr;
mod pages;
mod terminal;
mod upstream;

#[cfg(test)]
mod tests;

use axum::{
    http::{header, HeaderMap, StatusCode},
    response::Json,
    routing::{get, post},
    Router,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

pub(crate) const SESSION_COOKIE: &str = "rent_session";
pub(crate) const SESSION_TTL_SECS: u64 = 30 * 24 * 3600;

#[derive(Debug, Clone)]
pub(crate) struct Session {
    pub uid: String,
    pub display_name: String,
    pub created_at: u64,
    pub expires_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QrPhase {
    Waiting,
    Scanned,
    Done,
    Failed,
}

#[derive(Debug)]
pub(crate) struct QrLogin {
    pub phase: QrPhase,
    pub qr_png: Option<Vec<u8>>,
    pub uid: Option<String>,
    pub display_name: Option<String>,
    pub error: Option<String>,
    pub created_at: u64,
}

#[derive(Debug)]
pub(crate) struct ChildQr {
    pub group_id: String,
    pub phase: QrPhase,
    pub qr_png: Option<Vec<u8>>,
    pub uid: Option<String>,
    pub display_name: Option<String>,
    pub error: Option<String>,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum JobStatus {
    Running,
    Done,
    Failed,
}

#[derive(Debug)]
pub(crate) struct TerminalJob {
    pub command: String,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    pub output: String,
    pub started_at: u64,
}

pub(crate) struct AppState {
    pub store: Arc<store::Store>,
    pub data_dir: PathBuf,
    pub db_path: String,
    pub cfg: config::Config,
    pub http: reqwest::Client,
    pub sessions: Mutex<HashMap<String, Session>>,
    pub logins: Mutex<HashMap<String, QrLogin>>,
    pub child_qrs: Mutex<HashMap<String, ChildQr>>,
    pub jobs: Mutex<HashMap<String, TerminalJob>>,
    pub log: Mutex<Vec<String>>,
    pub started_at: Instant,
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn random_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) async fn push_log(state: &AppState, line: &str) {
    let mut log = state.log.lock().await;
    log.push(format!("[{}] {line}", now_secs()));
    if log.len() > 500 {
        let excess = log.len() - 500;
        log.drain(..excess);
    }
}

/// Đọc session từ cookie `rent_session` (hết hạn → None).
pub(crate) async fn session_of(state: &AppState, headers: &HeaderMap) -> Option<Session> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie.split(';') {
        let part = part.trim();
        let Some(val) = part.strip_prefix(&format!("{SESSION_COOKIE}=")) else {
            continue;
        };
        let sessions = state.sessions.lock().await;
        let s = sessions.get(val)?;
        if s.expires_at < now_secs() {
            return None;
        }
        return Some(s.clone());
    }
    None
}

pub(crate) fn is_admin(state: &AppState, uid: &str) -> bool {
    !uid.is_empty() && state.cfg.admin_bot.iter().any(|x| x == uid)
}

pub(crate) fn err_json(status: StatusCode, msg: &str) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "ok": false, "error": msg })))
}

async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "service": "rent-web", "version": "1.0.0" }))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut config_path = "config.toml".to_string();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--config" && i + 1 < args.len() {
            config_path = args[i + 1].clone();
            i += 2;
        } else {
            i += 1;
        }
    }
    let cfg = config::load(&config_path);
    let db_path = std::env::var("JT_DB_FILE")
        .or_else(|_| std::env::var("DB_FILE"))
        .unwrap_or_else(|_| "data/store.json".to_string());
    let data_dir = std::path::Path::new(&db_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("data"));
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(data_dir.join("childbots"));
    let store = Arc::new(store::Store::new_json(&db_path));

    let state = Arc::new(AppState {
        store,
        data_dir,
        db_path: db_path.clone(),
        cfg: cfg.clone(),
        http: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_default(),
        sessions: Mutex::new(HashMap::new()),
        logins: Mutex::new(HashMap::new()),
        child_qrs: Mutex::new(HashMap::new()),
        jobs: Mutex::new(HashMap::new()),
        log: Mutex::new(Vec::new()),
        started_at: Instant::now(),
    });
    push_log(&state, "[rent-web] khởi động").await;

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/prices", get(api::prices))
        .route("/", get(pages::landing))
        .route("/login", get(pages::login_page))
        .route("/bots/:child_uid", get(pages::bot_panel_page))
        .route("/admin", get(pages::admin_page))
        .route("/api/me", get(api::me))
        .route("/api/auth/qr/start", post(auth::qr_start))
        .route("/api/auth/qr/image", get(auth::qr_image))
        .route("/api/auth/qr/status", get(auth::qr_status))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/rent/register", post(api::rent_register))
        .route("/api/rent/extend", post(api::rent_extend))
        .route("/api/rent/cancel", post(api::rent_cancel))
        .route("/api/rent/activate", post(api::rent_activate))
        .route("/api/rentals", get(api::rentals_list))
        .route("/api/bots/:child_uid/overview", get(api::bot_overview))
        .route("/api/bots/:child_uid/chat", get(api::bot_chat))
        .route("/api/bots/:child_uid/chat/send", post(api::bot_chat_send))
        .route("/api/bots/:child_uid/groups", get(api::bot_groups))
        .route("/api/bots/:child_uid/groups/toggle", post(api::bot_group_toggle))
        .route("/api/bots/:child_uid/commands", get(api::bot_commands))
        .route("/api/bots/:child_uid/apis", get(api::bot_apis))
        .route("/api/bots/:child_uid/profile", get(api::bot_profile))
        .route("/api/bots/:child_uid/system", get(api::bot_system))
        .route("/api/child-qr/start", post(childqr::child_qr_start))
        .route("/api/child-qr/image", get(childqr::child_qr_image))
        .route("/api/child-qr/status", get(childqr::child_qr_status))
        .route("/api/child-cookie/import", post(childqr::child_cookie_import))
        .route("/api/admin/rentals", get(api::admin_rentals))
        .route("/api/admin/terminal/run", post(terminal::terminal_run))
        .route("/api/admin/terminal/jobs/:id", get(terminal::terminal_job))
        .with_state(state.clone());

    let port = cfg.rent.website_port;
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    println!("[rent-web] chạy tại http://localhost:{port} (config: {config_path})");
    println!("[rent-web] website_url: {}", cfg.rent.website_url);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind rent-web");
    axum::serve(listener, app).await.expect("serve rent-web");
}
