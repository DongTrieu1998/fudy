//! The hand checks of P0: the one place that says what they are. The codes stay
//! the same, so that results can be compared between runs.

use serde::Serialize;

#[derive(Serialize)]
pub struct Item {
    pub code: &'static str,
    pub title: &'static str,
    pub help: &'static str,
}

#[derive(Serialize)]
pub struct Group {
    pub title: &'static str,
    pub items: &'static [Item],
}

/// What the typing boxes ask for. It holds every Vietnamese mark, and no word
/// with two accepted spellings, such as "thủy" and "thuỷ".
pub const SAMPLE: &str = "Chiều thứ Bảy, Thảo rủ em đi uống cà phê ở quán gần hồ; \
    trời đẹp, gió nhẹ, ai cũng vui vẻ, nghĩ kỹ rồi hẵng về.";

const fn item(code: &'static str, title: &'static str, help: &'static str) -> Item {
    Item { code, title, help }
}

pub const GROUPS: &[Group] = &[
    Group {
        title: "Hai lớp (FUDY-37)",
        items: &[
            item(
                "LOP-01",
                "App khác che được note bỏ ghim",
                "Mở 10 note, cách B hai lớp. Bấm sang app khác: note bỏ ghim (nút Ghim chưa bật) bị che, note ghim vẫn ở trên.",
            ),
            item(
                "LOP-02",
                "Bấm một note, cả nhóm nổi lên",
                "Để app khác che, rồi bấm vào một note bỏ ghim còn thấy. Mọi note bỏ ghim cùng nổi lên, vẫn dưới note ghim.",
            ),
            item(
                "LOP-03",
                "Bấm xuyên cả hai lớp",
                "Bấm vào chỗ trống và bóng note: trúng app dưới. Chỗ lớp ghim trống mà có note bỏ ghim: trúng note đó.",
            ),
            item(
                "LOP-04",
                "Không có ở thanh tác vụ và Alt+Tab",
                "Đang mở note, xem thanh tác vụ và giữ Alt+Tab. Không có cửa sổ note nào.",
            ),
            item(
                "LOP-05",
                "Win+D rồi quay lại",
                "Nhấn Win+D rồi Win+D lần nữa: đủ note. Nhấn Win+D, rồi mở một app từ thanh tác vụ: note ở ngoài cửa sổ app đó vẫn thấy.",
            ),
            item(
                "LOP-06",
                "Đổi ghim qua lại",
                "Bấm Ghim nhiều lần trên vài note, cả khi note nằm trên app khác. Note giữ chỗ, không nháy, không mất.",
            ),
            item(
                "LOP-07",
                "Kéo note bỏ ghim",
                "Kéo note bỏ ghim đi, thả, bấm vào chỗ mới và chỗ cũ. Note đi theo chuột, chỗ cũ bấm xuyên được.",
            ),
        ],
    },
    Group {
        title: "Gõ tiếng Việt (kiểm tra E-05: chữ có dấu)",
        items: &[
            item(
                "GO-01",
                "Unikey hoặc EVKey, kiểu Telex",
                "Gõ câu mẫu vào cả hai ô gõ thử. Đúng: không mất, không lặp chữ, con trỏ không nhảy.",
            ),
            item(
                "GO-02",
                "Kiểu VNI",
                "Đổi sang VNI rồi gõ lại câu mẫu vào hai ô.",
            ),
            item(
                "GO-03",
                "Bàn phím tiếng Việt của Windows",
                "Tắt Unikey, EVKey. Chọn bàn phím tiếng Việt của Windows rồi gõ câu mẫu.",
            ),
            item("GO-04", "Gõ nhanh", "Gõ câu mẫu nhanh hết sức, vài lần."),
            item(
                "GO-05",
                "Sửa giữa từ",
                "Đặt con trỏ giữa một từ đã gõ, đổi dấu hoặc thêm chữ. Con trỏ không được nhảy. Xong thì gõ lại câu mẫu cho khớp, vì sửa giữa từ làm đổi kết quả đã lưu.",
            ),
            item(
                "GO-06",
                "Gõ trong ô ghi nhanh",
                "Nhấn Ctrl+Alt+N rồi gõ tiếng Việt. Nhấn Esc khi từ đang gõ dở: ô ẩn, mở lại vẫn gõ đúng.",
            ),
        ],
    },
    Group {
        title: "Góc cong và bóng (kiểm tra E-02: viền note)",
        items: &[
            item(
                "GOC-01",
                "Ở tỉ lệ đang dùng",
                "Mở note trên nền sáng và nền tối. Đúng: góc cong mịn, không viền lạ, không nền đen.",
            ),
            item(
                "GOC-02",
                "Tỉ lệ 150%",
                "Đặt tỉ lệ màn hình 150%, mở lại app rồi xem note như trên.",
            ),
            item(
                "GOC-03",
                "Tỉ lệ 200%",
                "Đặt tỉ lệ 200%, mở lại app rồi xem note như trên.",
            ),
            item(
                "GOC-04",
                "Hai màn hình khác tỉ lệ",
                "Mở note khi cắm hai màn hình. Đúng: note trên cả hai đúng cỡ ngay khi mở.",
            ),
            item(
                "GOC-05",
                "Đổi tỉ lệ khi note đang mở",
                "Để note mở rồi đổi tỉ lệ màn hình. Note không vỡ, không nhòe, không biến mất.",
            ),
            item(
                "GOC-06",
                "Cỡ chữ hệ thống 150%",
                "Đặt cỡ chữ của Windows 150% rồi mở note. Xem chữ và giấy có bị cắt, tràn không.",
            ),
            item(
                "GOC-07",
                "Rút màn hình khi note đang mở",
                "Mở note trên màn hình phụ rồi rút dây. Máy vẫn bấm được, note đóng được.",
            ),
        ],
    },
    Group {
        title: "Bấm xuyên và kéo",
        items: &[
            item(
                "CHUOT-01",
                "Bấm vào bóng trúng app dưới",
                "Mở note đè lên app khác. Bấm vào bóng và chỗ trống quanh giấy: app dưới nhận cú bấm.",
            ),
            item(
                "CHUOT-02",
                "Rê qua mép giấy",
                "Rê chuột ra vào mép giấy, thử cả khi mở 30 note. Không nháy, chuột không giật.",
            ),
            item(
                "CHUOT-03",
                "Cách A: kéo lần đầu",
                "Mở note cách A, kéo ngay một note chưa được chọn. Note đi theo chuột.",
            ),
            item(
                "CHUOT-04",
                "Vẩy nhanh rồi thả",
                "Kéo note thật nhanh rồi thả. Note không dính theo chuột.",
            ),
            item(
                "CHUOT-05",
                "Win+Up rồi kéo",
                "Bấm vào note, nhấn Win+Up rồi kéo. Note không biến mất.",
            ),
            item(
                "CHUOT-06",
                "Cách B: Win+D, Win+L khi đang kéo",
                "Đang kéo thì nhấn Win+D (lần sau Win+L), thả chuột, quay lại. Vẫn bấm được mọi nơi.",
            ),
            item(
                "CHUOT-07",
                "Chạm hoặc bút",
                "Nếu máy có: chạm vào giấy và vào chỗ trống, kéo note. Không có thì để Chưa thử.",
            ),
            item(
                "CHUOT-08",
                "Mở 30 note khi đang gõ",
                "Bấm Mở note (30) rồi sang ngay Notepad gõ liên tục. Không mất phím.",
            ),
        ],
    },
    Group {
        title: "Ghi nhanh",
        items: &[
            item(
                "NHANH-01",
                "Trả bàn phím về app trước",
                "Mở 10 note, sang Notepad, nhấn Ctrl+Alt+N, gõ, nhấn Esc, gõ tiếp: chữ vào Notepad.",
            ),
            item(
                "NHANH-02",
                "Mở lại rồi gõ ngay",
                "Nhiều lần: Ctrl+Alt+N và gõ ngay, rồi Esc. Chữ đầu không mất, không thừa.",
            ),
            item(
                "NHANH-03",
                "Esc ngay sau khi mở note",
                "Bấm Mở note rồi nhấn Esc ngay. Mọi note đóng, không sót.",
            ),
        ],
    },
    Group {
        title: "App đang ở trên cùng",
        items: &[
            item(
                "APP-01",
                "Chuyển app",
                "Chuyển bằng chuột, Alt+Tab, thanh tác vụ, rồi quay lại Fudy. Tên app ở đầu cửa sổ đúng.",
            ),
            item(
                "APP-02",
                "App từ Store",
                "Mở Máy tính (lần đầu sau khi bật máy) rồi quay lại Fudy. Tên đúng là app Máy tính.",
            ),
            item(
                "APP-03",
                "Thu nhỏ hoặc đóng app",
                "Thu nhỏ rồi đóng app đang ở trên, quay lại Fudy. Tên hiện ra đúng.",
            ),
            item(
                "APP-04",
                "App chạy quyền quản trị",
                "Mở Task Manager rồi quay lại Fudy. Ra tên hoặc \"không đọc được tên\", không giữ tên cũ.",
            ),
        ],
    },
];
