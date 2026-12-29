# 0008. Kiểm tra ở máy trước, CI tối thiểu

**Trạng thái:** đã chốt

## Bối cảnh

Muốn giảm số lượt chạy trên GitHub và biết lỗi trước khi mở pull request, đồng thời giữ một tiêu chuẩn chung.

## Quyết định

Dùng lefthook: format khi commit, kiểm tra đầy đủ khi push. CI chỉ chạy trên pull request và chạy lại đúng những lệnh đó.

## Đánh đổi

- Được: phản hồi nhanh, ít tốn lượt chạy, một cấu hình cho cả JavaScript và Rust.
- Mất: push chậm hơn một chút. Hook bỏ qua được bằng `--no-verify`, nên không bỏ hẳn CI.
- Không chọn Husky vì cần thêm công cụ khác để chạy song song và lọc file.

## Xem lại khi

pre-push thường xuyên quá 2 phút.
