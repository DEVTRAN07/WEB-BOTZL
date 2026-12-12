# rent-web — Website thuê + quản lý bot con JOHNTRAN-RS

Website riêng để thuê và quản lý bot con, tách khỏi repo bot để đẩy lên
repo riêng. Chạy độc lập với tiến trình bot (không phải panel
`localhost:8000`), nhưng dùng chung format dữ liệu thuê/nhóm và gọi panel
bot chính để lấy dữ liệu live.

## Cấu trúc gói

- `src/` — server web Axum (`rent-web`).
- `crates/config/` — đọc `config.toml` (vendor từ JOHNTRAN-RS).
- `crates/store/` — JSON store dùng chung format `data/store.json` (vendor).
- `crates/commands/` — phần tối thiểu: logic thuê + registry/menu tĩnh.
  Logic chạy lệnh bot không nằm trong gói này.
- `crates/zalo/` — wrapper QR login Zalo (vendor).
- `config.example.toml` — cấu hình mẫu, không chứa bí mật.

### Phụ thuộc còn dính bot

1. `crates/zalo` phụ thuộc git `DEVTRAN07/Zalo-rs` tại rev cố định trong
   `crates/zalo/Cargo.toml`. Máy build phải có quyền đọc repo đó; repo
   rent-web public vẫn build được nếu người build có quyền/SSH key tương ứng.
2. Dữ liệu thuê/nhóm dùng chung file `data/store.json` với bot
   (key `rent:{gid}` và ThreadData). Muốn website thấy đúng dữ liệu của bot
   thì chạy cùng máy/thư mục dữ liệu với bot, hoặc đồng bộ file đó.
3. Dữ liệu live (telemetry, chat, log, probe API) lấy qua
   `panel_upstream_url` của panel bot chính. Panel offline thì các mục live
   hiện chưa kết nối, không bịa số.
4. Terminal web chạy lệnh trên máy host website; muốn điều khiển bot thì
   website phải chạy cùng máy với checkout bot (`[rent] bot_dir`).

## Chạy thử

```sh
cp config.example.toml config.toml
# Sửa admin_bot, giá thuê, website_url trong config.toml
cargo build --release
./target/release/rent-web --config config.toml
# Mở http://localhost:8080
# Kiểm tra sức khỏe: http://localhost:8080/health
```

Mặc định cổng 8080 (`[rent] website_port`). Có thể chỉ định file dữ liệu
bằng biến môi trường `JT_DB_FILE` hoặc `DB_FILE`; mặc định
`data/store.json`.

## Deploy lên tên miền

1. Build trên máy host website:

   ```sh
   cargo build --release
   ```

2. Trỏ tên miền vào máy host: tạo bản ghi A/AAAA tên miền → IP máy host
   (hoặc CNAME nếu dùng dịch vụ). Mở cổng website/reverse proxy ra ngoài.

3. Chạy sau reverse proxy (khuyên dùng Caddy — tự lo HTTPS):

   ```caddyfile
   thuebot.example.com {
       reverse_proxy localhost:8080
   }
   ```

   Thay `thuebot.example.com` bằng tên miền thật. Hoặc nginx tương đương:
   `proxy_pass http://127.0.0.1:8080;`.

4. Sửa `config.toml` rồi restart rent-web:

   ```toml
   admin_bot = ["UID_ADMIN"]

   [rent]
   price_1d = 10000
   price_7d = 50000
   price_30d = 150000
   website_url = "https://thuebot.example.com"
   website_port = 8080
   panel_upstream_url = "http://localhost:8000"
   bot_dir = "/duong/dan/JOHNTRAN-RS"
   ```

   Không hard-code tên miền trong code — mọi URL đều từ config này.

5. Chạy nền:

   ```sh
   nohup ./target/release/rent-web --config config.toml > rent-web.log 2>&1 &
   ```

   Hoặc systemd/launchd nếu máy host là server.

## Các trang

- `/` — trang thuê: gói 1/7/30 ngày, bảng giá, đăng ký thuê.
- `/login` — đăng nhập bằng QR Zalo (chỉ lấy uid để biết ai thuê).
- `/bots/:child_uid` — panel riêng từng bot, đủ 7 mục: Tổng quan,
  Zalo Chat, Quản lý nhóm, Danh mục lệnh, Quản lý API, Hồ sơ & dữ liệu,
  Giám sát hệ thống. Chỉ chủ thuê + admin xem được; tài khoản chưa thuê
  không thấy gì.
- `/admin` — tất cả thuê + terminal web (chỉ admin).
- `/health` — kiểm tra server sống.
- `/api/prices` — bảng giá JSON.

## Liên kết tài khoản Zalo cho bot con

- **Quét QR (khuyên dùng):** trong panel bot → quét QR bằng tài khoản Zalo
  sẽ làm bot con → website ghi `data/childbots/<uid>/cookie.json` +
  `account.json` ở máy host.
- **Dán cookie JSON:** lấy cookie từ tool/extension getter ngoài rồi dán
  vào form — website kiểm tra JSON hợp lệ rồi mới lưu.
- Cookie là key đăng nhập: không commit, không log giá trị, chỉ lưu local.
  `.gitignore` đã chặn `account.json`, `cookie.json`, `.env`, `config.toml`
  và `data/`.

## Terminal web (chỉ admin)

- Ở trang `/admin`. Lệnh chạy trên máy host website.
- Được phép: `bot status|start|stop|restart|ps|log`,
  `git pull|log|status|rev-parse|checkout -- Cargo.lock`,
  `cargo build --release`, `uptime`, `df -h`, `pwd`, `ls`.
- Cấm: mọi lệnh khác, ký tự shell, rm/sudo/kill/curl/git push/git clean,
  đọc `account.json`/`cookie.json`/`.env`.
- Lệnh chạy nền theo job, timeout `[rent] terminal_timeout_secs`.
