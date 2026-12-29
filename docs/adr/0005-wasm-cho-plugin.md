# 0005. WebAssembly cho plugin

**Trạng thái:** đã chốt về hướng, chi tiết ở P7

## Bối cảnh

Plugin phải bị giới hạn bộ nhớ, thời gian và quyền, chạy giống nhau trên ba hệ điều hành.

## Quyết định

Plugin là module WebAssembly chạy trong tiến trình Fudy, chỉ gọi được các hàm được cấp quyền.

## Đánh đổi

- Được: mặc định không có quyền gì; dừng được plugin treo; viết bằng nhiều ngôn ngữ; một file chạy trên mọi hệ.
- Mất: khó viết và gỡ lỗi hơn JavaScript; không vẽ giao diện tự do.
- Không chạy JavaScript trong webview vì nằm chung chỗ với giao diện, khó cách ly. Không dùng thư viện động (DLL) vì có toàn quyền như app.

## Xem lại khi

Bắt đầu P7: chọn giữa `wasmtime` và `extism`, và xem lại độ chín của component model.
