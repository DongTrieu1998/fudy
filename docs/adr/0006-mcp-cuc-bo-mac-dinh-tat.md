# 0006. MCP cục bộ, mặc định tắt

**Trạng thái:** đã chốt

## Bối cảnh

Người dùng muốn AI làm việc với note. Note có thể chứa thông tin riêng tư, và nội dung note có thể chứa câu lệnh lừa AI.

## Quyết định

MCP server chạy trên máy qua stdio, nói chuyện với Fudy bằng kênh nội bộ. Mặc định tắt, quyền đọc và ghi tách riêng, có note riêng tư, có nhật ký và hoàn tác, không có công cụ xóa hẳn. Không gắn sẵn mô hình AI nào.

## Đánh đổi

- Được: không cần máy chủ hay tài khoản, không mở cổng mạng, người dùng chọn AI của họ.
- Mất: ứng dụng AI chỉ chạy trên web không kết nối được. Quyền áp dụng chung cho mọi ứng dụng AI trên máy, vì không xác minh được danh tính của chúng.

## Xem lại khi

MCP có cách xác minh ứng dụng gọi, hoặc có nhu cầu rõ ràng về kết nối từ xa.
