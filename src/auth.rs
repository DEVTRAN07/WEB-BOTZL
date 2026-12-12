//! Đăng nhập website bằng QR Zalo (xác thực danh tính người thuê).
//!
//! Cùng luồng probe của panel (`qr_probe_account`): sinh QR → quét → xác
//! nhận → lấy uid + display name. Cookie phiên Zalo bị bỏ đi (chỉ lấy uid
//! để biết ai đang đăng nhập), KHÔNG login bot. Phiên website: cookie
//! `rent_session` 32 byte ngẫu nhiên server-side, 30 ngày, HttpOnly.

use crate::{
    err_json, is_admin, now_secs, push_log, random_token, session_of, AppState, QrLogin, QrPhase,
    Session, SESSION_COOKIE, SESSION_TTL_SECS,
};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Json},
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

const MAX_LOGINS: usize = 20;

/// User-Agent cho luồng QR: lấy từ account.json của bot chính nếu có,
/// không thì dùng UA trình duyệt mặc định.
pub(crate) fn qr_user_agent(state: &AppState) -> String {
    if let Ok(raw) = std::fs::read_to_string(state.data_dir.join("account.json")) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(ua) = v.get("userAgent").and_then(|x| x.as_str()) {
                if !ua.is_empty() {
                    return ua.to_string();
                }
            }
        }
    }
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36".to_string()
}

#[derive(Deserialize)]
pub(crate) struct IdQuery {
    pub id: String,
}

pub(crate) async fn qr_start(
    State(state): State<Arc<AppState>>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let login_id = random_token();
    {
        let mut map = state.logins.lock().await;
        // Dọn phiên QR quá 10 phút (QR Zalo hết hạn ~100s).
        map.retain(|_, l| now_secs().saturating_sub(l.created_at) < 600);
        if map.len() >= MAX_LOGINS {
            return Err(err_json(
                StatusCode::TOO_MANY_REQUESTS,
                "đang có quá nhiều phiên chờ quét, thử lại sau",
            ));
        }
        map.insert(
            login_id.clone(),
            QrLogin {
                phase: QrPhase::Waiting,
                qr_png: None,
                uid: None,
                display_name: None,
                error: None,
                created_at: now_secs(),
            },
        );
    }
    let st = state.clone();
    let lid = login_id.clone();
    let ua = qr_user_agent(&state);
    tokio::spawn(async move {
        let cb_st = st.clone();
        let cb_lid = lid.clone();
        let callback = Box::new(move |event: zalo::login::QrLoginEvent| {
            use base64::engine::general_purpose::STANDARD;
            let mut map = match cb_st.logins.try_lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let Some(login) = map.get_mut(&cb_lid) else {
                return;
            };
            match event {
                zalo::login::QrLoginEvent::QrGenerated { image, .. } => {
                    if let Ok(bytes) = STANDARD.decode(image) {
                        login.qr_png = Some(bytes);
                    }
                }
                zalo::login::QrLoginEvent::QrScanned { display_name, .. } => {
                    login.phase = QrPhase::Scanned;
                    login.display_name = Some(display_name);
                }
                zalo::login::QrLoginEvent::QrDeclined { .. } => {
                    login.phase = QrPhase::Failed;
                    login.error = Some("QR bị từ chối trên điện thoại".to_string());
                }
                _ => {}
            }
        });
        match zalo::login::qr_probe_account(&ua, Some(callback)).await {
            Ok((uid, display_name)) => {
                let mut map = st.logins.lock().await;
                if let Some(login) = map.get_mut(&lid) {
                    login.phase = QrPhase::Done;
                    login.uid = Some(uid);
                    login.display_name = Some(display_name);
                }
            }
            Err(e) => {
                let mut map = st.logins.lock().await;
                if let Some(login) = map.get_mut(&lid) {
                    login.phase = QrPhase::Failed;
                    login.error = Some(e);
                }
            }
        }
    });
    Ok((
        StatusCode::OK,
        Json(json!({ "ok": true, "login_id": login_id })),
    ))
}

pub(crate) async fn qr_image(
    State(state): State<Arc<AppState>>,
    Query(q): Query<IdQuery>,
) -> impl IntoResponse {
    let map = state.logins.lock().await;
    match map.get(&q.id).and_then(|l| l.qr_png.clone()) {
        Some(png) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "image/png")],
            png,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "chưa có mã QR").into_response(),
    }
}

pub(crate) async fn qr_status(
    State(state): State<Arc<AppState>>,
    Query(q): Query<IdQuery>,
) -> impl IntoResponse {
    let mut map = state.logins.lock().await;
    let Some(login) = map.get(&q.id) else {
        return err_json(StatusCode::NOT_FOUND, "phiên QR không tồn tại").into_response();
    };
    let phase = match login.phase {
        QrPhase::Waiting => "waiting",
        QrPhase::Scanned => "scanned",
        QrPhase::Done => "done",
        QrPhase::Failed => "failed",
    };
    if login.phase == QrPhase::Done {
        // Quét xong → cấp phiên website ngay (uid đã xác thực bằng QR).
        let uid = login.uid.clone().unwrap_or_default();
        let display_name = login.display_name.clone().unwrap_or_default();
        map.remove(&q.id);
        drop(map);
        let token = random_token();
        let now = now_secs();
        {
            let mut sessions = state.sessions.lock().await;
            // Dọn phiên hết hạn (dùng cả created_at/expires_at).
            sessions.retain(|_, s| s.expires_at >= now && now.saturating_sub(s.created_at) <= SESSION_TTL_SECS);
            sessions.insert(
                token.clone(),
                Session {
                    uid: uid.clone(),
                    display_name: display_name.clone(),
                    created_at: now,
                    expires_at: now + SESSION_TTL_SECS,
                },
            );
        }
        push_log(&state, &format!("[rent-web] đăng nhập QR: uid {uid}")).await;
        let cookie = format!(
            "{SESSION_COOKIE}={token}; Path=/; Max-Age={SESSION_TTL_SECS}; HttpOnly; SameSite=Lax"
        );
        return (
            StatusCode::OK,
            [(header::SET_COOKIE, cookie)],
            Json(json!({
                "ok": true,
                "phase": "done",
                "uid": uid,
                "display_name": display_name,
                "is_admin": is_admin(&state, &uid),
            })),
        )
            .into_response();
    }
    let out = json!({
        "ok": true,
        "phase": phase,
        "display_name": login.display_name,
        "error": login.error,
    });
    (StatusCode::OK, Json(out)).into_response()
}

pub(crate) async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Some(session) = session_of(&state, &headers).await {
        let mut sessions = state.sessions.lock().await;
        sessions.retain(|_, s| s.uid != session.uid);
    }
    let cookie = format!("{SESSION_COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax");
    (
        StatusCode::OK,
        [(header::SET_COOKIE, cookie)],
        Json(json!({ "ok": true })),
    )
}
