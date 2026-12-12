//! Thuê bot con (/mybot) — logic thuê theo nhóm + danh sách lệnh thuê.
//!
//! 1 thuê = 1 nhóm (group id). Trạng thái: chờ kích hoạt (pending) → đang
//! thuê (active) → hết hạn (expired) / đã hủy (cancelled). Hết hạn: tick
//! 60s của router tự tắt bot ở nhóm đó (nhóm về OFF) + nhắc trước 1 ngày.
//!
//! Lưu trong Store chính (`data/store.json`, key `rent:{gid}`) — cùng Store
//! panel đang dùng nên website rent-web đọc/ghi chung được. File data/
//! là local-only, không commit.
//!
//! /mybot là ENTRY DUY NHẤT cho thuê: không có lệnh /thuebot, /giathue...
//! riêng lẻ. /mybot trần → card + text danh sách 7 lệnh thuê (mẫu folder
//! menu music/game). /mybot không liên quan gì đến /bot.

use config::RentConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use store::{Store, StoreError};

/// 1 ngày tính bằng ms.
pub const DAY_MS: u64 = 86_400_000;
/// Nhắc trước khi hết hạn bao lâu (1 ngày).
pub const REMIND_BEFORE_MS: u64 = 86_400_000;
/// Gia hạn tối đa mỗi lần (ngày) — chống gõ nhầm số khổng lồ.
pub const MAX_EXTEND_DAYS: u64 = 365;

/// Tiền tố key thuê trong Store.
pub const RENT_KEY_PREFIX: &str = "rent:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RentStatus {
    Pending,
    Active,
    Expired,
    Cancelled,
}

impl RentStatus {
    pub fn label_vi(&self) -> &'static str {
        match self {
            RentStatus::Pending => "Chờ kích hoạt",
            RentStatus::Active => "Đang thuê",
            RentStatus::Expired => "Hết hạn",
            RentStatus::Cancelled => "Đã hủy",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentRecord {
    pub group_id: String,
    #[serde(default)]
    pub group_name: String,
    pub package_days: u64,
    pub status: RentStatus,
    #[serde(default)]
    pub requested_by: String,
    pub requested_at_ms: u64,
    #[serde(default)]
    pub activated_by: String,
    #[serde(default)]
    pub starts_at_ms: u64,
    #[serde(default)]
    pub ends_at_ms: u64,
    #[serde(default)]
    pub reminded_1d: bool,
    #[serde(default)]
    pub updated_at_ms: u64,
    /// UID Zalo của bot con (tài khoản quét QR liên kết cho thuê này).
    /// Rỗng = chưa liên kết tài khoản bot con.
    #[serde(default)]
    pub child_uid: String,
    #[serde(default)]
    pub child_display_name: String,
}

impl RentRecord {
    pub fn new_pending(gid: &str, package_days: u64, requested_by: &str, now_ms: u64) -> Self {
        Self {
            group_id: gid.to_string(),
            group_name: String::new(),
            package_days,
            status: RentStatus::Pending,
            requested_by: requested_by.to_string(),
            requested_at_ms: now_ms,
            activated_by: String::new(),
            starts_at_ms: 0,
            ends_at_ms: 0,
            reminded_1d: false,
            updated_at_ms: now_ms,
            child_uid: String::new(),
            child_display_name: String::new(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == RentStatus::Active
    }

    /// Số ms còn lại tới hạn (âm = đã quá hạn).
    pub fn remaining_ms(&self, now_ms: u64) -> i64 {
        self.ends_at_ms as i64 - now_ms as i64
    }
}

pub fn rent_key(gid: &str) -> String {
    format!("{RENT_KEY_PREFIX}{gid}")
}

pub fn is_rent_key(key: &str) -> bool {
    key.starts_with(RENT_KEY_PREFIX)
}

pub async fn load_record(store: &Store, gid: &str) -> Option<RentRecord> {
    let raw = store.get(&rent_key(gid)).await.ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

pub async fn save_record(store: &Store, rec: &RentRecord) -> Result<(), StoreError> {
    let raw = serde_json::to_string(rec)?;
    store.set(&rent_key(&rec.group_id), &raw).await
}

/// Liệt kê toàn bộ thuê (sắp xếp theo hạn hết tăng dần; chưa có hạn thì cuối).
pub async fn list_records(store: &Store) -> Vec<RentRecord> {
    let all = match store.all().await {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };
    let mut out: Vec<RentRecord> = all
        .iter()
        .filter(|(k, _)| is_rent_key(k))
        .filter_map(|(_, v)| serde_json::from_str::<RentRecord>(v).ok())
        .collect();
    out.sort_by_key(|r| {
        if r.ends_at_ms == 0 {
            u64::MAX
        } else {
            r.ends_at_ms
        }
    });
    out
}

// ---------------------------------------------------------------------------
// Định dạng ngày/giờ (giờ Việt Nam, UTC+7) — không thêm chrono, tính tay
// bằng thuật toán civil-from-days (Howard Hinnant, domain công cộng).
// ---------------------------------------------------------------------------

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// "11/12/2026 21:45" (giờ Việt Nam). ms = 0 → "—".
pub fn format_vn_datetime(ms: u64) -> String {
    if ms == 0 {
        return "—".to_string();
    }
    let secs = (ms / 1000) as i64 + 7 * 3600;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{d:02}/{m:02}/{y} {:02}:{:02}", tod / 3600, (tod % 3600) / 60)
}

/// "3 ngày 5 giờ" / "5 giờ 20 phút" / "đã hết hạn".
pub fn format_remaining(left_ms: i64) -> String {
    if left_ms <= 0 {
        return "đã hết hạn".to_string();
    }
    let mins = left_ms / 60_000;
    let days = mins / 1440;
    let hours = (mins % 1440) / 60;
    let minutes = mins % 60;
    if days > 0 {
        if hours > 0 {
            format!("{days} ngày {hours} giờ")
        } else {
            format!("{days} ngày")
        }
    } else if hours > 0 {
        format!("{hours} giờ {minutes} phút")
    } else {
        format!("{minutes} phút")
    }
}

/// "10.000đ" / giá 0 (chưa đặt) → "Chưa đặt giá".
pub fn fmt_price(vnd: u64) -> String {
    if vnd == 0 {
        return "Chưa đặt giá".to_string();
    }
    let s = vnd.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("{out}đ")
}

// ---------------------------------------------------------------------------
// Danh sách 7 lệnh thuê trong /mybot — (usage không prefix, mô tả).
// ---------------------------------------------------------------------------

pub const RENT_COMMANDS: &[(&str, &str)] = &[
    (
        "mybot thue <1|7|30>",
        "Thuê bot cho nhóm theo gói 1/7/30 ngày",
    ),
    ("mybot giathue", "Xem bảng giá thuê theo ngày"),
    (
        "mybot giathan <số ngày>",
        "Gia hạn, cộng dồn vào hạn đang có",
    ),
    (
        "mybot thoihan",
        "Xem còn bao nhiêu ngày, hết hạn lúc nào",
    ),
    (
        "mybot huethue",
        "Hủy thuê (bot tắt ngay, không hoàn tiền)",
    ),
    (
        "mybot dsthue",
        "Danh sách các nhóm đang thuê (chỉ admin)",
    ),
    (
        "mybot kichhoat <nhóm>",
        "Admin kích hoạt thuê sau khi nhận tiền",
    ),
];

pub const RENT_COMMAND_COUNT: usize = RENT_COMMANDS.len();

/// Text danh sách /mybot — cùng mẫu text của folder music/game:
/// tag / greeting / prompt / heading / 7 lệnh / hint. Dòng JOHNTRAN dưới
/// tag do pipeline reply (`tag_caller_reply`) chèn, không viết tay ở đây.
pub fn mybot_list_text(
    prefix: &str,
    tag: &str,
    greeting: &str,
    prompt: &str,
    website_url: &str,
) -> String {
    let mut lines = vec![
        tag.to_string(),
        greeting.to_string(),
        prompt.to_string(),
        "🤖 DANH SÁCH LỆNH THUÊ BOT CON".to_string(),
        String::new(),
    ];
    for (usage, desc) in RENT_COMMANDS {
        lines.push(format!("➜ {prefix}{usage} — {desc}"));
    }
    lines.push(String::new());
    if !website_url.is_empty() {
        lines.push(format!("🌐 Đăng ký thuê trên web: {website_url}"));
    }
    lines.push(format!(
        "* 💡 Xem chi tiết cách dùng, hãy gõ trực tiếp: {prefix}mybot thue 7, {prefix}mybot giathue, {prefix}mybot thoihan... *"
    ));
    lines.join("\n")
}

/// Spec card folder cho /mybot — cùng mẫu "menu-folder" của folder
/// music/game (render_folder_card): header + số lệnh + avatar phải.
pub fn mybot_list_spec(
    prefix: &str,
    requester_name: &str,
    requester_avatar_url: &str,
    requester_avatar_path: &str,
) -> Value {
    let commands: Vec<Value> = RENT_COMMANDS
        .iter()
        .map(|(usage, _)| {
            serde_json::json!({
                "name": format!("{prefix}{usage}"),
                "usage": format!("{prefix}{usage}"),
            })
        })
        .collect();
    serde_json::json!({
        "type": "menu-folder",
        "slug": "mybot",
        "title": "Thuê Bot Con",
        "subtitle": "Thuê bot con theo ngày — gia hạn dễ dàng",
        "theme": "Aurora Cyber",
        "folderName": "Thuê Bot Con",
        "folderSlug": "mybot",
        "folderIcon": "🤖",
        "folderDescription": "Thuê bot con theo ngày — gia hạn dễ dàng",
        "requesterName": requester_name,
        "requesterAvatarUrl": requester_avatar_url,
        "requesterAvatarPath": requester_avatar_path,
        "botVersion": "1.0.0",
        "count": RENT_COMMAND_COUNT,
        "totalCommands": RENT_COMMAND_COUNT,
        "commands": commands,
        "footer": format!("{} lệnh • Gõ {}menu để quay lại", RENT_COMMAND_COUNT, prefix),
    })
}

pub fn mybot_usage_text(prefix: &str) -> String {
    format!(
        "Dùng: {prefix}mybot thue <1|7|30> | giathue | giathan <số ngày> | thoihan | huethue | dsthue | kichhoat <nhóm>"
    )
}

// ---------------------------------------------------------------------------
// Handler các sub-lệnh thuê.
// ---------------------------------------------------------------------------

/// Kết quả handler thuê — router chuyển thành Reply (riêng SetBotEnabled
/// thì router ghi ThreadData bot_enabled rồi mới trả text, như /bot on).
#[derive(Debug)]
pub enum RentOutcome {
    Text(String),
    Denied,
    SetBotEnabled {
        gid: String,
        enabled: bool,
        text: String,
    },
}

fn parse_package_days(arg: Option<&String>) -> Option<u64> {
    let d: u64 = arg?.trim().parse().ok()?;
    if matches!(d, 1 | 7 | 30) {
        Some(d)
    } else {
        None
    }
}

pub async fn rent_run(
    store: &Store,
    rent_cfg: &RentConfig,
    is_admin: bool,
    is_group: bool,
    thread_id: &str,
    uid_from: &str,
    args: &[String],
    now_ms: u64,
) -> RentOutcome {
    let sub = args
        .first()
        .map(|a| a.trim().to_lowercase())
        .unwrap_or_default();
    let prefix = "/";
    match sub.as_str() {
        "giathue" => RentOutcome::Text(price_table_text(rent_cfg)),
        "dsthue" => {
            if !is_admin {
                return RentOutcome::Denied;
            }
            let recs = list_records(store).await;
            if recs.is_empty() {
                return RentOutcome::Text("📋 Chưa có nhóm nào thuê bot con.".to_string());
            }
            let mut lines = vec!["📋 DANH SÁCH NHÓM ĐANG THUÊ BOT CON".to_string(), String::new()];
            for r in &recs {
                let han = if r.ends_at_ms == 0 {
                    "—".to_string()
                } else {
                    format!("hết hạn {}", format_vn_datetime(r.ends_at_ms))
                };
                lines.push(format!(
                    "• {} — {} — gói {} ngày — {han}",
                    r.group_id,
                    r.status.label_vi(),
                    r.package_days
                ));
            }
            RentOutcome::Text(lines.join("\n"))
        }
        "kichhoat" => {
            if !is_admin {
                return RentOutcome::Denied;
            }
            let gid = args.get(1).map(|s| s.as_str()).unwrap_or(thread_id);
            if gid.is_empty() {
                return RentOutcome::Text("Dùng: /mybot kichhoat <id nhóm>".to_string());
            }
            let Some(mut rec) = load_record(store, gid).await else {
                return RentOutcome::Text(format!(
                    "Nhóm {gid} chưa đăng ký thuê. Nhóm đó gõ /mybot thue <1|7|30> trước."
                ));
            };
            if rec.status == RentStatus::Active {
                return RentOutcome::Text(format!(
                    "Nhóm {gid} đã kích hoạt rồi, còn {}.",
                    format_remaining(rec.remaining_ms(now_ms))
                ));
            }
            if rec.status != RentStatus::Pending {
                return RentOutcome::Text(format!(
                    "Nhóm {gid} đang ở trạng thái «{}», không kích hoạt được. Nhóm đó đăng ký lại bằng /mybot thue <1|7|30>.",
                    rec.status.label_vi()
                ));
            }
            rec.status = RentStatus::Active;
            rec.activated_by = uid_from.to_string();
            rec.starts_at_ms = now_ms;
            rec.ends_at_ms = now_ms + rec.package_days * DAY_MS;
            rec.reminded_1d = false;
            rec.updated_at_ms = now_ms;
            if let Err(e) = save_record(store, &rec).await {
                return RentOutcome::Text(format!("❌ Không lưu được thuê: {e}"));
            }
            RentOutcome::SetBotEnabled {
                gid: gid.to_string(),
                enabled: true,
                text: format!(
                    "✅ Đã kích hoạt thuê bot cho nhóm {gid} — gói {} ngày, hết hạn {}.\nBot đã BẬT trong nhóm này.",
                    rec.package_days,
                    format_vn_datetime(rec.ends_at_ms)
                ),
            }
        }
        "thue" => {
            if !is_group || thread_id.is_empty() {
                return RentOutcome::Text("Lệnh thuê chỉ dùng trong nhóm.".to_string());
            }
            let Some(days) = parse_package_days(args.get(1)) else {
                return RentOutcome::Text(format!(
                    "Dùng: {prefix}mybot thue <1|7|30> (gói 1, 7 hoặc 30 ngày)."
                ));
            };
            if let Some(rec) = load_record(store, thread_id).await {
                if rec.status == RentStatus::Active {
                    return RentOutcome::Text(format!(
                        "Nhóm đang thuê rồi, còn {}. Gia hạn bằng /mybot giathan <số ngày>.",
                        format_remaining(rec.remaining_ms(now_ms))
                    ));
                }
                if rec.status == RentStatus::Pending {
                    return RentOutcome::Text(format!(
                        "Nhóm đã đăng ký gói {} ngày, đang chờ admin kích hoạt.",
                        rec.package_days
                    ));
                }
            }
            let price = rent_cfg.price_for_days(days).unwrap_or(0);
            let rec = RentRecord::new_pending(thread_id, days, uid_from, now_ms);
            if let Err(e) = save_record(store, &rec).await {
                return RentOutcome::Text(format!("❌ Không lưu được yêu cầu thuê: {e}"));
            }
            RentOutcome::Text(format!(
                "📝 Đã ghi yêu cầu thuê bot cho nhóm này — gói {days} ngày, giá {}.\nChờ admin kích hoạt sau khi nhận tiền rồi bot mới bật.",
                fmt_price(price)
            ))
        }
        "giathan" => {
            if !is_group || thread_id.is_empty() {
                return RentOutcome::Text("Lệnh gia hạn chỉ dùng trong nhóm.".to_string());
            }
            let days: u64 = match args.get(1).and_then(|s| s.trim().parse().ok()) {
                Some(d) if d >= 1 && d <= MAX_EXTEND_DAYS => d,
                _ => {
                    return RentOutcome::Text(format!(
                        "Dùng: {prefix}mybot giathan <số ngày> (1–{MAX_EXTEND_DAYS})."
                    ))
                }
            };
            let Some(mut rec) = load_record(store, thread_id).await else {
                return RentOutcome::Text(
                    "Nhóm chưa có thuê nào. Đăng ký trước bằng /mybot thue <1|7|30>.".to_string(),
                );
            };
            match rec.status {
                RentStatus::Active => {
                    rec.ends_at_ms += days * DAY_MS;
                    rec.reminded_1d = false;
                    rec.updated_at_ms = now_ms;
                    if let Err(e) = save_record(store, &rec).await {
                        return RentOutcome::Text(format!("❌ Không lưu được gia hạn: {e}"));
                    }
                    RentOutcome::Text(format!(
                        "✅ Đã gia hạn thêm {days} ngày. Hạn mới: {} (còn {}).",
                        format_vn_datetime(rec.ends_at_ms),
                        format_remaining(rec.remaining_ms(now_ms))
                    ))
                }
                RentStatus::Pending => {
                    rec.package_days += days;
                    rec.updated_at_ms = now_ms;
                    if let Err(e) = save_record(store, &rec).await {
                        return RentOutcome::Text(format!("❌ Không lưu được gia hạn: {e}"));
                    }
                    RentOutcome::Text(format!(
                        "✅ Đã cộng thêm {days} ngày vào gói chờ kích hoạt (giờ gói {} ngày).",
                        rec.package_days
                    ))
                }
                _ => RentOutcome::Text(format!(
                    "Nhóm đang ở trạng thái «{}». Đăng ký lại bằng /mybot thue <1|7|30>.",
                    rec.status.label_vi()
                )),
            }
        }
        "thoihan" => {
            if !is_group || thread_id.is_empty() {
                return RentOutcome::Text("Lệnh này chỉ dùng trong nhóm.".to_string());
            }
            let Some(rec) = load_record(store, thread_id).await else {
                return RentOutcome::Text(
                    "Nhóm chưa thuê bot con. Xem gói bằng /mybot giathue rồi đăng ký /mybot thue <1|7|30>.".to_string(),
                );
            };
            match rec.status {
                RentStatus::Active => RentOutcome::Text(format!(
                    "⏳ Thuê bot của nhóm: còn {}.\nGói {} ngày — hết hạn {}.",
                    format_remaining(rec.remaining_ms(now_ms)),
                    rec.package_days,
                    format_vn_datetime(rec.ends_at_ms)
                )),
                RentStatus::Pending => RentOutcome::Text(format!(
                    "📝 Nhóm đã đăng ký gói {} ngày, đang chờ admin kích hoạt.",
                    rec.package_days
                )),
                _ => RentOutcome::Text(format!(
                    "Thuê bot của nhóm đang ở trạng thái «{}». Đăng ký lại bằng /mybot thue <1|7|30>.",
                    rec.status.label_vi()
                )),
            }
        }
        "huethue" => {
            if !is_group || thread_id.is_empty() {
                return RentOutcome::Text("Lệnh hủy thuê chỉ dùng trong nhóm.".to_string());
            }
            let Some(mut rec) = load_record(store, thread_id).await else {
                return RentOutcome::Text("Nhóm chưa thuê bot con nên không có gì để hủy.".to_string());
            };
            if !matches!(rec.status, RentStatus::Active | RentStatus::Pending) {
                return RentOutcome::Text(format!(
                    "Thuê bot của nhóm đang ở trạng thái «{}», không hủy được.",
                    rec.status.label_vi()
                ));
            }
            rec.status = RentStatus::Cancelled;
            rec.updated_at_ms = now_ms;
            if let Err(e) = save_record(store, &rec).await {
                return RentOutcome::Text(format!("❌ Không lưu được hủy thuê: {e}"));
            }
            RentOutcome::SetBotEnabled {
                gid: thread_id.to_string(),
                enabled: false,
                text: "🛑 Đã hủy thuê bot cho nhóm này. Bot đã TẮT trong nhóm (không hoàn tiền)."
                    .to_string(),
            }
        }
        _ => RentOutcome::Text(mybot_usage_text(prefix)),
    }
}

pub fn price_table_text(rent_cfg: &RentConfig) -> String {
    let url_line = if rent_cfg.website_url.is_empty() {
        String::new()
    } else {
        format!("\n🌐 Đăng ký trên web: {}", rent_cfg.website_url)
    };
    format!(
        "💰 BẢNG GIÁ THUÊ BOT CON\n\n• 1 ngày: {}\n• 7 ngày: {}\n• 30 ngày: {}\n\nĐăng ký: /mybot thue <1|7|30> rồi chờ admin kích hoạt sau khi nhận tiền.{url_line}",
        fmt_price(rent_cfg.price_1d),
        fmt_price(rent_cfg.price_7d),
        fmt_price(rent_cfg.price_30d),
    )
}

#[cfg(test)]
mod tests;
