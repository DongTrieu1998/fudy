# Thử rủi ro P0

Code thử nghiệm, sẽ bỏ đi sau P0. Hiện có khung app chạy được trên Windows, macOS, Linux (E-06) và hai cách dựng note nổi để so sánh ([lộ trình](../../docs/02-lo-trinh.md#p0-thử-rủi-ro)). Chưa có phép đo nào.

## Cách chạy

Cần Rust bản ổn định. Riêng Linux cần thêm gói hệ thống (tên trên Ubuntu): `libwebkit2gtk-4.1-dev`, `librsvg2-dev`.

```bash
cd spikes/p0/src-tauri
cargo run                                           # mở cửa sổ điều khiển
cargo run --release -- --scene windows --notes 10   # cách A, không có cửa sổ điều khiển
cargo run --release -- --scene overlay --notes 10   # cách B
cargo run --release -- --smoke                      # tự thoát khi giao diện đã hiện
cargo test
```

## Hai cách dựng note

- **A (`windows`):** mỗi note một cửa sổ trong suốt, không viền, không bóng của hệ điều hành, không lên thanh tác vụ, luôn nằm trên.
- **B (`overlay`):** mỗi màn hình có note thì có một lớp phủ trong suốt đúng bằng vùng làm việc (chừa thanh tác vụ), chứa các note của màn hình đó.

Hai cách dùng chung HTML, CSS, JS và chung cách xếp chỗ. `--notes` nhận từ 1 đến 30; note được chia lần lượt cho các màn hình.

**Đóng note:** nhấn Esc khi một note hoặc cửa sổ điều khiển đang nhận phím, hoặc bấm "Đóng note". Chạy bằng `--scene` thì đóng hết note là thoát app; cũng có thể đóng từng cửa sổ bằng Alt+F4, hoặc Ctrl+C ở terminal (bản release trên Windows không nhận Ctrl+C). Đóng cửa sổ điều khiển thì app thoát.

Esc chỉ có tác dụng khi note đang nhận phím đã tải xong. Trên Linux không GPU, với 30 note ở cách A, việc này có thể mất khoảng 20 s; cần kiểm tra lại trên Windows.

**Lưu ý với cách B:** chưa có bấm xuyên, nên lớp phủ **chặn mọi cú bấm xuống desktop** cho đến khi đóng note. Lỡ không thấy note nào: bấm vào màn hình một lần rồi nhấn Esc.

Khi mở note từ cửa sổ điều khiển, cửa sổ này được đưa lên trên note ở cả hai cách. Bấm vào note hay lớp phủ thì note hoặc lớp phủ đó có thể che lại nó; khi ấy nhấn Esc để đóng.

Nếu một cửa sổ note không vẽ được, app đóng mọi note, ghi lỗi ra stderr và báo ở cửa sổ điều khiển; chạy bằng `--scene` thì thoát với mã 1.

**Thời gian mở trên Linux không GPU không đại diện cho Windows.** Với 30 note, cách A mất 19,6 s, hoặc 8,3 s khi đặt `WEBKIT_DISABLE_DMABUF_RENDERER=1`; cách B mất 1,3 s.

**Giới hạn:**

- Cách B chưa kéo được note sang màn hình khác (note dừng ở mép); cách A kéo được.
- Cỡ chữ hệ thống 150% làm cách A cắt nội dung cửa sổ, cách B tràn mép phải màn hình. Phải đo ở E-02.
- Cách A: khi các note đè nhau, thứ tự chồng không cố định.
- Cách A: đóng giữa lúc đang mở mất 2 đến 5 giây trên máy không GPU.
- Cách A: app tự dời cửa sổ theo con trỏ, không dùng lệnh kéo của hệ điều hành, nên không có các tiện ích đi kèm lệnh đó (ví dụ hít vào cạnh màn hình). Kéo giữa hai màn hình khác tỉ lệ trên Windows, note có thể nhấp nháy hoặc lệch khỏi con trỏ ở ranh giới; độ mượt khi kéo cũng phải thử trên máy thật.
- Cách A: rê chuột tiếp trong vài mili giây sau khi thả thì note dừng lệch theo, đo được 10 đến 20 px. Kéo được note ra gần hết màn hình, chỉ còn vài px; bản thật phải giữ lại một phần.
- Linux không bật compositor thì vùng trong suốt hiện màu đen, với cách B là che cả màn hình.
- Wayland không cho app đọc vị trí con trỏ hay đặt vị trí cửa sổ, nên cách A không kéo được note và cách xếp chỗ của A có thể không đúng.

`--smoke` thoát với mã 0 khi mọi cửa sổ đã vẽ xong những gì nó chứa. Quá 30 giây thì thoát với mã 1. Tham số sai, kể cả số note ngoài 1 đến 30, thoát với mã 2. Linux không có màn hình thì thoát với mã 101; khi đó chạy qua `xvfb-run -a dbus-run-session --`. Thiếu `dbus-run-session`, GTK có thể đứng chờ dịch vụ `xdg-desktop-portal` hơn 30 giây trước khi mở cửa sổ.

Giao diện là HTML, CSS, JS tĩnh trong `ui/`, được nhúng vào file chạy lúc build. Kiểu giấy lấy từ [bản mẫu](../../design/prototype/index.html); `ui/grain.png` là vân nhám do đoạn vẽ của bản mẫu tạo ra, thu về 420 px.

## Khác biệt giữa ba hệ

| Điểm             | Windows                                            | macOS                            | Linux                                |
| ---------------- | -------------------------------------------------- | -------------------------------- | ------------------------------------ |
| Webview          | WebView2, máy phải có sẵn runtime                  | WKWebView của hệ điều hành       | WebKitGTK 4.1, cài thêm gói hệ thống |
| Biểu tượng       | `icons/icon.ico` nhúng vào file `.exe`             | Chưa có, vì chưa đóng gói `.app` | `icons/icon.png`                     |
| Chạy `--smoke`   | Bản release là app đồ họa, shell phải chờ nó thoát | Chạy thẳng                       | Cần màn hình, CI dùng `xvfb-run`     |
| Kiểm tra trên CI | clippy, test, build, mở cửa sổ, tải lên file chạy  | build, mở cửa sổ                 | fmt, clippy, test, build, mở cửa sổ  |

Bản release trên Windows không in được thông báo lỗi ra cửa sổ lệnh; dựa vào mã thoát.
