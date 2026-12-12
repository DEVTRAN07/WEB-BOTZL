//! Test thuê bot con (/mybot) — logic thuần + handler với Store tạm.

use super::*;
use config::RentConfig;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tmp_store() -> Store {
    let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("rent-test-{n}-{}.json", std::process::id()));
    Store::new_json(&path.to_string_lossy())
}

fn cfg() -> RentConfig {
    RentConfig {
        price_1d: 10_000,
        price_7d: 50_000,
        price_30d: 150_000,
        website_url: "https://thue.example.com".to_string(),
        website_port: 8080,
        ..RentConfig::default()
    }
}

const NOW: u64 = 1_797_000_000_000; // ~11/12/2026 21:40 +07

fn is_text(out: &RentOutcome, needle: &str) -> bool {
    match out {
        RentOutcome::Text(t) => t.contains(needle),
        _ => false,
    }
}

#[test]
fn format_vn_datetime_biet_dung() {
    // 2026-12-11 21:43 +07 = 2026-12-11 14:43 UTC.
    let ms = 1_797_000_180_000u64;
    assert_eq!(format_vn_datetime(ms), "11/12/2026 21:43");
    assert_eq!(format_vn_datetime(0), "—");
    // Đầu năm: 2026-01-01 00:00 +07 = 2025-12-31 17:00 UTC.
    assert_eq!(format_vn_datetime(1_767_200_400_000), "01/01/2026 00:00");
}

#[test]
fn format_remaining_biet_dung() {
    assert_eq!(format_remaining(3 * DAY_MS as i64 + 5 * 3_600_000), "3 ngày 5 giờ");
    assert_eq!(format_remaining(2 * DAY_MS as i64), "2 ngày");
    assert_eq!(format_remaining(5 * 3_600_000 + 20 * 60_000), "5 giờ 20 phút");
    assert_eq!(format_remaining(45 * 60_000), "45 phút");
    assert_eq!(format_remaining(0), "đã hết hạn");
    assert_eq!(format_remaining(-1000), "đã hết hạn");
}

#[test]
fn fmt_price_biet_dung() {
    assert_eq!(fmt_price(0), "Chưa đặt giá");
    assert_eq!(fmt_price(10_000), "10.000đ");
    assert_eq!(fmt_price(150_000), "150.000đ");
    assert_eq!(fmt_price(1_000_000), "1.000.000đ");
}

#[test]
fn mybot_list_du_7_lenh() {
    assert_eq!(RENT_COMMAND_COUNT, 7);
    let text = mybot_list_text("/", "@Quang", "Chào Quang!", "Bạn cần gì?", "https://thue.example.com");
    for (usage, _) in RENT_COMMANDS {
        assert!(text.contains(usage), "thiếu lệnh {usage} trong text /mybot");
    }
    assert!(text.contains("@Quang"));
    assert!(text.contains("https://thue.example.com"));
    let spec = mybot_list_spec("/", "Quang", "", "");
    assert_eq!(spec["type"], "menu-folder");
    assert_eq!(spec["slug"], "mybot");
    assert_eq!(spec["count"], 7);
    assert_eq!(spec["commands"].as_array().unwrap().len(), 7);
}

#[test]
fn price_table_hien_dung_gia() {
    let t = price_table_text(&cfg());
    assert!(t.contains("10.000đ"));
    assert!(t.contains("50.000đ"));
    assert!(t.contains("150.000đ"));
    assert!(t.contains("https://thue.example.com"));
    let t0 = price_table_text(&RentConfig::default());
    assert!(t0.contains("Chưa đặt giá"));
}

#[tokio::test]
async fn thue_tao_pending_dung_goi_va_gia() {
    let store = tmp_store();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["thue".into(), "7".into()], NOW).await;
    assert!(is_text(&out, "gói 7 ngày"), "thue 7 phải ghi gói 7 ngày: {out:?}");
    assert!(is_text(&out, "50.000đ"));
    let rec = load_record(&store, "111").await.unwrap();
    assert_eq!(rec.status, RentStatus::Pending);
    assert_eq!(rec.package_days, 7);
    assert_eq!(rec.requested_by, "u1");
}

#[tokio::test]
async fn thue_sai_goi_bao_usage() {
    let store = tmp_store();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["thue".into(), "14".into()], NOW).await;
    assert!(is_text(&out, "mybot thue <1|7|30>"));
    assert!(load_record(&store, "111").await.is_none());
}

#[tokio::test]
async fn thue_khi_dang_active_bao_con_han() {
    let store = tmp_store();
    let mut rec = RentRecord::new_pending("111", 7, "u1", NOW);
    rec.status = RentStatus::Active;
    rec.starts_at_ms = NOW;
    rec.ends_at_ms = NOW + 7 * DAY_MS;
    save_record(&store, &rec).await.unwrap();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["thue".into(), "30".into()], NOW).await;
    assert!(is_text(&out, "đang thuê rồi"));
    assert!(is_text(&out, "7 ngày"));
}

#[tokio::test]
async fn kichhoat_chi_admin_va_bat_bot() {
    let store = tmp_store();
    rent_run(&store, &cfg(), false, true, "111", "u1", &["thue".into(), "7".into()], NOW).await;
    // Người thường kichhoat → Denied.
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["kichhoat".into()], NOW).await;
    assert!(matches!(out, RentOutcome::Denied));
    // Admin kichhoat → Active + SetBotEnabled true, hạn đúng 7 ngày.
    let out = rent_run(&store, &cfg(), true, true, "111", "admin1", &["kichhoat".into()], NOW).await;
    match out {
        RentOutcome::SetBotEnabled { gid, enabled, text } => {
            assert_eq!(gid, "111");
            assert!(enabled);
            assert!(text.contains("Đã kích hoạt"));
        }
        _ => panic!("kichhoat admin phải trả SetBotEnabled, got {out:?}"),
    }
    let rec = load_record(&store, "111").await.unwrap();
    assert_eq!(rec.status, RentStatus::Active);
    assert_eq!(rec.ends_at_ms, NOW + 7 * DAY_MS);
    assert_eq!(rec.activated_by, "admin1");
    // Kích hoạt lại → báo đã kích hoạt.
    let out = rent_run(&store, &cfg(), true, true, "111", "admin1", &["kichhoat".into()], NOW).await;
    assert!(is_text(&out, "đã kích hoạt rồi"));
}

#[tokio::test]
async fn kichhoat_nhom_chua_dang_ky_bao_loi() {
    let store = tmp_store();
    let out = rent_run(&store, &cfg(), true, true, "111", "admin1", &["kichhoat".into()], NOW).await;
    assert!(is_text(&out, "chưa đăng ký thuê"));
}

#[tokio::test]
async fn giathan_cong_don_vao_han_dang_co() {
    let store = tmp_store();
    let mut rec = RentRecord::new_pending("111", 7, "u1", NOW);
    rec.status = RentStatus::Active;
    rec.starts_at_ms = NOW;
    rec.ends_at_ms = NOW + 7 * DAY_MS;
    save_record(&store, &rec).await.unwrap();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["giathan".into(), "30".into()], NOW).await;
    assert!(is_text(&out, "gia hạn thêm 30 ngày"));
    let rec = load_record(&store, "111").await.unwrap();
    assert_eq!(rec.ends_at_ms, NOW + 37 * DAY_MS);
    // Gia hạn quá 365 ngày → báo usage.
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["giathan".into(), "400".into()], NOW).await;
    assert!(is_text(&out, "1–365"));
}

#[tokio::test]
async fn thoihan_hien_dung_so_ngay_con_lai() {
    let store = tmp_store();
    let mut rec = RentRecord::new_pending("111", 30, "u1", NOW);
    rec.status = RentStatus::Active;
    rec.starts_at_ms = NOW;
    rec.ends_at_ms = NOW + 30 * DAY_MS;
    save_record(&store, &rec).await.unwrap();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["thoihan".into()], NOW + 3 * DAY_MS).await;
    assert!(is_text(&out, "27 ngày"));
    // Chưa thuê → báo chưa thuê.
    let out = rent_run(&store, &cfg(), false, true, "999", "u1", &["thoihan".into()], NOW).await;
    assert!(is_text(&out, "chưa thuê"));
}

#[tokio::test]
async fn huethue_huy_va_tat_bot() {
    let store = tmp_store();
    let mut rec = RentRecord::new_pending("111", 7, "u1", NOW);
    rec.status = RentStatus::Active;
    rec.starts_at_ms = NOW;
    rec.ends_at_ms = NOW + 7 * DAY_MS;
    save_record(&store, &rec).await.unwrap();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["huethue".into()], NOW).await;
    match out {
        RentOutcome::SetBotEnabled { enabled, .. } => assert!(!enabled),
        _ => panic!("huethue phải trả SetBotEnabled false, got {out:?}"),
    }
    let rec = load_record(&store, "111").await.unwrap();
    assert_eq!(rec.status, RentStatus::Cancelled);
}

#[tokio::test]
async fn dsthue_chi_admin_va_list_du() {
    let store = tmp_store();
    let out = rent_run(&store, &cfg(), false, true, "111", "u1", &["dsthue".into()], NOW).await;
    assert!(matches!(out, RentOutcome::Denied));
    rent_run(&store, &cfg(), false, true, "111", "u1", &["thue".into(), "7".into()], NOW).await;
    rent_run(&store, &cfg(), false, true, "222", "u2", &["thue".into(), "30".into()], NOW).await;
    let out = rent_run(&store, &cfg(), true, true, "111", "admin1", &["dsthue".into()], NOW).await;
    assert!(is_text(&out, "111"));
    assert!(is_text(&out, "222"));
    assert!(is_text(&out, "Chờ kích hoạt"));
}
