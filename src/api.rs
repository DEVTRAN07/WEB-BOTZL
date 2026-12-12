//! API thuê bot con + dữ liệu 7 mục panel riêng từng bot.
//!
//! Quy tắc hiển thị: chỉ dữ liệu của bot đó (lọc theo nhóm đã thuê).
//! - STORE/TĨNH (đọc trực tiếp): nhóm, anti, lệnh, hồ sơ bot con, backup.
//! - LIVE (proxy upstream panel bot chính): telemetry, chat, log, bạn bè,
//!   probe API, lỗi. Upstream offline → field `live: false` + ghi chú,
//!   KHÔNG bịa số.

use crate::{
    err_json, is_admin, now_secs, push_log, session_of, upstream, AppState, Session,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use commands::rent::{self, RentRecord, RentStatus};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

type ApiResult = Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)>;

/// Bảng giá công khai (không cần đăng nhập) — giá trong config [rent].
pub(crate) async fn prices(State(state): State<Arc<AppState>>) -> Json<Value> {
    let r = &state.cfg.rent;
    Json(json!({
        "ok": true,
        "price_1d": r.price_1d,
        "price_7d": r.price_7d,
        "price_30d": r.price_30d,
        "website_url": r.website_url,
    }))
}

async fn require_login(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Session, (StatusCode, Json<Value>)> {
    session_of(state, headers)
        .await
        .ok_or_else(|| err_json(StatusCode::UNAUTHORIZED, "chưa đăng nhập — quét QR Zalo để đăng nhập"))
}

fn rent_json(r: &RentRecord, now: u64) -> Value {
    json!({
        "group_id": r.group_id,
        "group_name": r.group_name,
        "package_days": r.package_days,
        "status": format!("{:?}", r.status).to_lowercase(),
        "status_vi": r.status.label_vi(),
        "requested_by": r.requested_by,
        "requested_at_ms": r.requested_at_ms,
        "activated_by": r.activated_by,
        "starts_at_ms": r.starts_at_ms,
        "ends_at_ms": r.ends_at_ms,
        "ends_at": rent::format_vn_datetime(r.ends_at_ms),
        "remaining": if r.status == RentStatus::Active { rent::format_remaining(r.remaining_ms(now)) } else { "—".to_string() },
        "child_uid": r.child_uid,
        "child_display_name": r.child_display_name,
    })
}

/// Thuê của bot con này (tìm theo child_uid; bot chưa liên kết thì rỗng).
async fn rentals_for_bot(state: &AppState, child_uid: &str) -> Vec<RentRecord> {
    rent::list_records(&state.store)
        .await
        .into_iter()
        .filter(|r| r.child_uid == child_uid)
        .collect()
}

/// Thuê mà session này được xem: admin → tất cả; người thuê → thuê do
/// chính mình đăng ký (requested_by == uid).
async fn visible_rentals(state: &AppState, s: &Session) -> Vec<RentRecord> {
    let all = rent::list_records(&state.store).await;
    if is_admin(state, &s.uid) {
        return all;
    }
    all.into_iter()
        .filter(|r| r.requested_by == s.uid)
        .collect()
}

#[cfg(test)]
pub(crate) async fn visible_rentals_for_test(
    state: &AppState,
    uid: &str,
    admin: bool,
) -> Vec<RentRecord> {
    let s = Session {
        uid: uid.to_string(),
        display_name: String::new(),
        created_at: 0,
        expires_at: u64::MAX,
    };
    let _ = admin;
    visible_rentals(state, &s).await
}

async fn require_bot_access(
    state: &AppState,
    headers: &HeaderMap,
    child_uid: &str,
) -> Result<(Session, Vec<RentRecord>), (StatusCode, Json<Value>)> {
    let s = require_login(state, headers).await?;
    let recs = rentals_for_bot(state, child_uid).await;
    if recs.is_empty() {
        return Err(err_json(
            StatusCode::NOT_FOUND,
            "không có bot con này (chưa liên kết tài khoản Zalo cho thuê nào)",
        ));
    }
    let admin = is_admin(state, &s.uid);
    if !admin && !recs.iter().any(|r| r.requested_by == s.uid) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "bot này không phải của bạn — tài khoản chưa thuê thì không xem được gì",
        ));
    }
    Ok((s, recs))
}

pub(crate) async fn me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Json<Value> {
    match session_of(&state, &headers).await {
        Some(s) => {
            let recs = visible_rentals(&state, &s).await;
            Json(json!({
                "ok": true,
                "logged_in": true,
                "uid": s.uid,
                "display_name": s.display_name,
                "is_admin": is_admin(&state, &s.uid),
                "rentals": recs.iter().map(|r| rent_json(r, now_secs() * 1000)).collect::<Vec<_>>(),
            }))
        }
        None => Json(json!({ "ok": true, "logged_in": false })),
    }
}

#[derive(Deserialize)]
pub(crate) struct RegisterBody {
    pub group_id: String,
    pub package_days: u64,
}

pub(crate) async fn rent_register(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<RegisterBody>,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    let gid = body.group_id.trim();
    if gid.is_empty() || gid.len() > 32 || !gid.chars().all(|c| c.is_ascii_digit()) {
        return Err(err_json(
            StatusCode::BAD_REQUEST,
            "group_id phải là id nhóm Zalo (chỉ số)",
        ));
    }
    if !matches!(body.package_days, 1 | 7 | 30) {
        return Err(err_json(
            StatusCode::BAD_REQUEST,
            "chỉ có gói 1, 7 hoặc 30 ngày",
        ));
    }
    let now_ms = now_secs() * 1000;
    if let Some(rec) = rent::load_record(&state.store, gid).await {
        if rec.status == RentStatus::Active {
            return Err(err_json(
                StatusCode::CONFLICT,
                "nhóm này đang thuê rồi — gia hạn bằng /mybot giathan",
            ));
        }
        if rec.status == RentStatus::Pending {
            return Err(err_json(
                StatusCode::CONFLICT,
                "nhóm này đã đăng ký, đang chờ admin kích hoạt",
            ));
        }
    }
    let rec = RentRecord::new_pending(gid, body.package_days, &s.uid, now_ms);
    rent::save_record(&state.store, &rec)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    push_log(&state, &format!("[rent-web] đăng ký thuê: nhóm {gid} gói {} ngày (uid {})", body.package_days, s.uid)).await;
    Ok((StatusCode::OK, Json(json!({ "ok": true, "rent": rent_json(&rec, now_ms) }))))
}

#[derive(Deserialize)]
pub(crate) struct ExtendBody {
    pub group_id: String,
    pub days: u64,
}

pub(crate) async fn rent_extend(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ExtendBody>,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    let now_ms = now_secs() * 1000;
    let Some(mut rec) = rent::load_record(&state.store, &body.group_id).await else {
        return Err(err_json(StatusCode::NOT_FOUND, "nhóm chưa có thuê nào"));
    };
    let admin = is_admin(&state, &s.uid);
    if !admin && rec.requested_by != s.uid {
        return Err(err_json(StatusCode::FORBIDDEN, "không phải thuê của bạn"));
    }
    if !(1..=rent::MAX_EXTEND_DAYS).contains(&body.days) {
        return Err(err_json(
            StatusCode::BAD_REQUEST,
            &format!("gia hạn 1–{} ngày mỗi lần", rent::MAX_EXTEND_DAYS),
        ));
    }
    match rec.status {
        RentStatus::Active => {
            rec.ends_at_ms += body.days * rent::DAY_MS;
            rec.reminded_1d = false;
        }
        RentStatus::Pending => {
            rec.package_days += body.days;
        }
        _ => {
            return Err(err_json(
                StatusCode::CONFLICT,
                &format!("thuê đang «{}», đăng ký lại trước", rec.status.label_vi()),
            ));
        }
    }
    rec.updated_at_ms = now_ms;
    rent::save_record(&state.store, &rec)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    Ok((StatusCode::OK, Json(json!({ "ok": true, "rent": rent_json(&rec, now_ms) }))))
}

#[derive(Deserialize)]
pub(crate) struct GroupBody {
    pub group_id: String,
}

pub(crate) async fn rent_cancel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<GroupBody>,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    let now_ms = now_secs() * 1000;
    let Some(mut rec) = rent::load_record(&state.store, &body.group_id).await else {
        return Err(err_json(StatusCode::NOT_FOUND, "nhóm chưa có thuê nào"));
    };
    let admin = is_admin(&state, &s.uid);
    if !admin && rec.requested_by != s.uid {
        return Err(err_json(StatusCode::FORBIDDEN, "không phải thuê của bạn"));
    }
    if !matches!(rec.status, RentStatus::Active | RentStatus::Pending) {
        return Err(err_json(
            StatusCode::CONFLICT,
            &format!("thuê đang «{}», không hủy được", rec.status.label_vi()),
        ));
    }
    rec.status = RentStatus::Cancelled;
    rec.updated_at_ms = now_ms;
    rent::save_record(&state.store, &rec)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    // Tắt bot ở nhóm (ghi ThreadData — cùng đường panel/bot).
    if let Ok(mut data) = store::threads::get_data(&state.store, &body.group_id).await {
        data.bot_enabled = Some(false);
        let _ = store::threads::set_data(&state.store, &body.group_id, &data).await;
    }
    push_log(&state, &format!("[rent-web] hủy thuê: nhóm {} (uid {})", body.group_id, s.uid)).await;
    Ok((StatusCode::OK, Json(json!({ "ok": true, "rent": rent_json(&rec, now_ms) }))))
}

pub(crate) async fn rent_activate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<GroupBody>,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    if !is_admin(&state, &s.uid) {
        return Err(err_json(StatusCode::FORBIDDEN, "chỉ admin mới kích hoạt thuê"));
    }
    let now_ms = now_secs() * 1000;
    let Some(mut rec) = rent::load_record(&state.store, &body.group_id).await else {
        return Err(err_json(StatusCode::NOT_FOUND, "nhóm chưa đăng ký thuê"));
    };
    if rec.status == RentStatus::Active {
        return Err(err_json(StatusCode::CONFLICT, "nhóm đã kích hoạt rồi"));
    }
    if rec.status != RentStatus::Pending {
        return Err(err_json(
            StatusCode::CONFLICT,
            &format!("thuê đang «{}», không kích hoạt được", rec.status.label_vi()),
        ));
    }
    rec.status = RentStatus::Active;
    rec.activated_by = s.uid.clone();
    rec.starts_at_ms = now_ms;
    rec.ends_at_ms = now_ms + rec.package_days * rent::DAY_MS;
    rec.reminded_1d = false;
    rec.updated_at_ms = now_ms;
    rent::save_record(&state.store, &rec)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    if let Ok(mut data) = store::threads::get_data(&state.store, &body.group_id).await {
        data.bot_enabled = Some(true);
        let _ = store::threads::set_data(&state.store, &body.group_id, &data).await;
    }
    push_log(&state, &format!("[rent-web] kích hoạt thuê: nhóm {} gói {} ngày", body.group_id, rec.package_days)).await;
    Ok((StatusCode::OK, Json(json!({ "ok": true, "rent": rent_json(&rec, now_ms) }))))
}

pub(crate) async fn rentals_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    let now = now_secs() * 1000;
    let recs = visible_rentals(&state, &s).await;
    Ok((
        StatusCode::OK,
        Json(json!({ "ok": true, "rentals": recs.iter().map(|r| rent_json(r, now)).collect::<Vec<_>>() })),
    ))
}

pub(crate) async fn admin_rentals(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult {
    let s = require_login(&state, &headers).await?;
    if !is_admin(&state, &s.uid) {
        return Err(err_json(StatusCode::FORBIDDEN, "chỉ admin mới xem được tất cả thuê"));
    }
    let now = now_secs() * 1000;
    let recs = rent::list_records(&state.store).await;
    Ok((
        StatusCode::OK,
        Json(json!({ "ok": true, "rentals": recs.iter().map(|r| rent_json(r, now)).collect::<Vec<_>>() })),
    ))
}

// ---------------------------------------------------------------------------
// 7 mục panel riêng từng bot.
// ---------------------------------------------------------------------------

fn group_ids(recs: &[RentRecord]) -> Vec<String> {
    recs.iter().map(|r| r.group_id.clone()).collect()
}

/// 1. Tổng quan: thuê + trạng thái nhóm (store) + telemetry live (upstream).
pub(crate) async fn bot_overview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let now = now_secs() * 1000;
    let live = upstream::upstream_online(&state).await;
    let metrics = if live {
        upstream::upstream_get(&state, "/panel/api/metrics").await
    } else {
        None
    };
    let mut groups = Vec::new();
    for gid in group_ids(&recs) {
        let enabled = store::threads::get_data(&state.store, &gid)
            .await
            .map(|d| d.bot_enabled.unwrap_or(false))
            .unwrap_or(false);
        groups.push(json!({ "group_id": gid, "bot_enabled": enabled }));
    }
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "live_note": if live { Value::Null } else { Value::String("panel bot chính chưa kết nối — telemetry live chưa có, chỉ hiện dữ liệu thuê + trạng thái nhóm".to_string()) },
            "rentals": recs.iter().map(|r| rent_json(r, now)).collect::<Vec<_>>(),
            "groups": groups,
            "metrics": metrics,
        })),
    ))
}

/// 2. Zalo Chat: hội thoại của nhóm đã thuê (live qua upstream) + gửi tin.
pub(crate) async fn bot_chat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let gids = group_ids(&recs);
    let live = upstream::upstream_online(&state).await;
    let mut threads = Vec::new();
    let mut messages = Vec::new();
    if live {
        // Route thật của panel chính: /panel/api/chat/main/threads và
        // /panel/api/chat/main/messages?threadId=..&type=1 — lọc theo
        // nhóm đã thuê. Trả sai shape thì bỏ qua (fallback bên dưới).
        if let Some(v) = upstream::upstream_get(&state, "/panel/api/chat/main/threads").await {
            let arr: Vec<Value> = if let Some(a) = v.as_array() {
                a.clone()
            } else if let Some(a) = v.get("threads").and_then(|x| x.as_array()) {
                a.clone()
            } else {
                Vec::new()
            };
            for t in arr {
                let id = t.get("thread_id").and_then(|x| x.as_str()).unwrap_or("");
                if gids.iter().any(|g| g == id) {
                    threads.push(t.clone());
                }
            }
        }
        for gid in &gids {
            if let Some(v) = upstream::upstream_get(
                &state,
                &format!("/panel/api/chat/main/messages?threadId={gid}&type=1&limit=60"),
            )
            .await
            {
                let arr: Vec<Value> = if let Some(a) = v.as_array() {
                    a.clone()
                } else if let Some(a) = v.get("messages").and_then(|x| x.as_array()) {
                    a.clone()
                } else {
                    Vec::new()
                };
                for m in arr {
                    messages.push(m.clone());
                }
            }
        }
    }
    if threads.is_empty() {
        for gid in &gids {
            threads.push(json!({ "thread_id": gid, "name": gid, "is_group": true }));
        }
    }
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "live_note": if live { Value::Null } else { Value::String("panel bot chính chưa kết nối — chưa xem được tin nhắn live, chỉ thấy danh sách nhóm đã thuê".to_string()) },
            "threads": threads,
            "messages": messages,
        })),
    ))
}

#[derive(Deserialize)]
pub(crate) struct ChatSendBody {
    pub thread_id: String,
    pub msg: String,
}

pub(crate) async fn bot_chat_send(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
    Json(body): Json<ChatSendBody>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    if !recs.iter().any(|r| r.group_id == body.thread_id) {
        return Err(err_json(StatusCode::FORBIDDEN, "chỉ gửi được vào nhóm bot này đang thuê"));
    }
    if body.msg.trim().is_empty() {
        return Err(err_json(StatusCode::BAD_REQUEST, "tin nhắn trống"));
    }
    let live = upstream::upstream_online(&state).await;
    if !live {
        return Err(err_json(
            StatusCode::SERVICE_UNAVAILABLE,
            "panel bot chính chưa kết nối nên chưa gửi được tin",
        ));
    }
    // Gửi qua tài khoản bot chính (tài khoản bot con chưa có runtime live).
    let res = upstream::upstream_post(
        &state,
        "/panel/api/chat/main/send",
        &json!({ "threadId": body.thread_id, "msg": body.msg }),
    )
    .await;
    match res {
        Some(v) => Ok((StatusCode::OK, Json(v))),
        None => Err(err_json(
            StatusCode::BAD_GATEWAY,
            "gửi qua panel bot chính thất bại",
        )),
    }
}

/// 3. Quản lý nhóm: ThreadData trực tiếp từ Store (đầy đủ như panel chính).
pub(crate) async fn bot_groups(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let mut groups = Vec::new();
    for r in &recs {
        let data = store::threads::get_data(&state.store, &r.group_id)
            .await
            .unwrap_or_default();
        let raw = state
            .store
            .get(&r.group_id)
            .await
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
        groups.push(json!({
            "group_id": r.group_id,
            "bot_enabled": data.bot_enabled,
            "admin_only": data.admin_only,
            "event_welcome": data.event_welcome,
            "event_guard": data.event_guard,
            "anti": raw,
        }));
    }
    Ok((StatusCode::OK, Json(json!({ "ok": true, "groups": groups }))))
}

#[derive(Deserialize)]
pub(crate) struct GroupToggleBody {
    pub group_id: String,
    pub key: String,
    pub enabled: bool,
}

pub(crate) async fn bot_group_toggle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
    Json(body): Json<GroupToggleBody>,
) -> ApiResult {
    let (s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    if !recs.iter().any(|r| r.group_id == body.group_id) {
        return Err(err_json(StatusCode::FORBIDDEN, "không phải nhóm của bot này"));
    }
    // Công tắc on/off chỉ admin dùng được (quy tắc cứng) — chủ thuê bật/
    // tắt bot bằng lệnh /mybot (thue/huethue), không bằng toggle web.
    if !is_admin(&state, &s.uid) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "chỉ admin mới đổi được công tắc này",
        ));
    }
    let mut data = store::threads::get_data(&state.store, &body.group_id)
        .await
        .unwrap_or_default();
    match body.key.as_str() {
        "bot_enabled" => data.bot_enabled = Some(body.enabled),
        "admin_only" => data.admin_only = Some(body.enabled),
        "event_welcome" => data.event_welcome = Some(body.enabled),
        "event_guard" => data.event_guard = Some(body.enabled),
        _ => {
            return Err(err_json(
                StatusCode::BAD_REQUEST,
                "key không hỗ trợ (bot_enabled, admin_only, event_welcome, event_guard)",
            ));
        }
    }
    store::threads::set_data(&state.store, &body.group_id, &data)
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, &format!("không lưu được: {e}")))?;
    Ok((StatusCode::OK, Json(json!({ "ok": true }))))
}

/// 4. Danh mục lệnh: registry tĩnh (đầy đủ như panel chính).
pub(crate) async fn bot_commands(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, _recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let groups = commands::admin::collect_menu_groups(true, true);
    let out: Vec<Value> = groups
        .iter()
        .map(|g| {
            json!({
                "slug": g.group.slug,
                "name": g.group.name,
                "icon": g.group.icon,
                "commands": g.commands.iter().map(|c| json!({
                    "name": c.name,
                    "usage": c.usage,
                    "description": c.description,
                    "role": c.role,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok((StatusCode::OK, Json(json!({ "ok": true, "groups": out, "total": out.iter().map(|g| g["commands"].as_array().map(|a| a.len()).unwrap_or(0)).sum::<usize>() }))))
}

/// 5. Quản lý API: định nghĩa + probe live qua upstream (chỉ đọc — key
/// toàn cục, chỉ chủ bot sửa ở panel chính).
pub(crate) async fn bot_apis(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, _recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let live = upstream::upstream_online(&state).await;
    let apis = if live {
        upstream::upstream_get(&state, "/panel/api/apis").await
    } else {
        None
    };
    let check = if live {
        upstream::upstream_get(&state, "/panel/api/apis/check").await
    } else {
        None
    };
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "live_note": if live { Value::Null } else { Value::String("panel bot chính chưa kết nối — chưa probe được API, key API là toàn cục nên chỉ xem ở đây, sửa ở panel chính".to_string()) },
            "apis": apis,
            "check": check,
        })),
    ))
}

/// 6. Hồ sơ & dữ liệu: tài khoản bot con (file) + nhóm thuê + backup.
pub(crate) async fn bot_profile(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let dir = state.data_dir.join("childbots").join(&child_uid);
    let account = std::fs::read_to_string(dir.join("account.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let has_cookie = dir.join("cookie.json").exists();
    let live = upstream::upstream_online(&state).await;
    let friends = if live {
        upstream::upstream_get(&state, "/panel/api/profile").await
    } else {
        None
    };
    let now = now_secs() * 1000;
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "child_uid": child_uid,
            "account_linked": has_cookie,
            "account": account,
            "rentals": recs.iter().map(|r| rent_json(r, now)).collect::<Vec<_>>(),
            "friends_live": friends,
        })),
    ))
}

/// 7. Giám sát hệ thống: RAM/uptime rent-web + DB health + log.
pub(crate) async fn bot_system(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(child_uid): Path<String>,
) -> ApiResult {
    let (_s, recs) = require_bot_access(&state, &headers, &child_uid).await?;
    let live = upstream::upstream_online(&state).await;
    let errors = if live {
        upstream::upstream_get(&state, "/panel/api/errors").await
    } else {
        None
    };
    let db_health = if live {
        upstream::upstream_get(&state, "/panel/api/database/health").await
    } else {
        None
    };
    let db_path = state.db_path.clone();
    let db_size = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let log = state.log.lock().await.clone();
    let uptime = state.started_at.elapsed().as_secs();
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "live_note": if live { Value::Null } else { Value::String("panel bot chính chưa kết nối — log/lỗi live chưa có, chỉ hiện log của website".to_string()) },
            "rentals": recs.len(),
            "uptime_secs": uptime,
            "db_path": db_path,
            "db_size": db_size,
            "db_health": db_health,
            "errors_live": errors,
            "log": log,
        })),
    ))
}
