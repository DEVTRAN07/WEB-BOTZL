//! Client HTTP dùng chung cho cả bot.
//!
//! Trước đây mỗi lần gọi HTTP ở một số đường nóng lại build
//! `reqwest::Client` mới (`Client::new()` / `Client::builder()`):
//! anti kiểm duyệt ảnh (`ai_check`), anti quét QR (`qr_scan`), tải ảnh
//! nền theme (`themecmd`) — mỗi ảnh trong nhóm bật anti là 1 client mới.
//! Client mới = pool kết nối + TLS config mới, không tái dùng được
//! keep-alive/TLS session của request trước (mỗi request HTTPS phải
//! handshake lại).
//!
//! `shared_client()` trả cùng 1 `&'static Client` cho mọi call site
//! (khởi tạo 1 lần bằng `OnceLock`, như `dict::client()` và
//! `syscmds::shared_avatar_http()` đã làm trước đó).
//!
//! Không đổi hành vi:
//! - Client chung KHÔNG đặt timeout ở mức client (như `Client::new()`).
//!   Call site nào trước đây đặt timeout ở client thì đặt lại ở mức
//!   request (`.timeout(...)` trên `RequestBuilder`) — tương đương cho
//!   request đó, và các call site không timeout vẫn không timeout.
//! - Pool mặc định của reqwest giữ nguyên (không chỉnh `pool_max_idle_per_host`).

use std::sync::OnceLock;

pub fn shared_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .tcp_nodelay(true)
            .tcp_keepalive(std::time::Duration::from_secs(20))
            .http2_adaptive_window(true)
            .http2_keep_alive_interval(Some(std::time::Duration::from_secs(15)))
            .http2_keep_alive_timeout(std::time::Duration::from_secs(10))
            .http2_keep_alive_while_idle(true)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_client_tra_cung_1_con_tro() {
        let a = shared_client() as *const reqwest::Client;
        let b = shared_client() as *const reqwest::Client;
        assert_eq!(a, b, "shared_client phải trả cùng 1 client");
        assert!(!a.is_null());
    }
}
