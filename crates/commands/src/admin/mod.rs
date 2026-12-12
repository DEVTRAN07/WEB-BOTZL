//! Phần tối thiểu trích từ commands::admin của JOHNTRAN-RS cho rent-web standalone.
//! Chỉ gồm registry/menu metadata để trang Danh mục lệnh hiển thị; không gồm logic lệnh bot.


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandMeta {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub version: &'static str,
    pub role: u8,
    pub category: &'static str,
    pub description: &'static str,
    pub usage: &'static str,
}

pub static COMMAND_REGISTRY: &[CommandMeta] = &[
    CommandMeta {
        name: "adc",
        aliases: &["getcode", "upcode"],
        version: "2.0.0",
        role: 2,
        category: "Hệ Thống",
        description: "Áp dụng code hoặc tải code lên",
        usage: "adc [reply hoặc tên file]",
    },
    CommandMeta {
        name: "adduser",
        aliases: &[],
        version: "1.0.0",
        role: 2,
        category: "Nhóm",
        description: "Thêm người dùng vào nhóm bằng User ID hoặc số điện thoại.",
        usage: "adduser <userId_hoac_sdt>",
    },
    CommandMeta {
        name: "admin",
        aliases: &[],
        version: "3.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Quản lý admin và support của bot bằng ID hoặc tag.",
        usage: "admin <add|rm|sp|rmsp|list> [@tag/ID] (có thể tag nhiều người, nhập nhiều uid cách nhau dấu cách hoặc ,)",
    },
    CommandMeta {
        name: "afk",
        aliases: &[],
        version: "1.0.0",
        role: 2,
        category: "Tiện ích",
        description: "Báo vắng mặt (chỉ admin bot); ai tag admin sẽ thấy thẻ AFK",
        usage: "afk [lý do] | afk off",
    },
    CommandMeta {
        name: "anti",
        aliases: &[],
        version: "1.1.7",
        role: 0,
        category: "Anti",
        description: "Bật/tắt các chế độ Anti của nhóm",
        usage: "anti [link|undo|spam] [on|off]",
    },
    CommandMeta {
        name: "anticard",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi danh thiếp",
        usage: "anticard [on/off]",
    },
    CommandMeta {
        name: "antidoodle",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi nét vẽ doodle",
        usage: "antidoodle [on/off]",
    },
    CommandMeta {
        name: "antifile",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi tập tin đính kèm",
        usage: "antifile [on/off]",
    },
    CommandMeta {
        name: "antigif",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi ảnh động GIF",
        usage: "antigif [on/off]",
    },
    CommandMeta {
        name: "antiinvite",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn link mời nhóm Zalo",
        usage: "antiinvite [on/off]",
    },
    CommandMeta {
        name: "antijoin",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chống spam tham gia nhóm",
        usage: "antijoin [on/off]",
    },
    CommandMeta {
        name: "antilink",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn mọi URL được gửi trong nhóm",
        usage: "antilink [on/off]",
    },
    CommandMeta {
        name: "antilocation",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn chia sẻ vị trí",
        usage: "antilocation [on/off]",
    },
    CommandMeta {
        name: "antinude",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "AI quét ảnh vi phạm; cảnh cáo 3 lần rồi kick khi tái phạm",
        usage: "antinude [on/off]",
    },
    CommandMeta {
        name: "antiother",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn payload lỗi/không xác định",
        usage: "antiother [on/off]",
    },
    CommandMeta {
        name: "antiphoto",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi hình ảnh",
        usage: "antiphoto [on/off]",
    },
    CommandMeta {
        name: "antiqr",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn mã QR được nhận diện",
        usage: "antiqr [on/off]",
    },
    CommandMeta {
        name: "antireaction",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chống spam reaction",
        usage: "antireaction [on/off]",
    },
    CommandMeta {
        name: "antirecall",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Lưu và khôi phục nội dung tin nhắn khi thành viên thu hồi; xem lại tin đã thu hồi bằng /antirecall xem [số]",
        usage: "antirecall [on/off|xem [số]]",
    },
    CommandMeta {
        name: "antisex",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "AI kiểm duyệt ảnh nhạy cảm 18+",
        usage: "antisex [on/off]",
    },
    CommandMeta {
        name: "antispam",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn spam tin nhắn liên tục",
        usage: "antispam [on/off]",
    },
    CommandMeta {
        name: "antistk",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi sticker",
        usage: "antistk [on/off]",
    },
    CommandMeta {
        name: "antistklag",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chống dội bom sticker",
        usage: "antistklag [on/off]",
    },
    CommandMeta {
        name: "antitaghide",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn mention ẩn",
        usage: "antitaghide [on/off]",
    },
    CommandMeta {
        name: "antivideo",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn gửi video",
        usage: "antivideo [on/off]",
    },
    CommandMeta {
        name: "antivoice",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn tin nhắn thoại",
        usage: "antivoice [on/off]",
    },
    CommandMeta {
        name: "antiword",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Anti",
        description: "Chặn từ ngữ bị cấm",
        usage: "antiword [on/off]",
    },
    CommandMeta {
        name: "ask",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "AI",
        description: "Chat với AI (GPT + Gemini đua song song, model nhanh nhất trả lời)",
        usage: "ask <câu hỏi>",
    },
    CommandMeta {
        name: "autodown",
        aliases: &["autodl"],
        version: "1.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Tự động tải media từ link trong nhóm",
        usage: "autodown on|off|status",
    },
    CommandMeta {
        name: "autokick",
        aliases: &["kick", "tucam"],
        version: "2.0.0",
        role: 1,
        category: "Nhóm",
        description: "Tự động cảnh báo/kick thành viên dùng từ cấm",
        usage: "autokick [on|off|add|del|list]",
    },
    CommandMeta {
        name: "autosend",
        aliases: &[],
        version: "2.0.0",
        role: 1,
        category: "Tiện ích",
        description: "Tự động gửi tin nhắn 1 tiếng/lần cho nhóm đã bật",
        usage: "autosend [on|off|status|test]",
    },
    CommandMeta {
        name: "bot",
        aliases: &[],
        version: "1.1.0",
        role: 2,
        category: "Hệ thống",
        description: "Bật/tắt bot theo nhóm và xem danh sách nhóm đang bật",
        usage: "bot on|off|status",
    },
    CommandMeta {
        name: "card",
        aliases: &["cardinfo", "userinfo", "info"],
        version: "3.2.0",
        role: 0,
        category: "Tiện ích",
        description: "Thẻ hồ sơ người dùng (layout Kenne400k)",
        usage: "card (reply) | card <uid> | card box",
    },
    CommandMeta {
        name: "caro",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Cờ Caro 16x16: đấu AI hoặc PvP",
        usage: "caro [solo|pvp|join|bxh|reset|on|off|help]",
    },
    CommandMeta {
        name: "checkapi",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Kiểm tra sức khỏe các API ngoài mà bot dùng",
        usage: "checkapi [ai|media|zalo]",
    },
    CommandMeta {
        name: "command",
        aliases: &["cmd"],
        version: "2.0.0",
        role: 2,
        category: "MyBot",
        description: "Quản lý lệnh theo cấu trúc menu mới",
        usage: "cmd <list|folders|info> (load/reload/unload → /update)",
    },
    CommandMeta {
        name: "delmsg",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Nhóm",
        description: "Xóa các tin nhắn gần nhất trong nhóm (của một thành viên, hoặc tin do bot gửi)",
        usage: "delmsg <N> [@tag] | delmsg bot [N]",
    },
    CommandMeta {
        name: "events",
        aliases: &["event", "sk"],
        version: "2.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Bật/tắt sự kiện tự động của bot",
        usage: "events [tên] on|off | events guard allow <host>",
    },
    CommandMeta {
        name: "get",
        aliases: &["getdis"],
        version: "1.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Lấy khung Discord mới từ web Dis / tạo mã QR",
        usage: "get dis [số_lượng] | get qr <chữ/link>",
    },
    CommandMeta {
        name: "getavt",
        aliases: &["avt", "avatar"],
        version: "4.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Lấy ảnh đại diện người dùng",
        usage: "getavt id [uid] | getavt link [link] | getavt user",
    },
    CommandMeta {
        name: "getlink",
        aliases: &["link", "gl"],
        version: "4.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Lấy link từ tin nhắn được reply",
        usage: "getlink (reply tin)",
    },
    CommandMeta {
        name: "getvd",
        aliases: &["vd", "getvideo"],
        version: "4.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Reply video để gửi lại bản gốc",
        usage: "getvd (reply video)",
    },
    CommandMeta {
        name: "getvoice",
        aliases: &["gvo", "voice"],
        version: "4.1.0",
        role: 0,
        category: "Tiện ích",
        description: "Trích xuất audio từ video reply và gửi voice",
        usage: "getvoice (reply video)",
    },
    CommandMeta {
        name: "ghepchu",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Game ghép chữ từ các chữ cái xáo trộn",
        usage: "ghepchu [choi|hd]",
    },
    CommandMeta {
        name: "gif",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Giải trí",
        description: "Tìm ảnh động GIF theo từ khóa, trả thẻ Canvas GIF động",
        usage: "gif <từ khóa>",
    },
    CommandMeta {
        name: "girl",
        aliases: &["gai"],
        version: "1.0.5",
        role: 0,
        category: "Giải trí",
        description: "Xem ảnh ngẫu nhiên",
        usage: "girl",
    },
    CommandMeta {
        name: "hon",
        aliases: &["kiss", "hôn"],
        version: "1.0.0",
        role: 0,
        category: "Hành động",
        description: "Hôn người bạn tag",
        usage: "hôn [@tag]",
    },
    CommandMeta {
        name: "id",
        aliases: &["uid"],
        version: "2.1.0",
        role: 0,
        category: "Tiện ích",
        description: "Lấy userId của người dùng, hoặc ID của nhóm chat.",
        usage: "id | id [số điện thoại] | id box | id @user",
    },
    CommandMeta {
        name: "infofb",
        aliases: &["fbinfo", "fb"],
        version: "2.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Thông tin người dùng Facebook",
        usage: "infofb <username | uid | link>",
    },
    CommandMeta {
        name: "jobs",
        aliases: &["queue", "jobstatus"],
        version: "2.0.0",
        role: 1,
        category: "Hệ thống",
        description: "Theo dõi queue và worker bằng Canvas",
        usage: "jobs",
    },
    CommandMeta {
        name: "lyric",
        aliases: &["loibaihat", "lrc"],
        version: "2.1.0",
        role: 0,
        category: "Nhạc",
        description: "Xem lời bài hát",
        usage: "lyric <tên bài hát> (không nhập = lấy bài SoundCloud vừa tìm)",
    },
    CommandMeta {
        name: "meme",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Giải trí",
        description: "Xem ảnh meme ngẫu nhiên, trả thẻ Canvas",
        usage: "meme",
    },
    CommandMeta {
        name: "menu",
        aliases: &["help"],
        version: "5.4.0",
        role: 0,
        category: "Tiện ích",
        description: "Hiển thị danh mục chức năng dạng Card",
        usage: "",
    },
    CommandMeta {
        name: "mybank",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Hiện mã QR ngân hàng để chuyển khoản",
        usage: "mybank",
    },
    CommandMeta {
        name: "add",
        aliases: &["addtheme"],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Thêm dữ liệu cho bot (từ cấm, theme, GIF...)",
        usage: "add theme <tên> | add word <từ> | add gif <url>",
    },
    CommandMeta {
        name: "noi",
        aliases: &["tts", "doc"],
        version: "2.0.0",
        role: 0,
        category: "AI",
        description: "Bot đọc văn bản thành giọng nói",
        usage: "noi <văn bản>",
    },
    CommandMeta {
        name: "noitu",
        aliases: &["nt"],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Game nối từ theo lượt trong nhóm",
        usage: "nt [go|classic|gc|q|room|bxh|check|words|on|off|reset]",
    },
    CommandMeta {
        name: "pin",
        aliases: &["pinterest"],
        version: "1.0.0",
        role: 0,
        category: "Giải trí",
        description: "Tìm ảnh trên Pinterest theo từ khóa, trả thẻ Canvas",
        usage: "pin <từ khóa>",
    },
    CommandMeta {
        name: "prefix",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Hệ thống",
        description: "Xem dấu lệnh (prefix) hiện tại của nhóm",
        usage: "prefix",
    },
    CommandMeta {
        name: "reloadconfig",
        aliases: &["reset", "reboot"],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Tải lại config",
        usage: "reloadconfig",
    },
    CommandMeta {
        name: "restart",
        aliases: &["rs"],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Khởi động lại bot",
        usage: "restart",
    },
    CommandMeta {
        name: "sam",
        aliases: &["saml", "samloc"],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Sâm Lốc 2–4 người, 10 lá mỗi người, báo Sâm và lủng Sâm",
        usage: "sam [go|join <mã>|start|baosam|pass|leave|stop|info|help]",
    },
    CommandMeta {
        name: "scl",
        aliases: &["music", "nhac"],
        version: "3.0.0",
        role: 0,
        category: "Nhạc",
        description: "Tìm và tải nhạc từ SoundCloud",
        usage: "scl <từ khóa | số thứ tự | next>",
    },
    CommandMeta {
        name: "setprefix",
        aliases: &[],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Đổi dấu lệnh (prefix) của nhóm (chỉ admin bot)",
        usage: "setprefix <ký tự>",
    },
    CommandMeta {
        name: "spam",
        aliases: &["sp", "chui", "tag"],
        version: "4.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Spam tin nhắn có tag người dùng, nhiều ngôn ngữ (admin bot)",
        usage: "spam <@tag|uid> [ngôn ngữ] [tin nhắn] [-t số lần] [-d giây] | spam off | reload | list | lang",
    },
    CommandMeta {
        name: "spamsticker",
        aliases: &["sst", "sticker"],
        version: "3.1.0",
        role: 2,
        category: "Hệ thống",
        description: "Spam sticker hiệu ứng màn hình (admin bot)",
        usage: "spamsticker on [số lần] | spamsticker off | list | test | reload",
    },
    CommandMeta {
        name: "stats",
        aliases: &["thongke", "metrics"],
        version: "3.0.0",
        role: 0,
        category: "Hệ thống",
        description: "Thống kê hoạt động bot và cache dạng Canvas",
        usage: "stats",
    },
    CommandMeta {
        name: "status",
        aliases: &["tinhtrang", "system"],
        version: "2.1.0",
        role: 0,
        category: "MyBot",
        description: "Bảng trạng thái bot và thiết bị theo thiết kế chuẩn",
        usage: "status",
    },
    CommandMeta {
        name: "stk",
        aliases: &[],
        version: "2.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Xem menu Discord và tạo sticker bằng một trong 167 khung",
        usage: "stk dis <số> | stk dis muc <số> (reply ảnh/sticker/GIF/video)",
    },
    CommandMeta {
        name: "style",
        aliases: &[],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Đổi giao diện menu và thông báo của bot",
        usage: "style [menu <1-6|random|next|reset>|tb <1|2>]",
    },
    CommandMeta {
        name: "theme",
        aliases: &["menutheme", "doimau", "wallpaper"],
        version: "3.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Chọn ảnh nền Aurora cho toàn bộ Canvas của bot",
        usage: "theme [1|2|3|random|next|reset]",
    },
    CommandMeta {
        name: "tiktok",
        aliases: &["tik"],
        version: "2.0.0",
        role: 0,
        category: "Tiện ích",
        description: "Tải video/nhạc TikTok theo link",
        usage: "tiktok <link TikTok/Douyin>",
    },
    CommandMeta {
        name: "tlmn",
        aliases: &["tienlen", "tienlenmiennam"],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Tiến Lên Miền Nam 2–4 người, bàn bài riêng và xu ảo",
        usage: "tlmn [go|join|leave|cuoc|info|bxh|pay|on|off|nap]",
    },
    CommandMeta {
        name: "topchat",
        aliases: &["topmsg"],
        version: "1.4.0",
        role: 0,
        category: "Tiện ích",
        description: "Tìm thành viên gửi nhiều tin nhắn nhất trong ngày của nhóm",
        usage: "topchat",
    },
    CommandMeta {
        name: "tt",
        aliases: &[],
        version: "1.0.0",
        role: 0,
        category: "Game",
        description: "Phi Thăng Tiên Giới — tu tiên theo nhóm",
        usage: "tt [hd|hoso|linhcan|daohieu|diemdanh|on|off|join|out]",
    },
    CommandMeta {
        name: "update",
        aliases: &["up", "capnhat"],
        version: "1.0.0",
        role: 2,
        category: "Hệ thống",
        description: "Lấy mã nguồn mới nhất từ GitHub main và tự khởi động lại bot",
        usage: "update",
    },
    CommandMeta {
        name: "vdgirl",
        aliases: &["vdgai"],
        version: "1.0.6",
        role: 0,
        category: "Giải trí",
        description: "Xem video ngẫu nhiên",
        usage: "vdgirl",
    },
    CommandMeta {
        name: "welcome",
        aliases: &["wel"],
        version: "1.1.0",
        role: 2,
        category: "Quản lý nhóm",
        description: "Quản lý lời chào thành viên mới bằng Canvas",
        usage: "welcome | welcome on|off | welcome test",
    },
];

// ===========================================================================
// /cmd — plugins/commands/cmd.js
// ===========================================================================

pub fn find_command(key: &str) -> Option<&'static CommandMeta> {
    let key = key.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }
    COMMAND_REGISTRY
        .iter()
        .find(|c| c.name == key || c.aliases.iter().any(|a| *a == key))
}

pub fn can_see(role: u8, is_admin: bool, is_support: bool) -> bool {
    match role {
        0 => true,
        1 => is_admin || is_support,
        2 => is_admin,
        _ => false,
    }
}

pub fn normalize_folder(value: &str) -> String {
    value
        .chars()
        .flat_map(|c| {
            let base = match c {
                'à' | 'á' | 'â' | 'ã' | 'ả' | 'ạ' => 'a',
                'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
                'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
                'è' | 'é' | 'ê' | 'ẻ' | 'ẹ' => 'e',
                'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
                'ì' | 'í' | 'î' | 'ỉ' | 'ị' => 'i',
                'ò' | 'ó' | 'ô' | 'õ' | 'ỏ' | 'ọ' => 'o',
                'ơ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => 'o',
                'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' => 'o',
                'ù' | 'ú' | 'û' | 'ủ' | 'ụ' => 'u',
                'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
                'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
                'đ' => 'd',
                _ => c,
            };
            base.to_lowercase()
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn compare_vi(a: &str, b: &str) -> std::cmp::Ordering {
    normalize_folder(a).cmp(&normalize_folder(b))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuGroup {
    pub name: &'static str,
    pub slug: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
}

pub static MENU_GROUPS: &[MenuGroup] = &[
    MenuGroup { name: "Info", slug: "info", icon: "💡", description: "Thông tin tài khoản & hướng dẫn" },
    MenuGroup { name: "Utility", slug: "public", icon: "🌐", description: "Tiện ích dùng chung cho mọi người" },
    MenuGroup { name: "Music", slug: "music", icon: "🎵", description: "Tìm kiếm và nghe nhạc" },
    MenuGroup { name: "Game", slug: "game", icon: "🎮", description: "Game và hoạt động giải trí" },
    MenuGroup { name: "Tools", slug: "tools", icon: "🧰", description: "Công cụ tự động và xử lý tác vụ" },
    MenuGroup { name: "Anti", slug: "anti", icon: "🛡️", description: "Bảo vệ nhóm và chống spam" },
    MenuGroup { name: "Group", slug: "manager", icon: "👥", description: "Quản lý thành viên và tin nhắn" },
    MenuGroup { name: "Admin", slug: "admin", icon: "👑", description: "Lệnh dành cho quản trị viên" },
    MenuGroup { name: "Bot", slug: "bot", icon: "🤖", description: "Theo dõi và điều khiển hoạt động bot" },
    MenuGroup { name: "Special", slug: "hidden", icon: "🔒", description: "Các lệnh đặc biệt, không hiển thị công khai" },
    MenuGroup { name: "Test", slug: "test", icon: "🧪", description: "Các lệnh đang thử nghiệm" },
];

pub fn menu_group_by_name(name: &str) -> Option<&'static str> {
    match name {
        "id" | "infofb" => Some("info"),
        "card" | "getavt" | "getlink" | "getvd" | "getvoice" | "tiktok" | "afk" | "mybank" => Some("public"),
        "scl" | "lyric" => Some("music"),
        "noitu" | "ghepchu" => Some("game"),
        "autodown" | "autosend" | "stk" => Some("tools"),
        "anti" | "antinude" | "antirecall" | "antilink" | "antispam" | "autokick" => Some("anti"),
        "adduser" | "delmsg" => Some("manager"),
        "adc" | "admin" | "reloadconfig" | "restart" | "spam" | "spamsticker" | "theme" => Some("admin"),
        "bot" | "cmd" | "command" | "events" | "jobs" | "stats" | "status" | "mybot" | "style" | "add" | "prefix" | "setprefix" => Some("bot"),
        "girl" | "hon" | "noi" | "vdgirl" | "gif" | "meme" | "pin" => Some("hidden"),
        _ => None,
    }
}

pub fn menu_group_for_command(meta: &CommandMeta) -> Option<&'static str> {
    let name = meta.name;
    if name.is_empty() || name == "menu" {
        return None;
    }
    if let Some(slug) = menu_group_by_name(name) {
        return Some(slug);
    }
    let category = normalize_folder(meta.category);
    match category.as_str() {
        "game" => Some("game"),
        "tienich" => {
            if ["id", "infofb"].contains(&name) {
                Some("info")
            } else if ["card", "getavt", "getlink", "getvd", "getvoice", "tiktok"]
                .contains(&name)
            {
                Some("public")
            } else {
                Some("tools")
            }
        }
        "nhac" | "music" => Some("music"),
        "anti" => Some("anti"),
        "nhom" | "quanlynhom" | "group" | "groupmanagement" => {
            if ["anti", "antinude", "antirecall", "antilink", "antispam", "autokick"]
                .contains(&name)
            {
                Some("anti")
            } else {
                Some("manager")
            }
        }
        "hethong" => {
            if ["bot", "cmd", "command", "events", "jobs", "stats", "status", "prefix", "setprefix"]
                .contains(&name)
            {
                Some("bot")
            } else {
                Some("admin")
            }
        }
        "test" | "thunghiem" | "kiemthu" | "testing" => Some("test"),
        "giaitri" | "hanhdong" | "ai" | "khac" => Some("hidden"),
        _ => Some("hidden"),
    }
}

#[derive(Debug, Clone)]
pub struct MenuGroupCommands {
    pub group: MenuGroup,
    pub count: usize,
    pub commands: Vec<&'static CommandMeta>,
}

pub fn collect_menu_groups(is_admin: bool, is_support: bool) -> Vec<MenuGroupCommands> {
    let mut out: Vec<MenuGroupCommands> = Vec::new();
    for group in MENU_GROUPS {
        let mut commands: Vec<&'static CommandMeta> = COMMAND_REGISTRY
            .iter()
            .filter(|c| can_see(c.role, is_admin, is_support))
            .filter(|c| menu_group_for_command(c) == Some(group.slug))
            .collect();
        commands.sort_by(|a, b| a.name.cmp(b.name));
        if commands.is_empty() {
            continue;
        }
        out.push(MenuGroupCommands {
            group: *group,
            count: commands.len(),
            commands,
        });
    }
    out
}

pub fn cmd_list_text(prefix: &str, is_admin: bool, is_support: bool) -> String {
    let groups = collect_menu_groups(is_admin, is_support);
    let total: usize = groups.iter().map(|g| g.count).sum();
    let mut lines = vec!["JOHNTRAN · COMMAND CENTER".to_string()];
    for g in &groups {
        lines.push(format!(
            "📂 {} · {} lệnh · {}{}",
            g.group.name, g.count, prefix, g.group.slug
        ));
    }
    lines.push(String::new());
    lines.push(format!("Tổng: {total} lệnh"));
    lines.join("\n")
}
