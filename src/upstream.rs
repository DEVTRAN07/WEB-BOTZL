//! Proxy dữ liệu LIVE tới panel bot chính (localhost:8000).
//!
//! rent-web là tiến trình riêng, KHÔNG có RAM của bot (telemetry, log,
//! tin nhắn gần đây, bạn bè, probe API...). Các mục live của panel web
//! từng bot lấy qua proxy này tới panel bot chính
//! (`[rent] panel_upstream_url`, mặc định http://localhost:8000, auth bằng
//! `[panel] token`). Upstream offline → trả None, handler hiển thị
//! "chưa kết nối live" thay vì bịa số.

use crate::AppState;
use serde_json::Value;

/// GET {upstream}{path} (kèm token panel nếu có). Timeout ngắn (3s).
/// Trả None khi upstream lỗi/offline/không phải JSON.
pub(crate) async fn upstream_get(state: &AppState, path: &str) -> Option<Value> {
    let base = state.cfg.rent.panel_upstream_url.trim_end_matches('/');
    let token = state.cfg.panel.token.trim();
    let url = if token.is_empty() {
        format!("{base}{path}")
    } else if path.contains('?') {
        format!("{base}{path}&token={token}")
    } else {
        format!("{base}{path}?token={token}")
    };
    let resp = state
        .http
        .get(&url)
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

/// POST {upstream}{path} với body JSON (kèm token panel nếu có).
pub(crate) async fn upstream_post(
    state: &AppState,
    path: &str,
    body: &Value,
) -> Option<Value> {
    let base = state.cfg.rent.panel_upstream_url.trim_end_matches('/');
    let token = state.cfg.panel.token.trim();
    let url = if token.is_empty() {
        format!("{base}{path}")
    } else if path.contains('?') {
        format!("{base}{path}&token={token}")
    } else {
        format!("{base}{path}?token={token}")
    };
    let resp = state
        .http
        .post(&url)
        .json(body)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

/// Upstream có đang online không (dùng cho banner trạng thái).
pub(crate) async fn upstream_online(state: &AppState) -> bool {
    let base = state.cfg.rent.panel_upstream_url.trim_end_matches('/');
    state
        .http
        .get(format!("{base}/health"))
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}
