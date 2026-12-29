# 0003. Nội dung note là Markdown rút gọn

**Trạng thái:** đã chốt

## Bối cảnh

Một note trộn chữ thường, việc cần làm, định dạng và ảnh. Nội dung phải xuất ra được, AI đọc và sửa được, và không phụ thuộc bộ soạn thảo nào.

## Quyết định

Lưu bằng một tập con Markdown: đoạn văn, đậm, nghiêng, gạch ngang, liên kết, danh sách việc, ảnh. Cú pháp ngoài tập này được giữ nguyên thành chữ.

## Đánh đổi

- Được: con người đọc được, tìm kiếm và so sánh đơn giản, đổi bộ soạn thảo không phải chuyển đổi dữ liệu, AI vốn quen Markdown.
- Mất: không có màu chữ hay bố cục phức tạp. Phải có bộ đọc và ghi khớp nhau, kiểm thử bằng cách đọc rồi ghi lại không đổi.
- Không lưu JSON riêng của bộ soạn thảo vì sẽ bị khóa vào thư viện đó.

## Xem lại khi

Có chức năng đã chốt mà Markdown không diễn tả được.
