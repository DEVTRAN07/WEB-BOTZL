//! Liên kết tài khoản Zalo cho bot con (cookie-getter).
//!
//! 2 cách lấy cookie/tài khoản Zalo cho bot con:
//! 1. **Quét QR (khuyên dùng)** — website chạy ĐẦY ĐỦ luồng QR login của
//!    Zalo (`qr_login_account`, cùng code bot chính dùng để login): sinh
//!    QR → người thuê quét bằng Zalo → xác nhận → website giữ cookie +
//!    user_info, ghi `data/childbots/<uid>/cookie.json` + `account.json`
//!    (đúng định dạng bot chính dùng). Không có repo/API công khai nào tên
//!    "zalo-cookie-getter" — đây là luồng QR nội bộ, không bịa API ngoài.
//! 2. **Dán cookie JSON** — lấy cookie từ tool/extension getter ngoài rồi
//!    dán vào form; website kiểm tra JSON hợp lệ rồi mới lưu.
//!
//! Cookie là key đăng nhập: KHÔNG commit, KHÔNG log giá trị (log chỉ ghi
//! uid + số cookie), chỉ lưu local dưới `data/childbots/<uid>/`.

use crate::{
    auth::qr_user_agent, err_json, is_admin, now_secs, push_log, random_token, session_of,
    AppState, ChildQr, QrPhase,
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

const MAX_CHILD_QRS: usize = 10;

#[derive(Deserialize)]
pub(crate) struct ChildQrStartBody {
    pub group_id: String,
}

#[derive(Deserialize)]
pub(crate) struct IdQuery {
    pub id: String,
}

/// Ghi cookie + account cho bot con (định dạng giống `ZaloBot::login_qr`).
/// `cookies_json` là JSON array `ZaloCookie` đã serialize sẵn.
fn write_child_account(
    state: &AppState,
    child_uid: &str,
    user_agent: &str,
    cookies_json: &str,
) -> Result<(), String> {
    let dir = state.data_dir.join("childbots").join(child_uid);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("cookie.json"), cookies_json).map_err(|e| e.to_string())?;
    let account = json!({
        "imei": new_imei(),
        "userAgent": user_agent,
        "cookie": "cookie.json",
    });
    std::fs::write(
        dir.join("account.json"),
        serde_json::to_string_pretty(&account).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// IMEI dạng UUID v4 (đủ cho account.json bot con; bot chính sinh bằng
/// `generate_zalo_uuid`, cùng định dạng UUID).
fn new_imei() -> String {
    use rand::RngCore;
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub(crate) async fn child_qr_start(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ChildQrStartBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let s = session_of(&state, &headers)
        .await
        .ok_or_else(|| err_json(StatusCode::UNAUTHORIZED, "chưa đăng nhập"))?;
    let gid = body.group_id.trim().to_string();
    let Some(rec) = commands::rent::load_record(&state.store, &gid).await else {
        return Err(err_json(StatusCode::NOT_FOUND, "nhóm chưa có thuê nào"));
    };
    let admin = is_admin(&state, &s.uid);
    if !admin && rec.requested_by != s.uid {
        return Err(err_json(StatusCode::FORBIDDEN, "không phải thuê của bạn"));
    }
    let login_id = random_token();
    {
        let mut map = state.child_qrs.lock().await;
        // Dọn phiên QR quá 10 phút (QR Zalo hết hạn ~100s).
        map.retain(|_, l| now_secs().saturating_sub(l.created_at) < 600);
        if map.len() >= MAX_CHILD_QRS {
            return Err(err_json(
                StatusCode::TOO_MANY_REQUESTS,
                "đang có quá nhiều phiên quét, thử lại sau",
            ));
        }
        map.insert(
            login_id.clone(),
            ChildQr {
                group_id: gid.clone(),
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
            let Ok(mut map) = cb_st.child_qrs.try_lock() else {
                return;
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
        match zalo::login::qr_login_account(&ua, Some(callback)).await {
            Ok(result) => {
                let uid = zalo::login::qr_login_uid(&result.user_info).unwrap_or_default();
                let display_name = zalo::login::qr_login_display_name(&result.user_info)
                    .unwrap_or_default();
                if uid.is_empty() {
                    let mut map = st.child_qrs.lock().await;
                    if let Some(login) = map.get_mut(&lid) {
                        login.phase = QrPhase::Failed;
                        login.error = Some("quét xong nhưng không đọc được uid tài khoản".to_string());
                    }
                    return;
                }
                // Ghi cookie + account bot con (KHÔNG log giá trị cookie).
                let cookies_json = match serde_json::to_string_pretty(&result.cookies) {
                    Ok(j) => j,
                    Err(e) => {
                        let mut map = st.child_qrs.lock().await;
                        if let Some(login) = map.get_mut(&lid) {
                            login.phase = QrPhase::Failed;
                            login.error = Some(format!("không serialize được cookie: {e}"));
                        }
                        return;
                    }
                };
                let n_cookies = result.cookies.len();
                if let Err(e) = write_child_account(&st, &uid, &ua, &cookies_json) {
                    let mut map = st.child_qrs.lock().await;
                    if let Some(login) = map.get_mut(&lid) {
                        login.phase = QrPhase::Failed;
                        login.error = Some(format!("không lưu được cookie bot con: {e}"));
                    }
                    return;
                }
                // Gắn child_uid vào record thuê của nhóm.
                let gid = {
                    let map = st.child_qrs.lock().await;
                    map.get(&lid).map(|l| l.group_id.clone()).unwrap_or_default()
                };
                if let Some(mut rec) = commands::rent::load_record(&st.store, &gid).await {
                    rec.child_uid = uid.clone();
                    rec.child_display_name = display_name.clone();
                    rec.updated_at_ms = now_secs() * 1000;
                    let _ = commands::rent::save_record(&st.store, &rec).await;
                }
                push_log(&st, &format!("[rent-web] liên kết bot con: uid {uid} ({n_cookies} cookie) cho nhóm {gid}")).await;
                let mut map = st.child_qrs.lock().await;
                if let Some(login) = map.get_mut(&lid) {
                    login.phase = QrPhase::Done;
                    login.uid = Some(uid);
                    login.display_name = Some(display_name);
                }
            }
            Err(e) => {
                let mut map = st.child_qrs.lock().await;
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

pub(crate) async fn child_qr_image(
    State(state): State<Arc<AppState>>,
    Query(q): Query<IdQuery>,
) -> impl IntoResponse {
    let map = state.child_qrs.lock().await;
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

pub(crate) async fn child_qr_status(
    State(state): State<Arc<AppState>>,
    Query(q): Query<IdQuery>,
) -> impl IntoResponse {
    let map = state.child_qrs.lock().await;
    let Some(login) = map.get(&q.id) else {
        return err_json(StatusCode::NOT_FOUND, "phiên QR không tồn tại").into_response();
    };
    let phase = match login.phase {
        QrPhase::Waiting => "waiting",
        QrPhase::Scanned => "scanned",
        QrPhase::Done => "done",
        QrPhase::Failed => "failed",
    };
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "phase": phase,
            "group_id": login.group_id,
            "uid": login.uid,
            "display_name": login.display_name,
            "error": login.error,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub(crate) struct CookieImportBody {
    pub group_id: String,
    pub uid: String,
    pub display_name: Option<String>,
    /// Cookie JSON dán từ tool getter ngoài: array `ZaloCookie`
    /// ([{"name":..,"value":..,...}]) hoặc object {"cookies":[...]}.
    pub cookie_json: String,
}

pub(crate) async fn child_cookie_import(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<CookieImportBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let s = session_of(&state, &headers)
        .await
        .ok_or_else(|| err_json(StatusCode::UNAUTHORIZED, "chưa đăng nhập"))?;
    let gid = body.group_id.trim().to_string();
    let uid = body.uid.trim().to_string();
    if gid.is_empty() || uid.is_empty() || !uid.chars().all(|c| c.is_ascii_digit()) {
        return Err(err_json(
            StatusCode::BAD_REQUEST,
            "cần group_id và uid (chỉ số)",
        ));
    }
    let Some(rec) = commands::rent::load_record(&state.store, &gid).await else {
        return Err(err_json(StatusCode::NOT_FOUND, "nhóm chưa có thuê nào"));
    };
    let admin = is_admin(&state, &s.uid);
    if !admin && rec.requested_by != s.uid {
        return Err(err_json(StatusCode::FORBIDDEN, "không phải thuê của bạn"));
    }
    // Kiểm tra JSON hợp lệ + có ít nhất 1 cookie có name/value — KHÔNG
    // log giá trị cookie.
    let parsed: Value = serde_json::from_str(&body.cookie_json)
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, &format!("cookie JSON không hợp lệ: {e}")))?;
    let cookies: &Vec<Value> = match &parsed {
        Value::Array(a) => a,
        Value::Object(o) => match o.get("cookies").and_then(|v| v.as_array()) {
            Some(a) => a,
            None => {
                return Err(err_json(
                    StatusCode::BAD_REQUEST,
                    "cookie JSON phải là array hoặc {\"cookies\":[...]}",
                ))
            }
        },
        _ => {
            return Err(err_json(
                StatusCode::BAD_REQUEST,
                "cookie JSON phải là array hoặc {\"cookies\":[...]}",
            ))
        }
    };
    if cookies.is_empty()
        || !cookies.iter().all(|c| {
            c.get("name").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
                && c.get("value").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
        })
    {
        return Err(err_json(
            StatusCode::BAD_REQUEST,
            "mỗi cookie cần có name + value không rỗng",
        ));
    }
    let n = cookies.len();
    let ua = qr_user_agent(&state);
    let cookies_json =
        serde_json::to_string_pretty(cookies).map_err(|e| err_json(StatusCode::BAD_REQUEST, &format!("{e}")))?;
    write_child_account(&state, &uid, &ua, &cookies_json)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    let mut rec = rec;
    rec.child_uid = uid.clone();
    rec.child_display_name = body.display_name.clone().unwrap_or_default();
    rec.updated_at_ms = now_secs() * 1000;
    commands::rent::save_record(&state.store, &rec)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    push_log(&state, &format!("[rent-web] import cookie bot con: uid {uid} ({n} cookie, dán tay) cho nhóm {gid}")).await;
    Ok((
        StatusCode::OK,
        Json(json!({ "ok": true, "child_uid": uid, "cookies": n })),
    ))
}
