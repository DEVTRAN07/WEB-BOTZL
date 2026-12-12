//! QR login Zalo cho rent-web standalone.
//!
//! Trích từ crates/zalo của JOHNTRAN-RS, chỉ giữ luồng QR website dùng:
//! probe uid khi đăng nhập web và login giữ cookie cho bot con.
//! Phần client/chat/media của bot không nằm trong gói này.

use std::sync::Arc;
use zalo_rs::api::login_qr::{login_qr, LoginQrCallback, LoginQrEvent, LoginQrOptions};
use zalo_rs::context::create_context;
use zalo_rs::http::init_http;

pub use zalo_rs::api::login_qr::LoginQrEvent as QrLoginEvent;
pub use zalo_rs::api::login_qr::LoginQrResult as QrLoginResult;

/// Trích uid tài khoản từ payload `info` của `jr.chat.zalo.me/jr/userinfo`
/// (trả về trong `LoginQrResult.user_info`). Zalo dùng `userId` cho uid ở
/// mọi API khác; thử thêm vài tên dự phòng, không có → None (fail closed).
/// Public để website rent-web dùng chung khi liên kết bot con bằng QR.
pub fn qr_login_uid(info: &serde_json::Value) -> Option<String> {
    qr_user_info_uid(info)
}

/// Trích display name từ payload user_info QR (fallback rỗng).
pub fn qr_login_display_name(info: &serde_json::Value) -> Option<String> {
    qr_user_info_display_name(info)
}

fn qr_user_info_uid(info: &serde_json::Value) -> Option<String> {
    for key in ["userId", "uid", "user_id", "id"] {
        if let Some(v) = info.get(key).and_then(|v| v.as_str()) {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn qr_user_info_display_name(info: &serde_json::Value) -> Option<String> {
    for key in ["displayName", "display_name", "name"] {
        if let Some(v) = info.get(key).and_then(|v| v.as_str()) {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Probe đăng nhập bằng QR — chạy ĐẦY ĐỦ luồng QR của Zalo (sinh QR → chờ
/// quét → chờ xác nhận → lấy user info) trên context + cookie store RIÊNG,
/// rồi trả `(uid, display_name)` của tài khoản vừa quét + xác nhận.
///
/// KHÁC `ZaloBot::login_qr`: KHÔNG ghi `cookie.json`/`account.json`,
/// KHÔNG login bot, KHÔNG động vào session đang chạy của bot. Cookie phiên
/// Zalo vừa cấp bị bỏ đi sau khi probe xong (chỉ lấy uid để đối chiếu chủ
/// bot). Dùng cho login panel bằng QR: quét xong mới biết uid người quét,
/// đối chiếu với uid chủ bot rồi mới cấp phiên panel.
///
/// `callback` nhận event tiến trình (`QrGenerated` mang ảnh QR base64,
/// `QrScanned` mang tên người quét, ...). Probe tối đa ~100s (QR hết hạn
/// theo Zalo). Trả Err khi QR hết hạn/bị từ chối/lỗi mạng/không đọc được uid.
pub async fn qr_probe_account(
    user_agent: &str,
    callback: Option<LoginQrCallback>,
) -> Result<(String, String), String> {
    let mut ctx = create_context(30, 685);
    let store = Arc::new(reqwest_cookie_store::CookieStoreMutex::new(
        cookie_store::CookieStore::new(None),
    ));
    init_http(&ctx, store).await.map_err(|e| e.to_string())?;
    // Tên người quét (từ event QrScanned) làm fallback nếu user_info
    // không có displayName.
    let scanned_name = Arc::new(std::sync::Mutex::new(None::<String>));
    let scanned_name_cb = scanned_name.clone();
    let wrapped_cb: LoginQrCallback = Box::new(move |event| {
        if let LoginQrEvent::QrScanned {
            display_name, ..
        } = &event
        {
            *scanned_name_cb.lock().unwrap() = Some(display_name.clone());
        }
        if let Some(cb) = &callback {
            cb(event);
        }
    });
    let result = login_qr(
        &mut ctx,
        LoginQrOptions {
            user_agent: user_agent.to_string(),
            qr_path: None,
        },
        Some(wrapped_cb),
    )
    .await
    .map_err(|e| e.to_string())?;
    let uid = qr_user_info_uid(&result.user_info).ok_or_else(|| {
        let keys = result
            .user_info
            .as_object()
            .map(|o| {
                o.keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();
        format!("không đọc được uid từ user_info QR (keys: {keys})")
    })?;
    let display_name = qr_user_info_display_name(&result.user_info)
        .or_else(|| scanned_name.lock().unwrap().clone())
        .unwrap_or_default();
    Ok((uid, display_name))
}

/// Đăng nhập bằng QR và GIỮ LẠI cookie — cùng luồng `qr_probe_account`
/// nhưng trả về toàn bộ `QrLoginResult` (cookies + user_info) thay vì bỏ
/// cookie đi. Dùng cho website thuê bot con: quét QR để liên kết tài khoản
/// Zalo cho bot con (cookie-getter). Caller TỰ ghi `cookie.json` +
/// `account.json` cho bot con (định dạng giống `ZaloBot::login_qr`:
/// cookie = JSON array `ZaloCookie`, account = {"imei","userAgent",
/// "cookie":"cookie.json"}) và KHÔNG log giá trị cookie. Cookie là key
/// đăng nhập: chỉ lưu local, không commit.
pub async fn qr_login_account(
    user_agent: &str,
    callback: Option<LoginQrCallback>,
) -> Result<QrLoginResult, String> {
    let mut ctx = create_context(30, 685);
    let store = Arc::new(reqwest_cookie_store::CookieStoreMutex::new(
        cookie_store::CookieStore::new(None),
    ));
    init_http(&ctx, store).await.map_err(|e| e.to_string())?;
    login_qr(
        &mut ctx,
        LoginQrOptions {
            user_agent: user_agent.to_string(),
            qr_path: None,
        },
        callback,
    )
    .await
    .map_err(|e| e.to_string())
}
