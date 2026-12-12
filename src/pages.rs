//! Các trang HTML của website (server-rendered, không cần build frontend).
//!
//! - `/` — trang thuê (gói, bảng giá, đăng ký thuê, đăng nhập QR).
//! - `/login` — đăng nhập bằng QR Zalo.
//! - `/bots/:child_uid` — panel riêng từng bot, đủ 7 mục như panel hiện
//!   tại (Tổng quan, Zalo Chat, Quản lý nhóm, Danh mục lệnh, Quản lý API,
//!   Hồ sơ & dữ liệu, Giám sát hệ thống).
//! - `/admin` — tất cả thuê + terminal web (chỉ admin).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse},
};
use std::sync::Arc;

use crate::{session_of, AppState};

const SHELL_CSS: &str = r#"
* { box-sizing: border-box; }
body { margin: 0; font-family: -apple-system, "Segoe UI", Roboto, sans-serif; background: #0a0f1a; color: #e6edf3; }
a { color: #62dcff; }
header { padding: 16px 20px; border-bottom: 1px solid #1c2a3a; display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
header h1 { font-size: 20px; margin: 0; }
header .tag { color: #8fa3b8; font-size: 13px; }
main { max-width: 1080px; margin: 0 auto; padding: 20px; }
.card { background: #101c2e; border: 1px solid #1c2a3a; border-radius: 12px; padding: 16px; margin-bottom: 16px; }
.card h2 { margin: 0 0 8px; font-size: 17px; }
.card h3 { margin: 12px 0 6px; font-size: 15px; }
.muted { color: #8fa3b8; font-size: 13px; }
table { width: 100%; border-collapse: collapse; font-size: 14px; }
td, th { border-bottom: 1px solid #1c2a3a; padding: 8px 6px; text-align: left; }
button, input, select { font: inherit; padding: 8px 12px; border-radius: 8px; border: 1px solid #2a3a4d; background: #0d1622; color: #e6edf3; }
button { cursor: pointer; background: #123; }
button.primary { background: #0a4a66; border-color: #62dcff; }
button:disabled { opacity: .5; cursor: default; }
.tabs { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 16px; }
.tabs button.active { background: #0a4a66; border-color: #62dcff; }
pre { background: #060a11; border: 1px solid #1c2a3a; border-radius: 8px; padding: 12px; overflow: auto; white-space: pre-wrap; word-break: break-word; font-size: 13px; max-height: 420px; }
.badge { display: inline-block; padding: 2px 8px; border-radius: 999px; font-size: 12px; background: #123; border: 1px solid #2a3a4d; }
.badge.on { background: #0a4a26; border-color: #22c55e; }
.badge.off { background: #4a0a0a; border-color: #f43f5e; }
.row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px; }
"#;

fn shell(title: &str, body: &str) -> Html<String> {
    Html(format!(
        r#"<!DOCTYPE html><html lang="vi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{title} — JOHNTRAN-RS Thuê Bot</title><style>{SHELL_CSS}</style></head>
<body><header><h1>🤖 JOHNTRAN-RS — Thuê Bot Con</h1><span class="tag">website thuê + quản lý bot con</span><span style="flex:1"></span><a href="/">Thuê</a> <a href="/login">Đăng nhập</a> <a href="/admin">Admin</a></header>
<main>{body}</main></body></html>"#
    ))
}

pub(crate) async fn landing(State(_state): State<Arc<AppState>>) -> Html<String> {
    let body = r#"
<div class="card"><h2>Thuê bot con theo ngày</h2>
<p class="muted">Thuê bot JOHNTRAN-RS cho nhóm Zalo của bạn. Đăng ký xong chờ admin kích hoạt sau khi nhận tiền rồi bot mới bật trong nhóm.</p>
<div id="prices" class="grid"></div></div>
<div class="card"><h2>Đăng ký thuê</h2>
<p class="muted">Đăng nhập bằng QR Zalo trước (để biết ai đăng ký), rồi nhập ID nhóm + chọn gói.</p>
<div class="row"><input id="groupId" placeholder="ID nhóm Zalo (chỉ số)" size="30"> <select id="pkg"><option value="1">1 ngày</option><option value="7" selected>7 ngày</option><option value="30">30 ngày</option></select> <button class="primary" onclick="register()">Đăng ký thuê</button></div>
<p id="regMsg" class="muted"></p></div>
<div class="card"><h2>Thuê của tôi</h2><div id="mine" class="muted">Chưa đăng nhập — <a href="/login">quét QR đăng nhập</a>.</div></div>
<script>
const fmt = v => v === 0 ? 'Chưa đặt giá' : v.toLocaleString('vi-VN') + 'đ';
fetch('/api/prices').then(r => r.json()).then(p => {
  document.getElementById('prices').innerHTML = [1,7,30].map(d =>
    `<div class="card" style="margin:0"><h3>Gói ${d} ngày</h3><p style="font-size:22px;margin:4px 0">${fmt(p['price_'+d+'d'])}</p><button onclick="document.getElementById('pkg').value='${d}'">Chọn gói ${d} ngày</button></div>`).join('');
});
fetch('/api/me').then(r => r.json()).then(m => {
  if (!m.logged_in) return;
  const el = document.getElementById('mine');
  if (!m.rentals.length) { el.textContent = 'Bạn chưa có thuê nào.'; return; }
  el.innerHTML = '<table><tr><th>Nhóm</th><th>Gói</th><th>Trạng thái</th><th>Hết hạn</th><th>Bot con</th></tr>' + m.rentals.map(r =>
    `<tr><td>${r.group_id}</td><td>${r.package_days} ngày</td><td>${r.status_vi}</td><td>${r.ends_at}</td><td>${r.child_uid ? `<a href="/bots/${r.child_uid}">Mở panel</a>` : 'chưa liên kết QR'}</td></tr>`).join('') + '</table>';
});
async function register() {
  const gid = document.getElementById('groupId').value.trim();
  const days = +document.getElementById('pkg').value;
  const msg = document.getElementById('regMsg');
  const res = await fetch('/api/rent/register', { method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify({ group_id: gid, package_days: days }) });
  const j = await res.json();
  msg.textContent = j.ok ? 'Đã ghi yêu cầu thuê — chờ admin kích hoạt.' : ('Lỗi: ' + (j.error || 'không rõ'));
  if (j.ok) location.reload();
}
</script>"#;
    shell("Thuê bot con", body)
}

pub(crate) async fn login_page(State(_state): State<Arc<AppState>>) -> Html<String> {
    let body = r#"
<div class="card"><h2>Đăng nhập bằng QR Zalo</h2>
<p class="muted">Quét mã bằng Zalo trên điện thoại để website biết bạn là ai. Chỉ dùng uid để đối chiếu thuê — không lưu cookie Zalo của bạn.</p>
<button class="primary" onclick="startQr()">Lấy mã QR</button>
<div id="qrBox" style="margin-top:12px"></div>
<p id="qrMsg" class="muted"></p></div>
<script>
let loginId = null, timer = null;
async function startQr() {
  const r = await fetch('/api/auth/qr/start', { method: 'POST' });
  const j = await r.json();
  if (!j.ok) { document.getElementById('qrMsg').textContent = 'Lỗi: ' + j.error; return; }
  loginId = j.login_id;
  document.getElementById('qrBox').innerHTML = `<img src="/api/auth/qr/image?id=${loginId}" alt="QR đăng nhập" style="max-width:280px;background:#fff;padding:8px;border-radius:8px">`;
  document.getElementById('qrMsg').textContent = 'Mở Zalo → quét mã → bấm xác nhận trên điện thoại.';
  clearInterval(timer);
  timer = setInterval(poll, 2000);
}
async function poll() {
  const r = await fetch('/api/auth/qr/status?id=' + loginId);
  const j = await r.json();
  if (j.phase === 'done') { clearInterval(timer); location.href = '/'; }
  else if (j.phase === 'failed') { clearInterval(timer); document.getElementById('qrMsg').textContent = 'Quét thất bại: ' + (j.error || 'không rõ'); }
  else if (j.phase === 'scanned') { document.getElementById('qrMsg').textContent = 'Đã quét (' + (j.display_name || '') + ') — bấm xác nhận trên điện thoại…'; }
}
</script>"#;
    shell("Đăng nhập", body)
}

pub(crate) async fn bot_panel_page(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Path(child_uid): Path<String>,
) -> impl IntoResponse {
    // Chưa đăng nhập → về trang login; có đăng nhập nhưng không có quyền
    // xem bot này → 403 (tài khoản chưa thuê thì không thấy gì).
    if session_of(&state, &headers).await.is_none() {
        return (
            StatusCode::SEE_OTHER,
            [(axum::http::header::LOCATION, "/login")],
            Html(String::new()),
        )
            .into_response();
    }
    let body = format!(
        r#"
<div class="card"><h2>Panel bot con <span class="badge">{child_uid}</span></h2>
<p class="muted" id="botSub">Đang tải thông tin thuê…</p>
<div class="row"><button onclick="linkQr()">Quét QR liên kết lại tài khoản Zalo</button>
<button onclick="showImport()">Dán cookie JSON (từ tool getter ngoài)</button></div>
<div id="qrBox" style="margin-top:12px"></div><p id="qrMsg" class="muted"></p>
<div id="importBox" style="display:none;margin-top:12px">
<textarea id="cookieJson" rows="4" style="width:100%" placeholder='[{{"name":"...","value":"..."}}]'></textarea>
<div class="row"><input id="importGid" placeholder="ID nhóm thuê" size="24"> <button onclick="importCookie()">Lưu cookie</button></div>
<p class="muted">Cookie là key đăng nhập — chỉ lưu local, không hiện lại sau khi lưu.</p></div></div>
<div class="tabs" id="tabs">
<button data-view="overview" class="active">Tổng quan</button>
<button data-view="chat">Zalo Chat</button>
<button data-view="groups">Quản lý nhóm</button>
<button data-view="commands">Danh mục lệnh</button>
<button data-view="apis">Quản lý API</button>
<button data-view="profile">Hồ sơ &amp; dữ liệu</button>
<button data-view="system">Giám sát hệ thống</button>
</div>
<div id="view" class="card">Đang tải…</div>
<script>
const UID = "{child_uid}";
let cur = 'overview';
document.querySelectorAll('#tabs button').forEach(b => b.onclick = () => {{
  document.querySelectorAll('#tabs button').forEach(x => x.classList.remove('active'));
  b.classList.add('active'); cur = b.dataset.view; load();
}});
async function load() {{
  const el = document.getElementById('view');
  el.textContent = 'Đang tải…';
  const r = await fetch(`/api/bots/${{UID}}/${{cur}}`);
  const j = await r.json();
  if (!j.ok) {{ el.innerHTML = '<b>Lỗi:</b> ' + (j.error || 'không rõ'); return; }}
  el.innerHTML = '<pre>' + escapeHtml(JSON.stringify(j, null, 2)) + '</pre>'
    + (j.live === false ? '<p class="muted">⚠ ' + escapeHtml(j.live_note || 'chưa kết nối live') + '</p>' : '');
}}
function escapeHtml(s) {{ return s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }}
async function linkQr() {{
  const gid = prompt('ID nhóm thuê cần liên kết bot con:');
  if (!gid) return;
  const r = await fetch('/api/child-qr/start', {{ method: 'POST', headers: {{'Content-Type':'application/json'}}, body: JSON.stringify({{ group_id: gid }}) }});
  const j = await r.json();
  if (!j.ok) {{ document.getElementById('qrMsg').textContent = 'Lỗi: ' + j.error; return; }}
  const id = j.login_id;
  document.getElementById('qrBox').innerHTML = `<img src="/api/child-qr/image?id=${{id}}" alt="QR bot con" style="max-width:280px;background:#fff;padding:8px;border-radius:8px">`;
  document.getElementById('qrMsg').textContent = 'Quét bằng tài khoản Zalo sẽ làm bot con → xác nhận trên điện thoại.';
  const t = setInterval(async () => {{
    const s = await (await fetch('/api/child-qr/status?id=' + id)).json();
    if (s.phase === 'done') {{ clearInterval(t); document.getElementById('qrMsg').textContent = 'Đã liên kết bot con: ' + (s.display_name || s.uid); location.reload(); }}
    else if (s.phase === 'failed') {{ clearInterval(t); document.getElementById('qrMsg').textContent = 'Thất bại: ' + (s.error || 'không rõ'); }}
  }}, 2000);
}}
function showImport() {{ document.getElementById('importBox').style.display = 'block'; }}
async function importCookie() {{
  const gid = document.getElementById('importGid').value.trim();
  const cj = document.getElementById('cookieJson').value.trim();
  const r = await fetch('/api/child-cookie/import', {{ method: 'POST', headers: {{'Content-Type':'application/json'}}, body: JSON.stringify({{ group_id: gid, uid: UID, cookie_json: cj }}) }});
  const j = await r.json();
  document.getElementById('qrMsg').textContent = j.ok ? 'Đã lưu cookie bot con.' : ('Lỗi: ' + j.error);
  if (j.ok) location.reload();
}}
load();
</script>"#
    );
    shell("Panel bot con", &body).into_response()
}

pub(crate) async fn admin_page(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    let s = session_of(&state, &headers).await;
    if s.is_none() {
        return (
            StatusCode::SEE_OTHER,
            [(axum::http::header::LOCATION, "/login")],
            Html(String::new()),
        )
            .into_response();
    }
    let s = s.unwrap();
    if !crate::is_admin(&state, &s.uid) {
        return (
            StatusCode::FORBIDDEN,
            Html("<h1>403 — chỉ admin mới vào được trang này</h1>".to_string()),
        )
            .into_response();
    }
    let body = r#"
<div class="card"><h2>Admin — tất cả thuê</h2><div id="rentals">Đang tải…</div></div>
<div class="card"><h2>Terminal web <span class="badge">chỉ admin</span></h2>
<p class="muted">Lệnh chạy trên MÁY HOST WEBSITE (máy đang chạy rent-web), không phải máy của bạn. Được phép: <code>bot status|start|stop|restart|ps|log</code>, <code>git pull|log|status|rev-parse|checkout -- Cargo.lock</code>, <code>cargo build --release</code>, <code>uptime</code>, <code>df -h</code>, <code>pwd</code>, <code>ls</code>. Cấm mọi lệnh khác, cấm shell, cấm đọc account.json/cookie.json/.env.</p>
<div class="row"><input id="cmd" placeholder="vd: bot status" size="60" style="flex:1"> <button class="primary" onclick="runCmd()">Chạy</button></div>
<pre id="termOut">Chưa chạy lệnh nào.</pre></div>
<script>
fetch('/api/admin/rentals').then(r => r.json()).then(j => {
  const el = document.getElementById('rentals');
  if (!j.ok) { el.textContent = 'Lỗi: ' + j.error; return; }
  if (!j.rentals.length) { el.textContent = 'Chưa có thuê nào.'; return; }
  el.innerHTML = '<table><tr><th>Nhóm</th><th>Gói</th><th>Trạng thái</th><th>Hết hạn</th><th>Người thuê</th><th>Bot con</th><th></th></tr>' + j.rentals.map(r =>
    `<tr><td>${r.group_id}</td><td>${r.package_days} ngày</td><td>${r.status_vi}</td><td>${r.ends_at}</td><td>${r.requested_by}</td><td>${r.child_uid || '—'}</td><td>${r.status === 'pending' ? `<button onclick="activate('${r.group_id}')">Kích hoạt</button>` : ''}</td></tr>`).join('') + '</table>';
});
async function activate(gid) {
  const r = await fetch('/api/rent/activate', { method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify({ group_id: gid }) });
  const j = await r.json();
  alert(j.ok ? 'Đã kích hoạt.' : ('Lỗi: ' + j.error));
  if (j.ok) location.reload();
}
let pollTimer = null;
async function runCmd() {
  const cmd = document.getElementById('cmd').value.trim();
  const out = document.getElementById('termOut');
  if (!cmd) return;
  out.textContent = '$ ' + cmd + '\nĐang chạy…';
  const r = await fetch('/api/admin/terminal/run', { method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify({ command: cmd }) });
  const j = await r.json();
  if (!j.ok) { out.textContent = '$ ' + cmd + '\nLỗi: ' + j.error; return; }
  clearInterval(pollTimer);
  pollTimer = setInterval(async () => {
    const s = await (await fetch('/api/admin/terminal/jobs/' + j.job_id)).json();
    out.textContent = '$ ' + cmd + '\n[' + s.status + ']\n' + (s.output || '');
    if (s.status !== 'running') clearInterval(pollTimer);
  }, 1000);
}
document.getElementById('cmd').addEventListener('keydown', e => { if (e.key === 'Enter') runCmd(); });
</script>"#;
    shell("Admin", body).into_response()
}
