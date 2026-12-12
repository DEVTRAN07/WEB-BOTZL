//! Terminal web — admin chạy lệnh từ xa trên MÁY HOST WEBSITE.
//!
//! Lệnh chạy TRÊN MÁY ĐANG CHẠY rent-web (không phải máy của người gõ).
//! Muốn điều khiển bot trên Mac thì website phải chạy trên chính máy Mac
//! đó (hoặc máy host website phải là máy chạy bot). `[rent] bot_dir`
//! trỏ tới checkout JOHNTRAN-RS.
//!
//! AN TOÀN:
//! - Chỉ admin (session uid trong config `admin_bot`) — tài khoản chưa
//!   thuê / không phải admin không vào được (403).
//! - KHÔNG shell: lệnh được tách argv rồi đối chiếu allowlist, không có
//!   `;`, `&&`, `|`, backtick, `$(...)`, redirect. Mọi thứ ngoài allowlist
//!   đều bị từ chối kèm lý do.
//! - CẤM: rm, sudo, su, chmod/chown, dd, mkfs, shutdown/reboot, kill
//!   trực tiếp, curl/wget, git push/clean/reset, cat/env, mọi đường dẫn
//!   nhắc tới account.json / cookie.json / .env (không bao giờ đọc/in
//!   secret qua terminal).
//! - Lệnh chạy nền (job): POST tạo job → GET poll kết quả. Timeout theo
//!   `[rent] terminal_timeout_secs` (mặc định 600s), quá thì kill.

use crate::{
    err_json, is_admin, now_secs, push_log, random_token, session_of, AppState, JobStatus,
    TerminalJob,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TerminalPlan {
    BotStatus,
    BotStart,
    BotStop,
    BotRestart,
    BotLog(usize),
    BotPs,
    Git(Vec<String>),
    CargoBuild(Vec<String>),
    Uptime,
    Df,
    Pwd,
    Ls,
}

const FORBIDDEN_TOKENS: &[&str] = &[
    "rm", "sudo", "su", "chmod", "chown", "dd", "mkfs", "shutdown", "reboot", "halt", "poweroff",
    "kill", "pkill", "killall", "curl", "wget", "ssh", "scp", "ftp", "telnet", "nc", "ncat",
    "cat", "env", "printenv", "history", "python", "python3", "node", "sh", "bash", "zsh",
    "perl", "ruby", "php", "git", // git chỉ cho phép dạng cụ thể (xem dưới)
];

/// Tách lệnh thành argv (hỗ trợ "..." gom 1 arg). Từ chối ký tự shell.
fn tokenize(input: &str) -> Result<Vec<String>, String> {
    if input.trim().is_empty() {
        return Err("lệnh trống".to_string());
    }
    if input.contains([';', '&', '|', '`', '$', '(', ')', '>', '<', '\n', '\r', '*', '?', '~', '\\'])
    {
        return Err("cấm ký tự shell ( ; & | ` $ ( ) > < * ? ~ \\ ) — gõ lệnh đơn, không nối lệnh".to_string());
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if in_quotes {
        return Err("dấu ngoặc kép không đóng".to_string());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        return Err("lệnh trống".to_string());
    }
    Ok(out)
}

/// Đối chiếu allowlist. Trả plan thực thi hoặc lý do từ chối.
pub(crate) fn parse_terminal_command(input: &str) -> Result<TerminalPlan, String> {
    let argv = tokenize(input)?;
    // Cấm mọi đường dẫn secret + leo thư mục.
    for a in &argv {
        let low = a.to_lowercase();
        if low.contains("account.json") || low.contains("cookie.json") || low.contains(".env") {
            return Err("cấm đọc/in account.json, cookie.json, .env qua terminal".to_string());
        }
        if a.contains("..") {
            return Err("cấm leo thư mục (..)".to_string());
        }
    }
    let head = argv[0].as_str();
    if FORBIDDEN_TOKENS.contains(&head) && head != "git" {
        return Err(format!("lệnh `{head}` bị cấm trên terminal web"));
    }
    match head {
        "bot" => match argv.get(1).map(|s| s.as_str()) {
            Some("status") if argv.len() == 2 => Ok(TerminalPlan::BotStatus),
            Some("start") if argv.len() == 2 => Ok(TerminalPlan::BotStart),
            Some("stop") if argv.len() == 2 => Ok(TerminalPlan::BotStop),
            Some("restart") if argv.len() == 2 => Ok(TerminalPlan::BotRestart),
            Some("ps") if argv.len() == 2 => Ok(TerminalPlan::BotPs),
            Some("log") => {
                let n: usize = match argv.get(2) {
                    Some(v) => v
                        .parse()
                        .map_err(|_| "bot log [số dòng] — số dòng phải là số".to_string())?,
                    None => 100,
                };
                if n == 0 || n > 1000 {
                    return Err("bot log: số dòng 1–1000".to_string());
                }
                Ok(TerminalPlan::BotLog(n))
            }
            _ => Err("bot chỉ có: status | start | stop | restart | ps | log [số dòng]".to_string()),
        },
        "git" => {
            // Chỉ: pull | log --oneline [-n N] | status --short | rev-parse HEAD | checkout -- Cargo.lock
            match argv.get(1).map(|s| s.as_str()) {
                Some("pull") if argv.len() == 2 => Ok(TerminalPlan::Git(vec!["pull".into()])),
                Some("status") if argv.len() == 3 && argv[2] == "--short" => {
                    Ok(TerminalPlan::Git(vec!["status".into(), "--short".into()]))
                }
                Some("rev-parse") if argv.len() == 3 && argv[2] == "HEAD" => {
                    Ok(TerminalPlan::Git(vec!["rev-parse".into(), "HEAD".into()]))
                }
                Some("checkout") if argv.len() == 4 && argv[2] == "--" && argv[3] == "Cargo.lock" => {
                    Ok(TerminalPlan::Git(vec![
                        "checkout".into(),
                        "--".into(),
                        "Cargo.lock".into(),
                    ]))
                }
                Some("log") => {
                    let mut args = vec!["log".to_string(), "--oneline".to_string()];
                    let mut i = 2;
                    while i < argv.len() {
                        if argv[i] == "--oneline" {
                            i += 1;
                        } else if argv[i] == "-n" && i + 1 < argv.len() {
                            let n: usize = argv[i + 1]
                                .parse()
                                .map_err(|_| "git log -n <số> — số phải là số".to_string())?;
                            if n == 0 || n > 50 {
                                return Err("git log -n: 1–50".to_string());
                            }
                            args.push("-n".to_string());
                            args.push(argv[i + 1].clone());
                            i += 2;
                        } else {
                            return Err("git log chỉ cho: git log --oneline [-n N]".to_string());
                        }
                    }
                    Ok(TerminalPlan::Git(args))
                }
                _ => Err("git chỉ cho: pull | log --oneline [-n N] | status --short | rev-parse HEAD | checkout -- Cargo.lock".to_string()),
            }
        }
        "cargo" => {
            // Chỉ: cargo build --release [--offline] [-j N]
            if argv.get(1).map(|s| s.as_str()) != Some("build") {
                return Err("cargo chỉ cho: cargo build --release [--offline] [-j N]".to_string());
            }
            let mut args = vec!["build".to_string(), "--release".to_string()];
            let mut i = 2;
            while i < argv.len() {
                match argv[i].as_str() {
                    "--release" => i += 1,
                    "--offline" => {
                        args.push("--offline".to_string());
                        i += 1;
                    }
                    "-j" if i + 1 < argv.len() => {
                        let n: usize = argv[i + 1]
                            .parse()
                            .map_err(|_| "cargo build -j <số> — số phải là số".to_string())?;
                        if n == 0 || n > 16 {
                            return Err("cargo build -j: 1–16".to_string());
                        }
                        args.push("-j".to_string());
                        args.push(argv[i + 1].clone());
                        i += 2;
                    }
                    other => return Err(format!("cargo build: tham số `{other}` không cho phép")),
                }
            }
            Ok(TerminalPlan::CargoBuild(args))
        }
        "uptime" if argv.len() == 1 => Ok(TerminalPlan::Uptime),
        "df" if argv.len() == 2 && argv[1] == "-h" => Ok(TerminalPlan::Df),
        "pwd" if argv.len() == 1 => Ok(TerminalPlan::Pwd),
        "ls" if argv.len() == 1 || (argv.len() == 2 && argv[1] == "-la") => Ok(TerminalPlan::Ls),
        _ => Err(format!(
            "lệnh `{head}` không có trong allowlist. Được phép: bot status|start|stop|restart|ps|log, git pull|log|status|rev-parse|checkout -- Cargo.lock, cargo build --release, uptime, df -h, pwd, ls"
        )),
    }
}

fn pid_file(state: &AppState) -> String {
    format!("{}/rent-web-bot.pid", state.data_dir.display())
}

fn bot_bin_name(state: &AppState) -> String {
    std::path::Path::new(&state.cfg.rent.bot_bin_resolved())
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "john-tran".to_string())
}

async fn run_capture(cmd: &str, args: &[String], cwd: &str) -> (i32, String) {
    let out = tokio::process::Command::new(cmd)
        .args(args)
        .current_dir(cwd)
        .output()
        .await;
    match out {
        Ok(o) => {
            let code = o.status.code().unwrap_or(-1);
            let mut text = String::from_utf8_lossy(&o.stdout).to_string();
            let err = String::from_utf8_lossy(&o.stderr);
            if !err.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&err);
            }
            (code, truncate_output(text))
        }
        Err(e) => (-1, format!("không chạy được {cmd}: {e}")),
    }
}

fn truncate_output(s: String) -> String {
    const MAX: usize = 128 * 1024;
    if s.len() <= MAX {
        return s;
    }
    let mut t = s[s.len() - MAX..].to_string();
    t.insert_str(0, "[...đã cắt đầu output, chỉ giữ 128KB cuối...]\n");
    t
}

async fn bot_is_running(state: &AppState) -> Option<String> {
    // Đọc pid file trước, kill -0 kiểm tra còn sống không.
    if let Ok(pid) = std::fs::read_to_string(pid_file(state)) {
        let pid = pid.trim().to_string();
        if !pid.is_empty() {
            let ok = tokio::process::Command::new("kill")
                .arg("-0")
                .arg(&pid)
                .output()
                .await
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                return Some(pid);
            }
        }
    }
    // Fallback: pgrep theo tên binary.
    let name = bot_bin_name(state);
    let out = tokio::process::Command::new("pgrep")
        .arg("-f")
        .arg(&name)
        .output()
        .await
        .ok()?;
    if out.status.success() {
        let pids = String::from_utf8_lossy(&out.stdout);
        pids.lines().next().map(|s| s.trim().to_string())
    } else {
        None
    }
}

async fn bot_start_inner(state: &AppState) -> (i32, String) {
    let bot_dir = state.cfg.rent.bot_dir_resolved();
    let bot_bin = state.cfg.rent.bot_bin_resolved();
    let bot_log = state.cfg.rent.bot_log_resolved();
    if let Some(pid) = bot_is_running(state).await {
        return (0, format!("bot đã chạy rồi (pid {pid}) — không start thêm"));
    }
    // Spawn tách khỏi rent-web, stdout/stderr nối vào file log.
    let log_file = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&bot_log)
    {
        Ok(f) => f,
        Err(e) => return (-1, format!("không mở được file log {bot_log}: {e}")),
    };
    let log_file2 = match log_file.try_clone() {
        Ok(f) => f,
        Err(e) => return (-1, format!("không clone được file log: {e}")),
    };
    match std::process::Command::new(&bot_bin)
        .current_dir(&bot_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log_file))
        .stderr(std::process::Stdio::from(log_file2))
        .spawn()
    {
        Ok(child) => {
            let pid = child.id();
            let _ = std::fs::write(pid_file(state), pid.to_string());
            (
                0,
                format!("đã start bot (pid {pid})\nbinary: {bot_bin}\nlog: {bot_log}"),
            )
        }
        Err(e) => (-1, format!("không start được bot ({bot_bin}): {e}")),
    }
}

async fn bot_stop_inner(state: &AppState) -> (i32, String) {
    let bot_dir = state.cfg.rent.bot_dir_resolved();
    let mut out = String::new();
    if let Some(pid) = bot_is_running(state).await {
        let r = run_capture("kill", &["-TERM".to_string(), pid.clone()], &bot_dir).await;
        out.push_str(&format!("đã gửi SIGTERM tới pid {pid} (exit {})\n", r.0));
        // Đợi tối đa 5s rồi kiểm tra lại.
        for _ in 0..10 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            if bot_is_running(state).await.is_none() {
                break;
            }
        }
        if bot_is_running(state).await.is_some() {
            let r2 = run_capture("kill", &["-KILL".to_string(), pid.clone()], &bot_dir).await;
            out.push_str(&format!("vẫn chạy sau 5s → SIGKILL (exit {})\n", r2.0));
        }
        let _ = std::fs::remove_file(pid_file(state));
        out.push_str("bot đã dừng");
        (0, out)
    } else {
        (0, "bot vốn đang dừng rồi".to_string())
    }
}

async fn execute_plan(state: Arc<AppState>, plan: TerminalPlan) -> (i32, String) {
    let bot_dir = state.cfg.rent.bot_dir_resolved();
    let bot_bin = state.cfg.rent.bot_bin_resolved();
    let bot_log = state.cfg.rent.bot_log_resolved();
    match plan {
        TerminalPlan::BotStatus => match bot_is_running(&state).await {
            Some(pid) => (0, format!("bot đang CHẠY (pid {pid})\nbinary: {bot_bin}\nlog: {bot_log}")),
            None => (0, format!("bot đang DỪNG\nbinary: {bot_bin}\nlog: {bot_log}")),
        },
        TerminalPlan::BotPs => {
            let name = bot_bin_name(&state);
            run_capture("pgrep", &["-af".to_string(), name], &bot_dir).await
        }
        TerminalPlan::BotStart => bot_start_inner(&state).await,
        TerminalPlan::BotStop => bot_stop_inner(&state).await,
        TerminalPlan::BotRestart => {
            let (c1, o1) = bot_stop_inner(&state).await;
            if c1 != 0 {
                return (c1, format!("stop lỗi, không restart:\n{o1}"));
            }
            let (c2, o2) = bot_start_inner(&state).await;
            (c2, format!("{o1}\n---\n{o2}"))
        }
        TerminalPlan::BotLog(n) => match std::fs::read_to_string(&bot_log) {
            Ok(content) => {
                let lines: Vec<&str> = content.lines().collect();
                let start = lines.len().saturating_sub(n);
                (0, lines[start..].join("\n"))
            }
            Err(e) => (-1, format!("không đọc được log {bot_log}: {e}")),
        },
        TerminalPlan::Git(args) => run_capture("git", &args, &bot_dir).await,
        TerminalPlan::CargoBuild(args) => run_capture("cargo", &args, &bot_dir).await,
        TerminalPlan::Uptime => run_capture("uptime", &[], &bot_dir).await,
        TerminalPlan::Df => run_capture("df", &["-h".to_string()], &bot_dir).await,
        TerminalPlan::Pwd => (0, bot_dir),
        TerminalPlan::Ls => run_capture("ls", &["-la".to_string()], &bot_dir).await,
    }
}

#[derive(Deserialize)]
pub(crate) struct TerminalRunBody {
    pub command: String,
}

pub(crate) async fn terminal_run(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<TerminalRunBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let s = session_of(&state, &headers)
        .await
        .ok_or_else(|| err_json(StatusCode::UNAUTHORIZED, "chưa đăng nhập"))?;
    if !is_admin(&state, &s.uid) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "terminal web chỉ admin dùng được",
        ));
    }
    let plan = parse_terminal_command(&body.command)
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, &e))?;
    let job_id = random_token();
    {
        let mut jobs = state.jobs.lock().await;
        if jobs.len() > 20 {
            // Dọn job cũ đã xong để không phình RAM.
            jobs.retain(|_, j| j.status == JobStatus::Running);
        }
        jobs.insert(
            job_id.clone(),
            TerminalJob {
                command: body.command.clone(),
                status: JobStatus::Running,
                exit_code: None,
                output: String::new(),
                started_at: now_secs(),
            },
        );
    }
    push_log(&state, &format!("[rent-web] terminal: admin {} chạy `{}`", s.uid, body.command)).await;
    let st = state.clone();
    let jid = job_id.clone();
    let timeout_secs = state.cfg.rent.terminal_timeout_secs.max(10);
    tokio::spawn(async move {
        let run = execute_plan(st.clone(), plan);
        let res = tokio::time::timeout(
            std::time::Duration::from_secs(timeout_secs),
            run,
        )
        .await;
        let (code, output) = match res {
            Ok((c, o)) => (c, o),
            Err(_) => (-1, format!("hết timeout {timeout_secs}s — đã kill lệnh")),
        };
        let mut jobs = st.jobs.lock().await;
        if let Some(job) = jobs.get_mut(&jid) {
            job.status = if code == 0 { JobStatus::Done } else { JobStatus::Failed };
            job.exit_code = Some(code);
            job.output = output;
        }
    });
    Ok((
        StatusCode::OK,
        Json(json!({ "ok": true, "job_id": job_id })),
    ))
}

pub(crate) async fn terminal_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let s = session_of(&state, &headers)
        .await
        .ok_or_else(|| err_json(StatusCode::UNAUTHORIZED, "chưa đăng nhập"))?;
    if !is_admin(&state, &s.uid) {
        return Err(err_json(
            StatusCode::FORBIDDEN,
            "terminal web chỉ admin dùng được",
        ));
    }
    let jobs = state.jobs.lock().await;
    match jobs.get(&id) {
        Some(j) => Ok((
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "job_id": id,
                "command": j.command,
                "status": match j.status { JobStatus::Running => "running", JobStatus::Done => "done", JobStatus::Failed => "failed" },
                "exit_code": j.exit_code,
                "output": j.output,
                "started_at": j.started_at,
            })),
        )),
        None => Err(err_json(StatusCode::NOT_FOUND, "job không tồn tại")),
    }
}
