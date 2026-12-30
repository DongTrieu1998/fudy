# 0011. Phát hành tự động, app tự cập nhật

**Trạng thái:** đã chốt

## Bối cảnh

Người dùng thử cần nhận bản mới ngay từ P1 mà không phải tự tải lại. Làm tay từng bản dễ quên bước và dễ lộ khóa ký.

## Quyết định

- Số phiên bản nằm một chỗ, trong `apps/desktop/src-tauri/tauri.conf.json`. Khi `main` có số chưa phát hành, GitHub Actions tự build, thử trên máy ảo Windows rồi đăng lên GitHub Releases. Bước thử hỏng thì không phát hành.
- Chủ dự án đồng ý trước khi gộp số phiên bản mới. Từ đó không còn bước làm tay nào.
- App hỏi GitHub Releases mỗi 24 giờ, tắt được, và chỉ cài khi người dùng bấm.
- Phần build giữ khóa ký nhưng chỉ đọc repo; phần đăng bản phát hành ghi được repo nhưng không thấy khóa.

## Đánh đổi

- Được: mỗi bản đi qua đúng một đường, không phụ thuộc máy của ai. Không cần máy chủ riêng.
- Mất: gộp nhầm số phiên bản là phát hành thật. Bản đã phát hành không thu hồi được khỏi máy người dùng, chỉ dừng lan và ra bản vá.
- Mất: khóa ký hỏng hoặc thất lạc thì bản đã cài không tự cập nhật được nữa.
- Mất: khi tự kiểm tra, GitHub thấy địa chỉ IP của người dùng.

## Xem lại khi

Cần kênh thử nghiệm riêng, GitHub Releases không còn phù hợp, hoặc P0 kết luận không dùng Tauri.
