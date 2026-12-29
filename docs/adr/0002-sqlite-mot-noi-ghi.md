# 0002. SQLite và một nơi ghi

**Trạng thái:** đã chốt

## Bối cảnh

Note phải sống sót khi tắt máy đột ngột, tìm nhanh trong hàng nghìn note, và dễ sao lưu. Giao diện, MCP và plugin đều có thể thay đổi note.

## Quyết định

Dùng SQLite trên máy. Chỉ tiến trình Fudy mở database; nơi khác gửi lệnh qua `fudy-core`.

## Đánh đổi

- Được: giao dịch an toàn, tìm toàn văn có sẵn, quyền và nhật ký đặt ở đúng một chỗ, không lo hai tiến trình ghi đè nhau.
- Mất: MCP cần Fudy đang chạy. Người dùng không sửa được note bằng trình soạn văn bản, nên có chức năng xuất Markdown.

## Xem lại khi

Làm đồng bộ ở P8 và thấy cần cách lưu khác.
