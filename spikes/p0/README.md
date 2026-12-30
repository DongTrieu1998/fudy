# Thử rủi ro P0

Code thử nghiệm, sẽ bỏ đi sau P0. Hiện mới có khung: một cửa sổ Tauri 2 mở được trên Windows, macOS và Linux (thí nghiệm E-06 trong [lộ trình](../../docs/02-lo-trinh.md#p0-thử-rủi-ro)). Chưa có phép đo nào.

## Cách chạy

Cần Rust bản ổn định. Riêng Linux cần thêm gói hệ thống (tên trên Ubuntu): `libwebkit2gtk-4.1-dev`, `librsvg2-dev`.

```bash
cd spikes/p0/src-tauri
cargo run                        # mở cửa sổ
cargo run --release -- --smoke   # mở cửa sổ rồi tự thoát khi giao diện đã hiện
cargo test
```

`--smoke` thoát với mã 0 khi giao diện báo đã tải và đã vẽ. Quá 30 giây mà chưa thấy thì thoát với mã 1. Tham số lạ thoát với mã 2. Linux không có màn hình thì thoát với mã 101; khi đó chạy qua `xvfb-run -a dbus-run-session --`. Thiếu `dbus-run-session`, GTK có thể đứng chờ dịch vụ `xdg-desktop-portal` hơn 30 giây trước khi mở cửa sổ.

Giao diện là HTML, CSS, JS tĩnh trong `ui/`, được nhúng vào file chạy lúc build.

## Khác biệt giữa ba hệ

| Điểm             | Windows                                            | macOS                            | Linux                                |
| ---------------- | -------------------------------------------------- | -------------------------------- | ------------------------------------ |
| Webview          | WebView2, máy phải có sẵn runtime                  | WKWebView của hệ điều hành       | WebKitGTK 4.1, cài thêm gói hệ thống |
| Biểu tượng       | `icons/icon.ico` nhúng vào file `.exe`             | Chưa có, vì chưa đóng gói `.app` | `icons/icon.png`                     |
| Chạy `--smoke`   | Bản release là app đồ họa, shell phải chờ nó thoát | Chạy thẳng                       | Cần màn hình, CI dùng `xvfb-run`     |
| Kiểm tra trên CI | clippy, test, build, mở cửa sổ, tải lên file chạy  | build, mở cửa sổ                 | fmt, clippy, test, build, mở cửa sổ  |

Bản release trên Windows không in được thông báo lỗi ra cửa sổ lệnh; dựa vào mã thoát.
