# Fudy

Dán note lên màn hình máy tính. Ghi trong vài giây, note hiện đúng lúc cần.

> **Trạng thái:** đang làm [P1, note lõi](docs/02-lo-trinh.md#p1-note-lõi), chưa có bản cài đặt. App đã tạo được note từ khay hệ thống, lưu chữ và mở lại đúng chỗ; chưa có trình soạn thảo đầy đủ. [P0, thử rủi ro](docs/10-bao-cao-p0.md) đã xong.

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

Cần Node.js 22.22.2 trở lên (nhánh 22) hoặc 24.15 trở lên (nhánh 24), Rust bản ổn định và [các gói Tauri cần](https://v2.tauri.app/start/prerequisites/) cho hệ điều hành của bạn.

```bash
npm install             # cài công cụ và git hook
npm run app -- dev      # chạy app, mở từ biểu tượng ở khay hệ thống
npm run app -- build    # build bộ cài Windows vào target/release/bundle/nsis/
npm run types           # sinh lại kiểu TypeScript sau khi đổi kiểu ở Rust
npm run verify          # toàn bộ kiểm tra
npm run verify:web      # chỉ định dạng, tài liệu, ESLint, kiểu, test giao diện
npm run verify:rust     # chỉ rustfmt, clippy, test Rust
```

Đọc [quy ước code và git](docs/09-quy-uoc-code.md) trước khi commit.

## Giấy phép

[MIT](LICENSE)
