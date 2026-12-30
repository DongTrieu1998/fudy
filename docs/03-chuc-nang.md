# 03. Chức năng

Đặc tả của từng chức năng nằm trên Trello, board [Fudy - Spec](https://trello.com/b/Sg7q8wCg/fudy-spec), mỗi chức năng một thẻ. Tài liệu này là mục lục: bấm vào mã để mở thẻ. Board đang để riêng tư.

## Cách đọc

- Mã `F-NHÓM-số` cố định vĩnh viễn. Bỏ chức năng thì ghi `đã bỏ` ở cột Phase và trong thẻ, gỡ mã khỏi lộ trình, không dùng lại mã.
- Tiêu chí nghiệm thu nằm trong mô tả thẻ, đánh số A1, A2… Test và commit trỏ về tiêu chí theo dạng `F-NOTE-03/A2`.
- Hành vi trong thẻ thắng Penpot và [bản mẫu](../design/prototype/index.html) nếu khác nhau. Các chỗ khác được liệt kê ở [cuối tài liệu](#khác-biệt-so-với-bản-mẫu).

## Cách sửa

- **Đổi hành vi hoặc tiêu chí:** sửa mô tả thẻ, rồi bình luận trên thẻ: đổi gì, vì sao, thẻ `FUDY` nào. Không đánh số lại tiêu chí đã có test.
- **Thêm, bỏ, đổi tên hoặc đổi phase:** sửa thẻ, bảng dưới đây và [lộ trình](02-lo-trinh.md) trong cùng một thẻ việc. `npm run docs:check` bắt được chỗ lệch giữa hai tài liệu, nhưng không đọc được Trello.
- **Mẫu thẻ:** phase và phụ thuộc, mô tả, trường hợp biên, nghiệm thu.

## Note

| Mã                                         | Tên                    | Phase |
| ------------------------------------------ | ---------------------- | ----- |
| [F-NOTE-01](https://trello.com/c/GPozoYyj) | Note nổi trên màn hình | P1    |
| [F-NOTE-02](https://trello.com/c/dO0ZiAPH) | Soạn và tự lưu         | P1    |
| [F-NOTE-03](https://trello.com/c/U1tOF2Xk) | Di chuyển và hít mép   | P1    |
| [F-NOTE-04](https://trello.com/c/4lj7N9nb) | Kích thước             | P1    |
| [F-NOTE-05](https://trello.com/c/yOEqf8Te) | Màu giấy               | P1    |
| [F-NOTE-06](https://trello.com/c/lHL7UWv1) | Ghim trên cùng         | P1    |
| [F-NOTE-07](https://trello.com/c/YdUnxyJ7) | Thu gọn                | P1    |
| [F-NOTE-08](https://trello.com/c/IxeE89p1) | Checklist              | P1    |
| [F-NOTE-09](https://trello.com/c/qLKEpwz8) | Độ mờ                  | P1    |
| [F-NOTE-10](https://trello.com/c/G00LoTx7) | Gỡ khỏi màn hình       | P1    |
| [F-NOTE-11](https://trello.com/c/TtmAR0vp) | Chất giấy              | P1    |
| [F-NOTE-12](https://trello.com/c/Y9TuatkN) | Định dạng chữ          | P3    |
| [F-NOTE-13](https://trello.com/c/uhsVLafP) | Ảnh trong note         | P3    |

## Ghi nhanh

| Mã                                        | Tên                             | Phase |
| ----------------------------------------- | ------------------------------- | ----- |
| [F-CAP-01](https://trello.com/c/GlI5N5s4) | Ô ghi nhanh                     | P2    |
| [F-CAP-02](https://trello.com/c/QuP1l1Xt) | Hiểu giờ nhắc                   | P2    |
| [F-CAP-03](https://trello.com/c/oaigbOe6) | Nhãn và checklist khi ghi nhanh | P2    |
| [F-CAP-04](https://trello.com/c/Jca7XnSS) | Đổi phím tắt                    | P2    |

## Nhắc giờ

| Mã                                        | Tên                 | Phase |
| ----------------------------------------- | ------------------- | ----- |
| [F-REM-01](https://trello.com/c/cXUYcr4p) | Đặt nhắc            | P2    |
| [F-REM-02](https://trello.com/c/yvjmn6tg) | Đến giờ             | P2    |
| [F-REM-03](https://trello.com/c/tgGbO9kH) | Hoãn và nhắc bị nhỡ | P2    |

## Quản lý

| Mã                                        | Tên                  | Phase |
| ----------------------------------------- | -------------------- | ----- |
| [F-MGR-01](https://trello.com/c/NqDVp2Vd) | Trang quản lý        | P2    |
| [F-MGR-02](https://trello.com/c/Mismv2lw) | Tìm kiếm             | P2    |
| [F-MGR-03](https://trello.com/c/HXBU2QoY) | Nhãn                 | P2    |
| [F-MGR-04](https://trello.com/c/FNXJEmbG) | Lưu trữ và thùng rác | P2    |

## Note theo ứng dụng

| Mã                                        | Tên                | Phase |
| ----------------------------------------- | ------------------ | ----- |
| [F-CTX-01](https://trello.com/c/m7Op7HsA) | Hiện theo ứng dụng | P3    |
| [F-CTX-02](https://trello.com/c/Zwf3dga9) | Chọn ứng dụng      | P3    |

## Cài đặt

| Mã                                        | Tên       | Phase |
| ----------------------------------------- | --------- | ----- |
| [F-SET-01](https://trello.com/c/qgLK69SO) | Sáng, tối | P3    |
| [F-SET-02](https://trello.com/c/JPPokRAm) | Ngôn ngữ  | P3    |

## Dữ liệu

| Mã                                         | Tên                  | Phase |
| ------------------------------------------ | -------------------- | ----- |
| [F-DATA-01](https://trello.com/c/Ukj2Mg9W) | Lưu trên máy         | P1    |
| [F-DATA-02](https://trello.com/c/x9xvBonX) | Hoàn tác khi xóa     | P1    |
| [F-DATA-03](https://trello.com/c/6kVLY0LX) | Sao lưu và khôi phục | P3    |
| [F-DATA-04](https://trello.com/c/D6kDYX9B) | Xuất dữ liệu         | P3    |

## Hệ thống

| Mã                                        | Tên                             | Phase |
| ----------------------------------------- | ------------------------------- | ----- |
| [F-SYS-01](https://trello.com/c/qXXXJ0ri) | Khay hệ thống và một phiên chạy | P1    |
| [F-SYS-02](https://trello.com/c/9bJSDjw7) | Ẩn, hiện tất cả                 | P1    |
| [F-SYS-03](https://trello.com/c/AEcgqXe8) | Nhiều màn hình                  | P1    |
| [F-SYS-04](https://trello.com/c/Yl58L5pS) | Chạy cùng máy                   | P3    |

## Phát hành

| Mã                                        | Tên               | Phase |
| ----------------------------------------- | ----------------- | ----- |
| [F-REL-01](https://trello.com/c/881MEmoZ) | Bộ cài Windows    | P1    |
| [F-REL-02](https://trello.com/c/m0JpGfk4) | Tự cập nhật       | P1    |
| [F-REL-03](https://trello.com/c/BEZoCE99) | Lần chạy đầu      | P3    |
| [F-REL-04](https://trello.com/c/zBucEk3b) | Phát hành tự động | P1    |
| [F-ACC-01](https://trello.com/c/ytwCTsdZ) | Tiếp cận          | P3    |

## AI qua MCP

Danh sách công cụ và mô hình an toàn ở [08. MCP](08-mcp.md).

| Mã                                        | Tên                    | Phase |
| ----------------------------------------- | ---------------------- | ----- |
| [F-MCP-01](https://trello.com/c/ioXDb9v7) | Bật và kết nối         | P4    |
| [F-MCP-02](https://trello.com/c/xLmBOQFo) | AI đọc note            | P4    |
| [F-MCP-03](https://trello.com/c/XAN4kPdt) | AI ghi note            | P4    |
| [F-MCP-04](https://trello.com/c/7X9Sj4ec) | Quyền và note riêng tư | P4    |
| [F-MCP-05](https://trello.com/c/f2MC6eZN) | Nhật ký và hoàn tác    | P4    |

## Gói mở rộng

Định dạng và quy tắc kiểm tra ở [07. Gói mở rộng](07-goi-mo-rong.md).

| Mã                                         | Tên                 | Phase |
| ------------------------------------------ | ------------------- | ----- |
| [F-PACK-01](https://trello.com/c/Mkp52Aef) | Đọc và kiểm tra gói | P5    |
| [F-PACK-02](https://trello.com/c/7dPZYepg) | Theme               | P5    |
| [F-PACK-03](https://trello.com/c/ocAGg9MC) | Item                | P5    |
| [F-PACK-04](https://trello.com/c/G7UdKEZe) | Cài và gỡ           | P5    |
| [F-PACK-05](https://trello.com/c/SuxxgoM2) | Kho cộng đồng       | P5    |
| [F-PACK-06](https://trello.com/c/4t2VWfLn) | Tạo theme trong app | P5    |

## Nền tảng

| Mã                                         | Tên           | Phase |
| ------------------------------------------ | ------------- | ----- |
| [F-PLAT-01](https://trello.com/c/wsVL6TSH) | macOS         | P6    |
| [F-PLAT-02](https://trello.com/c/84RWAP3H) | Linux X11     | P6    |
| [F-PLAT-03](https://trello.com/c/w7xwzzR8) | Linux Wayland | P6    |

## Plugin code

| Mã                                         | Tên               | Phase |
| ------------------------------------------ | ----------------- | ----- |
| [F-PLUG-01](https://trello.com/c/OnVvgPBG) | Sandbox           | P7    |
| [F-PLUG-02](https://trello.com/c/VfCUuoQn) | Quyền             | P7    |
| [F-PLUG-03](https://trello.com/c/7XwnkDbo) | API và bộ công cụ | P7    |

## Khác biệt so với bản mẫu

[Bản mẫu](../design/prototype/index.html) dùng để chốt giao diện và cảm giác, chạy trong trình duyệt nên khác bản thật ở các điểm sau.

| Bản mẫu                                               | Bản thật                                                           |
| ----------------------------------------------------- | ------------------------------------------------------------------ |
| Phím đơn N, M, H                                      | Tổ hợp phím toàn hệ thống, đổi được (F-CAP-01, F-SYS-02, F-CAP-04) |
| Note là văn bản hoặc checklist                        | Trộn được trong một note (F-NOTE-08)                               |
| Chỉ hiểu giờ dạng `15h30`, `15:30`, có thể thêm "mai" | Đủ bảng ở F-CAP-02                                                 |
| Hai ứng dụng giả lập                                  | Mọi ứng dụng trên máy (F-CTX-02)                                   |
| Bấm Xong thì xóa giờ nhắc và mở rộng note             | Note về trạng thái trước khi nhắc (F-REM-02)                       |
| Xóa hẳn không hỏi, có nút hoàn tác                    | Phải xác nhận (F-MGR-04)                                           |
| Chưa có định dạng chữ, ảnh, tiếng Anh, sao lưu        | F-NOTE-12, F-NOTE-13, F-SET-02, F-DATA-03                          |
| Nút "Khôi phục dữ liệu mẫu", "Thử nhắc sau 5 giây"    | Không có, chỉ phục vụ trình diễn                                   |
