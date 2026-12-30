# Tài liệu Fudy

Nguồn tham chiếu chính cho mọi quyết định về Fudy. Đặc tả chi tiết từng chức năng nằm trên Trello, board [Fudy - Spec](https://trello.com/b/Sg7q8wCg/fudy-spec); tài liệu 03 là mục lục. Code và tài liệu lệch nhau là lỗi, phải sửa một trong hai.

## Thứ tự đọc

| Tài liệu                                           | Trả lời câu hỏi                                          |
| -------------------------------------------------- | -------------------------------------------------------- |
| [01. Sản phẩm](01-san-pham.md)                     | Fudy là gì, cho ai, không làm gì?                        |
| [02. Lộ trình](02-lo-trinh.md)                     | Làm theo thứ tự nào, khi nào một phase được coi là xong? |
| [03. Chức năng](03-chuc-nang.md)                   | Có những chức năng nào, đặc tả ở thẻ nào?                |
| [04. Thiết kế giao diện](04-thiet-ke-giao-dien.md) | Trông và phản hồi như thế nào?                           |
| [05. Yêu cầu công nghệ](05-yeu-cau-cong-nghe.md)   | Cần đạt chỉ tiêu gì, dùng công nghệ nào, vì sao?         |
| [06. Kiến trúc](06-kien-truc.md)                   | Các phần ghép với nhau thế nào?                          |
| [07. Gói mở rộng](07-goi-mo-rong.md)               | Theme, item và plugin hoạt động ra sao?                  |
| [08. MCP](08-mcp.md)                               | AI làm được gì, bị giới hạn thế nào?                     |
| [09. Quy ước code và git](09-quy-uoc-code.md)      | Viết code, commit, review theo chuẩn nào?                |
| [10. Báo cáo P0](10-bao-cao-p0.md)                 | Đã thử rủi ro nào, số đo ra sao?                         |
| [Quyết định kiến trúc](adr/README.md)              | Vì sao chọn thế này mà không phải thế khác?              |

## Mã tham chiếu

| Mã        | Là gì                                   | Nằm ở                         |
| --------- | --------------------------------------- | ----------------------------- |
| `P0`–`P8` | Phase                                   | 02                            |
| `E-01`    | Thí nghiệm ở P0                         | 02                            |
| `F-…`     | Chức năng, `/A1` là tiêu chí nghiệm thu | Thẻ trên Trello, mục lục ở 03 |
| `NFR-01`  | Yêu cầu phi chức năng                   | 05                            |
| `0001`    | Quyết định kiến trúc                    | adr                           |

## Khi sửa tài liệu

- Mọi thay đổi về thiết kế hoặc đặc tả đều có thẻ việc trên Trello trước, trừ khi chủ dự án sửa thẳng thẻ spec. Sửa ở đâu xem [bảng này](09-quy-uoc-code.md#đổi-thiết-kế-hoặc-đặc-tả).
- Thêm chức năng: tạo thẻ trên board Fudy - Spec theo mẫu ở 03, rồi thêm mã vào mục lục 03 và đúng phase ở 02.
- Đổi quyết định lớn: thêm ADR mới.
- Chạy `npm run docs:check` để bắt link hỏng và mã không khớp. Lệnh này cũng chạy khi push.
