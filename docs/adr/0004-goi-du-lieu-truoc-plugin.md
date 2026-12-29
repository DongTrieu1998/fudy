# 0004. Gói dữ liệu trước, plugin code sau

**Trạng thái:** đã chốt

## Bối cảnh

Người dùng muốn tải theme và item. Phần lớn nhu cầu này không cần chạy code. Chạy code của người lạ cạnh ghi chú riêng tư là rủi ro lớn.

## Quyết định

P5 chỉ có gói dữ liệu, theo schema chặt, không có CSS hay script tự do. Plugin chạy code đến ở P7 với cơ chế riêng.

## Đánh đổi

- Được: kiểm tra gói được bằng máy; mở kho cộng đồng sớm; theme không vỡ khi app đổi cấu trúc giao diện.
- Mất: theme chỉ đổi được những gì Fudy cho phép. Yêu cầu mới phải thêm khóa vào schema.

## Xem lại khi

Nhiều người làm theme cùng vướng một giới hạn mà thêm khóa không giải quyết được.
