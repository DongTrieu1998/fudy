# 01. Sản phẩm

## Fudy là gì

Fudy dán note lên màn hình máy tính. Ghi trong vài giây, note nằm ngay chỗ cần nhìn, và hiện ra đúng lúc cần.

## Vấn đề cần giải quyết

- **Ý nghĩ trôi nhanh.** Mở app ghi chú, tìm sổ, tạo trang mới thường lâu hơn thời gian ý nghĩ còn ở trong đầu.
- **Ghi xong rồi quên.** Note nằm trong một app khác thì phải nhớ mở ra xem.
- **Note dán khắp nơi thì rối.** Note hiện mọi lúc sẽ che việc đang làm, rồi bị tắt hẳn.

## Người dùng

| Nhóm                  | Tình huống điển hình                                                  | Cần nhất                       |
| --------------------- | --------------------------------------------------------------------- | ------------------------------ |
| Nhân viên văn phòng   | Đối chiếu công nợ trong bảng tính, cần nhớ gọi khách nào              | Note theo ứng dụng, nhắc giờ   |
| Lập trình viên        | Giữ checklist việc đang làm cạnh trình soạn code, để AI cập nhật giúp | Phím tắt, checklist, MCP       |
| Người dùng cá nhân    | Danh sách mua đồ, ý tưởng, việc vặt trong ngày                        | Ghi nhanh, giao diện dễ chịu   |
| Người thích trang trí | Muốn góc làm việc có cá tính, làm và chia sẻ theme của mình           | Theme, item, công cụ tạo theme |

## Điểm khác biệt

1. **Note biết ngữ cảnh.** Gắn note vào một ứng dụng: mở ứng dụng đó thì note hiện, chuyển đi thì note ẩn.
2. **Ghi nhanh hiểu tiếng Việt.** Gõ `Gửi báo cáo 15h30 mai #việc` là có đủ giờ nhắc và nhãn.
3. **Cảm giác giấy thật.** Giấy nhám, góc cong, bóng mềm. Không bóng loáng như nhựa.
4. **AI dùng được, người dùng nắm quyền.** AI kết nối qua MCP, mặc định tắt, có nhật ký và hoàn tác.

## Nguyên tắc sản phẩm

Khi hai lựa chọn xung đột, nguyên tắc đứng trước thắng.

1. **Không bao giờ làm mất chữ của người dùng.**
2. **Dữ liệu là của người dùng.** Nằm trên máy họ, xuất ra được, không cần tài khoản, không thu thập dữ liệu sử dụng.
3. **Không làm phiền.** Note không cướp con trỏ, không che việc đang làm khi không được yêu cầu.
4. **Nhanh hơn giấy.** Mọi thao tác hằng ngày làm được bằng bàn phím.
5. **Ít mà hoàn thiện.** Thà thiếu một chức năng còn hơn có một chức năng nửa vời.

## Phạm vi

**Có trong tầm nhìn:** note nổi, ghi nhanh, nhắc giờ, note theo ứng dụng, theme và item cộng đồng, MCP, plugin, đồng bộ.

**Không làm:**

- Sổ ghi chú dài, wiki, liên kết hai chiều. Đã có nhiều app làm tốt.
- Quản lý dự án, giao việc, lịch nhóm. Các màn hình Plan, Workspace, Todo của Fudy cũ được bỏ hẳn; checklist và nhắc giờ thay thế.
- Quảng cáo, thu thập dữ liệu sử dụng, tài khoản bắt buộc.
- Mô hình AI gắn sẵn trong app. Người dùng tự mang AI của mình qua MCP.

## Bài học từ Fudy cũ

Bản cũ (C++/QML) có bốn lỗi thiết kế. Bản mới biến chúng thành yêu cầu bắt buộc.

| Lỗi ở bản cũ                                          | Yêu cầu ở bản mới                                                     |
| ----------------------------------------------------- | --------------------------------------------------------------------- |
| Database nằm cạnh file chạy, có nơi không ghi được    | [F-DATA-01](https://trello.com/c/Ukj2Mg9W): thư mục người dùng        |
| Chữ chỉ được lưu khi bấm đóng note                    | [F-NOTE-02](https://trello.com/c/dO0ZiAPH): tự lưu khi gõ             |
| "Delete All Items" xóa ngay, không hỏi, không lấy lại | [F-DATA-02](https://trello.com/c/x9xvBonX): mọi lần xóa hoàn tác được |
| Ngày trên note luôn là hôm nay                        | [F-DATA-01](https://trello.com/c/Ukj2Mg9W): lưu thời điểm tạo thật    |

## Thước đo thành công

Fudy không thu thập dữ liệu, nên đo bằng nhóm dùng thử và phản hồi công khai trên GitHub.

- Người mới tạo được note đầu tiên trong 30 giây mà không cần hướng dẫn.
- Trong nhóm dùng thử, ít nhất 6 trên 10 người còn dùng hằng ngày sau hai tuần.
- Không có báo cáo mất dữ liệu nào chưa xử lý khi phát hành.

## Thuật ngữ

| Từ             | Nghĩa                                                                             |
| -------------- | --------------------------------------------------------------------------------- |
| Note           | Một tờ giấy ghi chú, gồm tiêu đề, nội dung và các thuộc tính                      |
| Dán / Gỡ       | Cho note hiện trên màn hình / cất khỏi màn hình, note vẫn còn trong trang quản lý |
| Thu gọn        | Chỉ còn thanh tiêu đề, vẫn nằm trên màn hình                                      |
| Ghim trên cùng | Note luôn nằm trên cửa sổ khác                                                    |
| Lưu trữ        | Đã xong nhưng muốn giữ. Không hiện trong danh sách chính                          |
| Thùng rác      | Đã xóa, khôi phục được trong 30 ngày                                              |
| Ghi nhanh      | Ô nhập mở bằng phím tắt từ bất kỳ ứng dụng nào                                    |
| Trang quản lý  | Cửa sổ xem, tìm và sắp xếp mọi note                                               |
| Gói            | File `.fudypack` chứa theme hoặc item, chỉ có dữ liệu                             |
| Item           | Thứ thêm vào note: sticker, kiểu giấy, mẫu note                                   |
| Plugin         | Phần mở rộng có chạy code, trong sandbox. Có từ P7                                |
| MCP            | Model Context Protocol, chuẩn để AI dùng công cụ của app khác                     |
