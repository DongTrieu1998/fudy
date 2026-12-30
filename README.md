# Fudy

Dán note lên màn hình máy tính. Ghi trong vài giây, note hiện đúng lúc cần.

> **Trạng thái:** đang thiết kế, chưa có bản cài đặt. [P0, thử rủi ro](docs/10-bao-cao-p0.md) đã xong. Bước tiếp theo là [P1, note lõi](docs/02-lo-trinh.md#p1-note-lõi).

## Fudy sẽ có gì

- **Note như giấy thật**, nổi trên màn hình, kéo thả và hít mép.
- **Ghi nhanh hiểu tiếng Việt:** gõ `Gửi báo cáo 15h30 mai #việc` là có đủ giờ nhắc và nhãn.
- **Note theo ứng dụng:** mở bảng tính thì note của bảng tính hiện ra.
- **Dùng được với AI** qua MCP, mặc định tắt, người dùng nắm quyền.
- **Theme và item** do cộng đồng làm.
- **Dữ liệu nằm trên máy bạn.** Không tài khoản, không theo dõi.

Bản 1.0 dành cho Windows, sau đó đến macOS và Linux.

## Xem thử giao diện

Tải repo rồi mở [`design/prototype/index.html`](design/prototype/index.html) bằng trình duyệt. Đây là bản mẫu ban đầu để xem chuyển động, không phải app thật. Thiết kế hiện hành nằm trên Penpot.

## Tài liệu

Bắt đầu từ [docs](docs/README.md): sản phẩm, lộ trình, chức năng, công nghệ và kiến trúc.

## Phát triển

Cần Node.js 22 trở lên.

```bash
npm install      # cài công cụ và git hook
npm run verify   # kiểm tra định dạng và tài liệu
```

Đọc [quy ước code và git](docs/09-quy-uoc-code.md) trước khi commit.

## Giấy phép

[MIT](LICENSE)
