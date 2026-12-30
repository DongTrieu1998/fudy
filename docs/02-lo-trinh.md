# 02. Lộ trình

Mỗi phase kết thúc khi đạt **điều kiện hoàn thành**, không theo ngày. Đặc tả từng chức năng nằm trên Trello, mở từ mục lục ở [03. Chức năng](03-chuc-nang.md).

## Tổng quan

| Phase | Tên                 | Phiên bản | Kết quả                                         |
| ----- | ------------------- | --------- | ----------------------------------------------- |
| P0    | Thử rủi ro          | không có  | Biết chắc cách dựng note nổi, có số đo          |
| P1    | Note lõi            | 0.1       | Tác giả tự dùng hằng ngày được                  |
| P2    | Dùng hằng ngày      | 0.5       | Nhóm dùng thử thay được Sticky Notes            |
| P3    | Windows 1.0         | 1.0       | Người lạ tự cài và dùng được                    |
| P4    | AI qua MCP          | 1.1       | AI đọc và ghi note, người dùng kiểm soát        |
| P5    | Theme và item       | 1.2       | Người không biết code làm và chia sẻ được theme |
| P6    | macOS và Linux      | 1.5       | Cùng bộ kiểm thử lõi với Windows                |
| P7    | Plugin code         | 2.0       | Thêm chức năng mà không đánh đổi an toàn        |
| P8    | Đồng bộ, điện thoại | 2.x       | Định hướng, chưa cam kết                        |

P4 và P5 độc lập với nhau, có thể đổi thứ tự. Các phase khác làm tuần tự.

**Quy tắc chung để đóng một phase**

- Mọi tiêu chí nghiệm thu của các chức năng trong phase đều đạt, có test hoặc checklist thử tay kèm theo.
- Không còn lỗi mức nghiêm trọng: mất dữ liệu, treo app, lỗ hổng bảo mật.
- Các chỉ tiêu hiệu năng ở [05. Yêu cầu công nghệ](05-yeu-cau-cong-nghe.md) vẫn đạt.
- Tài liệu khớp với những gì đã làm.

## P0. Thử rủi ro

**Đã xong ngày 30/12/2026.** Kết quả ở [báo cáo P0](10-bao-cao-p0.md). Vài phần của E-02 và E-05 chưa thử được, chuyển sang P1.

**Mục tiêu:** trả lời những câu hỏi có thể làm đổ cả kiến trúc, bằng code thử nghiệm sẽ bỏ đi.

**Thí nghiệm**

| Mã   | Câu hỏi                                                                         | Đo gì                                                 | Đạt khi                                                                                    |
| ---- | ------------------------------------------------------------------------------- | ----------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| E-01 | Mỗi note một cửa sổ, hay một lớp phủ trong suốt cho mỗi màn hình?               | RAM, CPU, thời gian mở với 1, 10, 30 note             | Một cách đạt chỉ tiêu ở tài liệu 05; ghi vào [ADR 0009](adr/0009-cach-dung-cua-so-note.md) |
| E-02 | Góc cong và bóng mềm có hiện đúng, vùng trong suốt có bấm xuyên qua được không? | Thử ở tỉ lệ 100%, 150%, 200%, hai màn hình khác tỉ lệ | Không viền lạ, bấm vào vùng bóng trúng cửa sổ bên dưới                                     |
| E-03 | Phím tắt mở ô ghi nhanh từ mọi ứng dụng có đủ nhanh không?                      | Từ lúc nhấn đến lúc gõ được, 50 lần                   | 95% số lần dưới 150 ms                                                                     |
| E-04 | Nhận biết ứng dụng đang mở mà không tốn CPU được không?                         | CPU khi nghỉ, độ trễ khi chuyển app                   | Dùng sự kiện hệ thống, không quét liên tục; trễ dưới 200 ms                                |
| E-05 | Gõ tiếng Việt bằng Unikey, EVKey và bàn phím Windows có đúng không?             | Telex và VNI, gõ nhanh, sửa giữa từ, trong checklist  | Không mất chữ, không lặp chữ, con trỏ không nhảy                                           |
| E-06 | Khung dự án có build và mở được cửa sổ trên macOS, Linux không?                 | Build trên GitHub Actions                             | Build được cả ba; ghi lại chỗ khác biệt                                                    |

**Kết quả cần đạt:** một bản báo cáo số đo, ADR 0009 chuyển từ "chờ" sang "đã chốt", các chỉ tiêu tạm ở tài liệu 05 được xác nhận hoặc sửa.

**Nếu không đạt:** E-01 hoặc E-02 hỏng ở cả hai cách thì dừng, xem lại [ADR 0001](adr/0001-tauri-react-rust.md) trước khi viết P1.

## P1. Note lõi

**Mục tiêu:** có một tờ note đáng tin và dễ chịu. Chưa cần nhiều chức năng.

**Chức năng**

- Note: F-NOTE-01, F-NOTE-02, F-NOTE-03, F-NOTE-04, F-NOTE-05, F-NOTE-06, F-NOTE-07, F-NOTE-08, F-NOTE-09, F-NOTE-10, F-NOTE-11
- Hệ thống: F-SYS-01, F-SYS-02, F-SYS-03
- Dữ liệu: F-DATA-01, F-DATA-02
- Phát hành: F-REL-01, F-REL-02, F-REL-04

**Thứ tự:** thử lớp phủ thứ hai của [ADR 0009](adr/0009-cach-dung-cua-so-note.md) và làm phần Phát hành trước, hai việc song song. Từ đó mỗi chức năng mới tới tay người dùng thử bằng một lần bấm cập nhật.

**Kết quả cần đạt:** tắt nguồn đột ngột khi đang gõ không mất quá một giây chữ cuối; khởi động lại thì mọi note về đúng chỗ.

**Điều kiện hoàn thành:** tác giả dùng thay công cụ ghi chú hiện tại trong 7 ngày liên tiếp mà không mất dữ liệu.

## P2. Dùng hằng ngày

**Mục tiêu:** đủ nhanh và đủ gọn để thay Sticky Notes.

**Chức năng**

- Ghi nhanh: F-CAP-01, F-CAP-02, F-CAP-03, F-CAP-04
- Nhắc giờ: F-REM-01, F-REM-02, F-REM-03
- Quản lý: F-MGR-01, F-MGR-02, F-MGR-03, F-MGR-04

**Kết quả cần đạt:** từ lúc nảy ra ý đến lúc note nằm trên màn hình dưới 5 giây; tìm được note cũ dưới 10 giây.

**Điều kiện hoàn thành:** 5 đến 10 người dùng thử trong hai tuần, đạt thước đo ở [01. Sản phẩm](01-san-pham.md#thước-đo-thành-công).

## P3. Windows 1.0

**Mục tiêu:** một sản phẩm người lạ tải về, cài và tin dùng được.

**Chức năng**

- Note: F-NOTE-12, F-NOTE-13
- Theo ứng dụng: F-CTX-01, F-CTX-02
- Cài đặt: F-SET-01, F-SET-02
- Dữ liệu: F-DATA-03, F-DATA-04
- Hệ thống và phát hành: F-SYS-04, F-REL-03, F-ACC-01

**Kết quả cần đạt:** cài đặt không cần quyền quản trị; cập nhật từ bản trước không mất dữ liệu; dùng được hoàn toàn bằng bàn phím.

**Điều kiện hoàn thành:** cài mới và nâng cấp đều chạy trên máy Windows 10 và Windows 11 sạch; đã diễn tập khôi phục từ bản sao lưu.

## P4. AI qua MCP

**Mục tiêu:** AI của người dùng tìm, tạo và sửa được note mà người dùng không mất quyền kiểm soát.

**Chức năng**

- F-MCP-01, F-MCP-02, F-MCP-03, F-MCP-04, F-MCP-05

**Kết quả cần đạt:** kết nối xong trong dưới hai phút theo hướng dẫn trong app; mọi thay đổi của AI đều xem lại và hoàn tác được.

**Điều kiện hoàn thành:** thử với ít nhất hai ứng dụng AI hỗ trợ MCP; bộ thử tấn công ở [08. MCP](08-mcp.md#thử-an-toàn) đạt.

## P5. Theme và item

**Mục tiêu:** cộng đồng tự làm đẹp Fudy.

**Chức năng**

- F-PACK-01, F-PACK-02, F-PACK-03, F-PACK-04, F-PACK-05, F-PACK-06

**Kết quả cần đạt:** một người không biết code làm được theme trong app, xuất ra file và người khác cài được.

**Điều kiện hoàn thành:** kho có ít nhất 5 theme và 3 bộ item, trong đó có gói do người ngoài đóng góp; bộ gói độc hại thử nghiệm bị từ chối hết.

## P6. macOS và Linux

**Mục tiêu:** cùng một Fudy trên ba hệ điều hành, nói rõ chỗ nào hệ điều hành không cho phép.

**Chức năng**

- F-PLAT-01, F-PLAT-02, F-PLAT-03

**Kết quả cần đạt:** bộ kiểm thử lõi chạy trên cả ba; có bảng khác biệt tính năng công khai.

**Điều kiện hoàn thành:** mỗi hệ có ít nhất 3 người dùng thử trong hai tuần.

## P7. Plugin code

**Mục tiêu:** cho phép thêm chức năng mới mà plugin xấu không hại được người dùng.

**Chức năng**

- F-PLUG-01, F-PLUG-02, F-PLUG-03

**Kết quả cần đạt:** plugin lỗi, treo hoặc cố đọc trộm đều bị chặn, app vẫn chạy.

**Điều kiện hoàn thành:** có 3 plugin mẫu dùng thật; có một lượt đánh giá bảo mật của người ngoài nhóm phát triển.

## P8. Đồng bộ và điện thoại

Chỉ là định hướng. Đặc tả chỉ viết sau khi có 2.0 và biết người dùng thật sự cần gì.

- **Đồng bộ:** ưu tiên cách không cần máy chủ riêng, ví dụ qua thư mục đám mây người dùng đã có, mã hóa đầu cuối.
- **Điện thoại:** iOS và Android không cho note nổi như máy tính, nên app điện thoại là nơi ghi nhanh, xem và nhắc giờ, kèm widget.
- **Chuẩn bị ngay từ P1:** ID không trùng giữa các máy, thời điểm sửa, dấu vết xóa. Xem [06. Kiến trúc](06-kien-truc.md#sẵn-sàng-cho-đồng-bộ).
