//! Crate tối thiểu cho rent-web standalone.
//!
//! Chỉ chứa hai phần website thật sự dùng:
//! - `rent`: bản ghi/gói thuê dùng chung format dữ liệu với bot.
//! - `admin`: registry + nhóm menu tĩnh để trang Danh mục lệnh hiển thị.
//!
//! Logic chạy lệnh của bot không nằm trong gói này.

pub mod admin;
pub mod rent;
