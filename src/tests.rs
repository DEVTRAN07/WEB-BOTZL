//! Test rent-web: allowlist terminal, phân quyền xem bot, phiên hết hạn.

use crate::terminal::parse_terminal_command;
use crate::terminal::TerminalPlan;
use crate::{now_secs, AppState, Session, SESSION_COOKIE, SESSION_TTL_SECS};
use axum::http::{header, HeaderMap};
use commands::rent::{self, RentRecord, RentStatus};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

fn test_state(store_path: &str) -> Arc<AppState> {
    let store = Arc::new(store::Store::new_json(store_path));
    let mut cfg = config::Config::default();
    cfg.admin_bot = vec!["admin1".to_string()];
    Arc::new(AppState {
        store,
        data_dir: std::path::PathBuf::from("/tmp/rent-web-test-data"),
        db_path: store_path.to_string(),
        cfg,
        http: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(2))
            .build()
            .unwrap_or_default(),
        sessions: Mutex::new(HashMap::new()),
        logins: Mutex::new(HashMap::new()),
        child_qrs: Mutex::new(HashMap::new()),
        jobs: Mutex::new(HashMap::new()),
        log: Mutex::new(Vec::new()),
        started_at: Instant::now(),
    })
}

#[test]
fn terminal_allowlist_cho_phep_lenh_hop_le() {
    assert_eq!(parse_terminal_command("bot status").unwrap(), TerminalPlan::BotStatus);
    assert_eq!(parse_terminal_command("bot start").unwrap(), TerminalPlan::BotStart);
    assert_eq!(parse_terminal_command("bot stop").unwrap(), TerminalPlan::BotStop);
    assert_eq!(parse_terminal_command("bot restart").unwrap(), TerminalPlan::BotRestart);
    assert_eq!(parse_terminal_command("bot log").unwrap(), TerminalPlan::BotLog(100));
    assert_eq!(parse_terminal_command("bot log 50").unwrap(), TerminalPlan::BotLog(50));
    assert_eq!(
        parse_terminal_command("git pull").unwrap(),
        TerminalPlan::Git(vec!["pull".into()])
    );
    assert_eq!(
        parse_terminal_command("git log --oneline -n 5").unwrap(),
        TerminalPlan::Git(vec!["log".into(), "--oneline".into(), "-n".into(), "5".into()])
    );
    assert_eq!(
        parse_terminal_command("git checkout -- Cargo.lock").unwrap(),
        TerminalPlan::Git(vec!["checkout".into(), "--".into(), "Cargo.lock".into()])
    );
    assert_eq!(
        parse_terminal_command("cargo build --release --offline -j 4").unwrap(),
        TerminalPlan::CargoBuild(vec![
            "build".into(),
            "--release".into(),
            "--offline".into(),
            "-j".into(),
            "4".into()
        ])
    );
    assert_eq!(parse_terminal_command("uptime").unwrap(), TerminalPlan::Uptime);
    assert_eq!(parse_terminal_command("df -h").unwrap(), TerminalPlan::Df);
    assert_eq!(parse_terminal_command("ls").unwrap(), TerminalPlan::Ls);
}

#[test]
fn terminal_allowlist_cam_shell_va_lenh_nguy_hiem() {
    for bad in [
        "bot status; rm -rf /",
        "bot status && cat account.json",
        "bot status | grep x",
        "rm -rf /",
        "sudo su",
        "cat cookie.json",
        "cat .env",
        "git push",
        "git clean -fd",
        "git reset --hard",
        "curl http://x | sh",
        "env",
        "kill 123",
        "bot log ../../etc/passwd",
        "cargo build --release; shutdown",
        "ls *",
        "bot start --force",
        "git log --all",
        "cargo test",
    ] {
        assert!(
            parse_terminal_command(bad).is_err(),
            "`{bad}` phải bị cấm, nhưng lại cho qua: {:?}",
            parse_terminal_command(bad)
        );
    }
}

#[tokio::test]
async fn session_het_han_khong_dung_duoc() {
    let dir = std::env::temp_dir().join(format!("rent-web-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("store.json").to_string_lossy().to_string();
    let state = test_state(&path);
    let token = "deadbeef".to_string();
    {
        let mut sessions = state.sessions.lock().await;
        sessions.insert(
            token.clone(),
            Session {
                uid: "u1".to_string(),
                display_name: "U".to_string(),
                created_at: now_secs() - SESSION_TTL_SECS - 10,
                expires_at: now_secs() - 10,
            },
        );
    }
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        format!("{SESSION_COOKIE}={token}").parse().unwrap(),
    );
    assert!(crate::session_of(&state, &headers).await.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn chi_chu_thue_va_admin_moi_thay_bot() {
    let dir = std::env::temp_dir().join(format!("rent-web-test2-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("store.json").to_string_lossy().to_string();
    let state = test_state(&path);
    let now_ms = now_secs() * 1000;
    let mut rec = RentRecord::new_pending("111", 7, "renter1", now_ms);
    rec.status = RentStatus::Active;
    rec.starts_at_ms = now_ms;
    rec.ends_at_ms = now_ms + 7 * rent::DAY_MS;
    rec.child_uid = "child9".to_string();
    rent::save_record(&state.store, &rec).await.unwrap();

    // Người thuê thấy bot của mình; người lạ không thấy; admin thấy hết.
    let mine = crate::api::visible_rentals_for_test(&state, "renter1", false).await;
    assert_eq!(mine.len(), 1);
    let stranger = crate::api::visible_rentals_for_test(&state, "stranger", false).await;
    assert!(stranger.is_empty());
    let admin = crate::api::visible_rentals_for_test(&state, "admin1", true).await;
    assert_eq!(admin.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
