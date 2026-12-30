# 03. Chức năng

## Cách đọc

- Mã `F-NHÓM-số` cố định vĩnh viễn. Bỏ chức năng thì ghi "đã bỏ", không dùng lại mã.
- Tiêu chí nghiệm thu đánh số A1, A2… Test và commit trỏ về tiêu chí theo dạng `F-NOTE-03/A2`.
- Hành vi ở đây thắng Penpot và [bản mẫu](../design/prototype/index.html) nếu khác nhau. Các chỗ khác được liệt kê ở [cuối tài liệu](#khác-biệt-so-với-bản-mẫu).

## Note

### F-NOTE-01 Note nổi trên màn hình

**Phase:** P1 · **Phụ thuộc:** không

Tạo một tờ note không viền, nằm trên màn hình như tờ giấy dán. Note mới xuất hiện ở màn hình đang có con trỏ, xếp lệch nhau để không đè khít, màu xoay vòng theo thứ tự ở [04](04-thiet-ke-giao-dien.md#màu-giấy).

**Trường hợp biên:** note không hiện trong thanh tác vụ hay danh sách Alt+Tab. Mở lại app không được làm note cướp con trỏ của ứng dụng đang dùng.

**Nghiệm thu**

- A1. Từ lệnh tạo đến lúc note hiện và gõ được dưới 200 ms.
- A2. Khởi động lại app, mọi note đang dán về đúng vị trí, kích thước và trạng thái.
- A3. Mở app với 10 note đang dán, ứng dụng đang dùng vẫn giữ con trỏ.
- A4. Bấm vào vùng bóng quanh note thì trúng cửa sổ bên dưới.

### F-NOTE-02 Soạn và tự lưu

**Phase:** P1 · **Phụ thuộc:** F-DATA-01

Tiêu đề một dòng và nội dung nhiều dòng. Không có nút Lưu. App ghi xuống đĩa 300 ms sau lần gõ cuối, và ít nhất mỗi giây một lần khi gõ liên tục. Ctrl+Z hoàn tác trong phiên soạn.

**Trường hợp biên:** đang gõ dở bộ gõ tiếng Việt thì không lưu chữ tạm. Ghi đĩa lỗi thì giữ nguyên chữ trên note, báo lỗi và thử lại.

**Nghiệm thu**

- A1. Tắt cưỡng bức tiến trình khi đang gõ, mở lại mất nhiều nhất một giây chữ cuối.
- A2. Gõ Telex và VNI bằng Unikey, EVKey và bàn phím Windows đều đúng chữ.
- A3. Khi đĩa đầy, chữ vẫn còn trên note và người dùng thấy thông báo nói rõ lý do.
- A4. Dán văn bản từ web chỉ lấy phần định dạng Fudy hỗ trợ.

### F-NOTE-03 Di chuyển và hít mép

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Kéo bằng thanh tiêu đề. Thả cách mép màn hình dưới 28 px thì note hít sát mép. Giữ Alt khi thả để không hít. Có thể di chuyển bằng phím mũi tên khi note đang ở chế độ di chuyển.

**Trường hợp biên:** vùng làm việc không tính thanh tác vụ. Note không bao giờ nằm hoàn toàn ngoài màn hình.

**Nghiệm thu**

- A1. Thả cách mép 27 px thì hít, 29 px thì không.
- A2. Kéo mượt ở tần số quét của màn hình, không thấy note chạy sau con trỏ.
- A3. Kéo sang màn hình có tỉ lệ khác, note giữ kích thước nhìn thấy và không mờ chữ.

### F-NOTE-04 Kích thước

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Mặc định chiều cao tự ôm theo nội dung. Kéo góc dưới bên phải để đặt kích thước cố định, khi đó nội dung dài sẽ cuộn. Nhấn đúp vào góc để quay về tự động. Nhỏ nhất 180 × 96 px, lớn nhất bằng vùng làm việc.

**Nghiệm thu**

- A1. Thêm hoặc xóa dòng ở chế độ tự động, note đổi chiều cao và không để thừa khoảng trống.
- A2. Nội dung dài hơn vùng làm việc thì cuộn bên trong note.
- A3. Nhấn đúp vào góc đưa note về chiều cao tự động.

### F-NOTE-05 Màu giấy

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Năm màu pastel cố định, dùng chung cho chế độ sáng và tối. Chữ trên giấy luôn tối màu.

**Nghiệm thu**

- A1. Đổi màu có hiệu lực ngay, không mất con trỏ đang soạn.
- A2. Năm note tạo liên tiếp có năm màu khác nhau.
- A3. Tương phản chữ trên mọi màu giấy từ 4,5:1 trở lên.

### F-NOTE-06 Ghim trên cùng

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Bật thì note nằm trên cửa sổ khác. Tắt thì note cư xử như cửa sổ thường. Mặc định bật.

**Trường hợp biên:** khi có ứng dụng toàn màn hình (trình chiếu, game, phim), note tự ẩn. Tắt được trong cài đặt.

**Nghiệm thu**

- A1. Note ghim vẫn thấy khi mở ứng dụng phóng to; note không ghim bị che.
- A2. Vào chế độ trình chiếu toàn màn hình, không note nào hiện; thoát ra thì hiện lại.

### F-NOTE-07 Thu gọn

**Phase:** P1 · **Phụ thuộc:** F-NOTE-04

Thu note còn thanh tiêu đề. Mở lại đúng kích thước cũ.

**Nghiệm thu**

- A1. Thu gọn rồi mở lại, kích thước và vị trí cuộn không đổi.
- A2. Note không có tiêu đề hiện dòng nội dung đầu tiên khi thu gọn.

### F-NOTE-08 Checklist

**Phase:** P1 · **Phụ thuộc:** F-NOTE-02

Một dòng bất kỳ có thể là việc cần làm. Gõ `- ` hoặc `[] ` đầu dòng để tạo. Enter thêm việc mới, Enter ở việc trống thì thoát checklist, Backspace ở đầu việc trống thì xóa việc. Chữ thường và checklist trộn được trong một note.

**Nghiệm thu**

- A1. Đánh dấu xong thì gạch ngang chữ và lưu ngay.
- A2. Đổi văn bản thành checklist rồi đổi ngược lại không mất chữ.
- A3. Tạo, đánh dấu và xóa việc đều làm được chỉ bằng bàn phím.

### F-NOTE-09 Độ mờ

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Chỉnh từ 35% đến 100% cho từng note. Khi đưa con trỏ vào hoặc đang soạn, note hiện rõ 100%.

**Nghiệm thu**

- A1. Note mờ hiện rõ khi rê chuột vào và mờ lại khi rời ra.
- A2. Không đặt được dưới 35%.

### F-NOTE-10 Gỡ khỏi màn hình

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Nút × cất note khỏi màn hình, **không xóa**. Lần đầu bấm, app giải thích note còn ở trang quản lý. Trước khi có trang quản lý (P2), khay hệ thống có danh sách note đã gỡ.

**Nghiệm thu**

- A1. Gỡ rồi dán lại, nội dung, vị trí và thuộc tính không đổi.
- A2. Có nút Hoàn tác trong 5 giây sau khi gỡ.

### F-NOTE-11 Chất giấy

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Giấy nhám, góc dưới bên phải cong, bóng mềm, theo [04](04-thiet-ke-giao-dien.md#chất-giấy). Góc nhấc nhẹ khi rê chuột và nhấc rõ khi đang kéo.

**Nghiệm thu**

- A1. Hình tờ giấy sắc nét ở tỉ lệ 100% đến 300% và ở mọi kích thước note.
- A2. Khi hệ điều hành bật giảm chuyển động, góc giấy đổi trạng thái ngay, không có hoạt ảnh.
- A3. Vẽ giấy không làm việc kéo note tụt dưới tần số quét màn hình trên máy tham chiếu.

### F-NOTE-12 Định dạng chữ

**Phase:** P3 · **Phụ thuộc:** F-NOTE-02

Đậm, nghiêng, gạch ngang, liên kết. Phím tắt quen thuộc (Ctrl+B, Ctrl+I) và cú pháp Markdown khi gõ. Bấm liên kết khi giữ Ctrl để mở trình duyệt.

**Nghiệm thu**

- A1. Lưu rồi mở lại, định dạng giữ nguyên.
- A2. Chỉ mở liên kết `http`, `https` và `mailto`; loại khác bị bỏ qua.

### F-NOTE-13 Ảnh trong note

**Phase:** P3 · **Phụ thuộc:** F-NOTE-02, F-DATA-01

Dán ảnh từ bộ nhớ tạm hoặc kéo file vào note. Nhận PNG, JPEG, WebP, GIF. Ảnh lớn hơn 2048 px mỗi chiều được thu nhỏ, xóa thông tin vị trí chụp.

**Nghiệm thu**

- A1. Chụp màn hình rồi Ctrl+V thì ảnh nằm trong note.
- A2. File ảnh lưu ra không còn tọa độ GPS.
- A3. File trên 20 MB hoặc sai định dạng bị từ chối kèm lý do.
- A4. Ảnh không còn note nào dùng được dọn sau khi thùng rác được dọn.

## Ghi nhanh

### F-CAP-01 Ô ghi nhanh

**Phase:** P2 · **Phụ thuộc:** F-NOTE-01

Phím tắt toàn hệ thống mở ô nhập giữa màn hình đang có con trỏ. Mặc định `Ctrl+Alt+N`. Enter để dán note, Shift+Enter xuống dòng, Esc để đóng. Dòng đầu là tiêu đề, phần sau là nội dung.

**Trường hợp biên:** Esc khi đã có chữ thì giữ bản nháp cho lần mở sau.

**Nghiệm thu**

- A1. Từ lúc nhấn phím đến lúc gõ được dưới 150 ms ở 95% số lần.
- A2. Đóng ô nhập thì con trỏ về đúng ứng dụng trước đó.
- A3. Bản nháp còn nguyên sau khi đóng bằng Esc và mở lại.

### F-CAP-02 Hiểu giờ nhắc

**Phase:** P2 · **Phụ thuộc:** F-CAP-01, F-REM-01

Nhận ra thời gian trong câu, hiện ngay bên dưới để người dùng thấy trước khi Enter, và bỏ phần đó khỏi tiêu đề. Bấm vào nhãn thời gian để giữ lại thành chữ thường.

| Gõ                              | Hiểu là                                 |
| ------------------------------- | --------------------------------------- |
| `15h`, `15h30`, `15:30`         | Hôm nay, hoặc ngày mai nếu giờ đã qua   |
| `3h chiều`, `8h tối`, `7h sáng` | Theo buổi                               |
| `9h mai`, `9h ngày kia`         | Ngày tương ứng                          |
| `9h thứ 6`, `9h T6`, `9h CN`    | Thứ gần nhất sắp tới                    |
| `sau 10 phút`, `sau 2 tiếng`    | Tính từ bây giờ                         |
| `9h 5/1`                        | Ngày 5 tháng 1, sang năm sau nếu đã qua |
| `3pm`, `tomorrow 9am`           | Khi giao diện tiếng Anh, từ P3          |

**Trường hợp biên:** `họp 2h` là lúc 2 giờ, `họp trong 2h` là thời lượng nên không đặt nhắc. Số tiền và số điện thoại không bao giờ thành giờ.

**Nghiệm thu**

- A1. Đúng toàn bộ bảng câu mẫu trong bộ kiểm thử, ít nhất 60 câu, có cả câu gài bẫy.
- A2. Người dùng luôn thấy cách hiểu trước khi Enter và bỏ được bằng một thao tác.
- A3. Dữ liệu vào giống nhau và cùng thời điểm thì kết quả giống nhau, không phụ thuộc mạng.

### F-CAP-03 Nhãn và checklist khi ghi nhanh

**Phase:** P2 · **Phụ thuộc:** F-CAP-01, F-NOTE-08

`#việc` gắn nhãn, có gợi ý nhãn đã dùng. Dòng bắt đầu bằng `- ` thành việc cần làm. Từ P3, `@tên ứng dụng` gắn note vào ứng dụng.

**Nghiệm thu**

- A1. Nhãn có dấu tiếng Việt và gạch nối hoạt động đúng.
- A2. `#1` hoặc mã màu như `#F2E4B7` không bị hiểu là nhãn.
- A3. Chỉ có danh sách, không có dòng tiêu đề, thì tiêu đề là "Việc cần làm".

### F-CAP-04 Đổi phím tắt

**Phase:** P2 · **Phụ thuộc:** F-CAP-01, F-SYS-02

Đổi phím ghi nhanh, ẩn/hiện tất cả và mở trang quản lý.

**Trường hợp biên:** phím đã bị ứng dụng khác chiếm thì báo rõ và giữ phím cũ.

**Nghiệm thu**

- A1. Phím mới dùng được ngay, không cần khởi động lại.
- A2. Nhận biết phím đang bị chiếm và nói cho người dùng biết.

## Nhắc giờ

### F-REM-01 Đặt nhắc

**Phase:** P2 · **Phụ thuộc:** F-NOTE-01

Mỗi note có một lời nhắc. Đặt bằng ghi nhanh, bằng ô chọn ngày giờ, hoặc các mốc sẵn: sau 1 giờ, tối nay 20:00, sáng mai 9:00. Chưa có nhắc lặp lại; xem xét sau 1.0.

**Nghiệm thu**

- A1. Note hiện giờ nhắc theo cách nói thường: "15:30 hôm nay", "09:00 ngày mai", "09:00 5/1".
- A2. Đổi múi giờ máy, lời nhắc vẫn đúng thời điểm đã đặt.

### F-REM-02 Đến giờ

**Phase:** P2 · **Phụ thuộc:** F-REM-01

Note tự hiện trên cùng dù đang gỡ, thu gọn, bị ẩn hay gắn với ứng dụng khác. Viền cam, lắc nhẹ, kèm thông báo hệ thống và âm thanh ngắn. Người dùng chọn Xong hoặc Hoãn.

**Trường hợp biên:** không cướp con trỏ. Bật Không làm phiền hoặc đang trình chiếu thì chỉ hiện thông báo theo quy tắc của hệ điều hành, note chờ đến khi xong. Note đã xóa thì không nhắc.

**Nghiệm thu**

- A1. Nhắc lệch không quá 2 giây khi máy đang chạy.
- A2. Đang gõ ở ứng dụng khác thì không mất phím nào.
- A3. Bấm Xong thì note về đúng trạng thái trước khi nhắc.

### F-REM-03 Hoãn và nhắc bị nhỡ

**Phase:** P2 · **Phụ thuộc:** F-REM-02

Hoãn 10 phút, 1 giờ hoặc đến sáng mai. Nếu máy tắt, ngủ hoặc app chưa chạy lúc đến giờ, app nhắc ngay khi hoạt động lại và ghi "đã nhỡ lúc…".

**Nghiệm thu**

- A1. Đặt nhắc, cho máy ngủ qua giờ đó rồi mở lại, lời nhắc hiện trong 10 giây.
- A2. Nhỡ nhiều lời nhắc thì gộp một thông báo, không hiện dồn dập.
- A3. Mỗi lời nhắc chỉ báo một lần, kể cả khi khởi động lại app.

## Quản lý

### F-MGR-01 Trang quản lý

**Phase:** P2 · **Phụ thuộc:** F-DATA-01

Cửa sổ thường, gồm thanh bên và lưới note. Các mục: Tất cả, Đang dán, Có nhắc giờ, Lưu trữ, Thùng rác, và từng nhãn. Mỗi mục có số lượng. Nhấn đúp vào thẻ để dán lên màn hình và soạn.

**Nghiệm thu**

- A1. Mở trong dưới 500 ms với 1.000 note và cuộn mượt.
- A2. Sửa note trên màn hình thì thẻ trong trang quản lý cập nhật ngay, và ngược lại.
- A3. Mỗi mục trống có lời giải thích, không để trắng.

### F-MGR-02 Tìm kiếm

**Phase:** P2 · **Phụ thuộc:** F-MGR-01

Tìm trong tiêu đề, nội dung và nhãn, có dấu hay không dấu đều ra. Kết quả khớp tiêu đề xếp trước.

**Nghiệm thu**

- A1. `dat phong` tìm ra "Đặt phòng"; `đặt` cũng vậy.
- A2. Kết quả hiện dưới 100 ms với 5.000 note.
- A3. Tìm từ đang gõ dở vẫn ra kết quả.

### F-MGR-03 Nhãn

**Phase:** P2 · **Phụ thuộc:** F-MGR-01

Thêm, bỏ nhãn trên note; đổi tên hoặc gộp nhãn từ thanh bên. So sánh nhãn không phân biệt hoa thường, nhưng có phân biệt dấu.

**Nghiệm thu**

- A1. Đổi tên nhãn cập nhật mọi note và hoàn tác được.
- A2. Nhãn không còn note nào thì tự biến mất.

### F-MGR-04 Lưu trữ và thùng rác

**Phase:** P2 · **Phụ thuộc:** F-MGR-01, F-DATA-02

Lưu trữ cho note đã xong. Xóa thì vào thùng rác, tự dọn sau 30 ngày. Xóa hẳn phải xác nhận.

**Nghiệm thu**

- A1. Khôi phục từ thùng rác trả lại nội dung, nhãn, màu và ảnh.
- A2. Note trong thùng rác được dọn sau 30 ngày kể từ lúc xóa, không sớm hơn.
- A3. Dọn sạch thùng rác nêu rõ số note sẽ mất.

## Note theo ứng dụng

### F-CTX-01 Hiện theo ứng dụng

**Phase:** P3 · **Phụ thuộc:** F-NOTE-01

Note gắn với một hay nhiều ứng dụng chỉ hiện khi ứng dụng đó đang được dùng. Trong 1.0 chỉ nhận biết theo ứng dụng, không theo tên file hay trang web.

**Trường hợp biên:** bấm vào chính note thì ứng dụng đang dùng không đổi, note không được biến mất. Ứng dụng chạy quyền quản trị vẫn nhận biết được tên.

**Nghiệm thu**

- A1. Chuyển ứng dụng thì note hiện hoặc ẩn trong 200 ms.
- A2. Bấm vào note để soạn, note vẫn hiện.
- A3. Để máy nghỉ 10 phút, việc nhận biết ứng dụng không dùng quá 0,1% CPU.
- A4. Tên cửa sổ và tên ứng dụng không bị ghi vào nhật ký hay gửi đi đâu.

### F-CTX-02 Chọn ứng dụng

**Phase:** P3 · **Phụ thuộc:** F-CTX-01

Từ menu của note, chọn trong danh sách ứng dụng đang mở (có icon và tên), hoặc "Gắn với ứng dụng vừa dùng".

**Nghiệm thu**

- A1. Gắn với ứng dụng vừa dùng bằng tối đa hai lần bấm.
- A2. Ứng dụng cập nhật phiên bản mới, note vẫn nhận ra.
- A3. Note bị ẩn do quy tắc này vẫn tìm thấy trong trang quản lý và ghi rõ lý do đang ẩn.

## Cài đặt

### F-SET-01 Sáng, tối

**Phase:** P3 · **Phụ thuộc:** F-MGR-01

Theo hệ thống, sáng hoặc tối. Ảnh hưởng trang quản lý, ô ghi nhanh và menu. Màu giấy không đổi.

**Nghiệm thu**

- A1. Đổi giao diện hệ thống thì Fudy đổi theo, không cần khởi động lại.
- A2. Mọi chữ đạt tương phản 4,5:1 ở cả hai chế độ.

### F-SET-02 Ngôn ngữ

**Phase:** P3 · **Phụ thuộc:** không

Tiếng Việt và tiếng Anh. Mặc định theo hệ điều hành, ngôn ngữ khác dùng tiếng Anh. Chữ hiển thị nằm trong file dịch ngay từ P1.

**Nghiệm thu**

- A1. Không còn chữ hiển thị nào viết thẳng trong code; công cụ kiểm tra bắt được.
- A2. Đổi ngôn ngữ có hiệu lực ngay, không vỡ bố cục.

## Dữ liệu

### F-DATA-01 Lưu trên máy

**Phase:** P1 · **Phụ thuộc:** không

Dữ liệu nằm trong thư mục người dùng của hệ điều hành, theo [06](06-kien-truc.md#dữ-liệu). Lưu thời điểm tạo và sửa thật. Nâng cấp cấu trúc dữ liệu tự động và có bản sao trước khi nâng.

**Nghiệm thu**

- A1. App chạy được khi cài ở nơi không có quyền ghi.
- A2. Mở dữ liệu của mọi phiên bản đã phát hành trước đó mà không mất gì.
- A3. Nâng cấp dữ liệu hỏng giữa chừng thì dữ liệu cũ còn nguyên.
- A4. Dữ liệu do phiên bản mới hơn tạo ra thì app cũ từ chối mở và giải thích, không ghi đè.

### F-DATA-02 Hoàn tác khi xóa

**Phase:** P1 · **Phụ thuộc:** F-DATA-01

Mọi thao tác xóa đều lấy lại được. Sau khi xóa có nút Hoàn tác trong 5 giây; sau đó note vẫn nằm trong thùng rác. Ở P1 chưa có trang quản lý, khay hệ thống có mục "Khôi phục note vừa xóa".

**Nghiệm thu**

- A1. Xóa rồi hoàn tác, note về đúng chỗ với đủ thuộc tính.
- A2. Xóa rồi tắt app ngay, note vẫn khôi phục được khi mở lại.

### F-DATA-03 Sao lưu và khôi phục

**Phase:** P3 · **Phụ thuộc:** F-DATA-01, F-NOTE-13

Tự sao lưu mỗi ngày, giữ 7 bản gần nhất. Sao lưu thủ công ra một file gồm dữ liệu và ảnh. Khôi phục có hai cách: thay thế hoặc gộp.

**Nghiệm thu**

- A1. Khôi phục trên máy khác cho ra đúng số note, nhãn, ảnh và lời nhắc.
- A2. File sao lưu hỏng bị phát hiện trước khi đụng tới dữ liệu hiện tại.
- A3. Trước khi thay thế, app tự sao lưu dữ liệu hiện tại.

### F-DATA-04 Xuất dữ liệu

**Phase:** P3 · **Phụ thuộc:** F-DATA-01

Xuất note ra Markdown (mỗi note một file, ảnh kèm theo) hoặc JSON có tài liệu cấu trúc.

**Nghiệm thu**

- A1. File Markdown mở đúng trong trình soạn phổ biến, có đủ checklist và ảnh.
- A2. Note riêng tư chỉ được xuất khi người dùng chọn rõ.

## Hệ thống

### F-SYS-01 Khay hệ thống và một phiên chạy

**Phase:** P1 · **Phụ thuộc:** không

Fudy sống ở khay hệ thống. Menu: Note mới, Ẩn/hiện tất cả, Trang quản lý (từ P2), Cài đặt, Thoát. Mở app lần hai thì gọi phiên đang chạy.

**Nghiệm thu**

- A1. Mở file chạy hai lần chỉ có một tiến trình chính.
- A2. Thoát từ khay lưu xong mọi thay đổi rồi mới tắt.
- A3. Khi không có note nào trên màn hình, CPU gần như bằng 0.

### F-SYS-02 Ẩn, hiện tất cả

**Phase:** P1 · **Phụ thuộc:** F-NOTE-01

Phím tắt toàn hệ thống, mặc định `Ctrl+Alt+H`. Ẩn tạm thời, không đổi trạng thái dán của từng note.

**Nghiệm thu**

- A1. Ẩn rồi hiện trả lại đúng tập note đang dán trước đó.
- A2. Tạo note mới khi đang ẩn thì chỉ note mới hiện ra.
- A3. Icon khay cho biết note đang bị ẩn.

### F-SYS-03 Nhiều màn hình

**Phase:** P1 · **Phụ thuộc:** F-NOTE-03

Nhớ vị trí theo từng màn hình. Rút màn hình thì note chuyển sang màn hình còn lại; cắm lại thì về chỗ cũ.

**Nghiệm thu**

- A1. Rút rồi cắm lại màn hình phụ, note về đúng vị trí cũ.
- A2. Đổi độ phân giải hoặc tỉ lệ, không note nào nằm ngoài màn hình.
- A3. Nếu người dùng đã kéo note đi chỗ khác trong lúc rút, vị trí mới được giữ.

### F-SYS-04 Chạy cùng máy

**Phase:** P3 · **Phụ thuộc:** F-SYS-01

Hỏi ở lần chạy đầu, giải thích rằng lời nhắc cần app đang chạy. Bật tắt được trong cài đặt.

**Nghiệm thu**

- A1. Không tự bật khi người dùng chưa đồng ý.
- A2. Khởi động cùng máy thì chỉ hiện note, không mở trang quản lý.

## Phát hành

### F-REL-01 Bộ cài Windows

**Phase:** P3 · **Phụ thuộc:** không

Cài cho người dùng hiện tại, không cần quyền quản trị. Gỡ cài đặt hỏi có giữ dữ liệu không, mặc định giữ.

**Nghiệm thu**

- A1. Cài và chạy được trên Windows 10 22H2 và Windows 11 sạch.
- A2. Gỡ rồi cài lại, note còn nguyên nếu đã chọn giữ.
- A3. Trang tải có mã băm và hướng dẫn khi Windows hiện cảnh báo SmartScreen.

### F-REL-02 Tự cập nhật

**Phase:** P3 · **Phụ thuộc:** F-REL-01

Kiểm tra bản mới mỗi ngày, hiện thay đổi, người dùng bấm mới cài. Bản cập nhật phải có chữ ký hợp lệ.

**Nghiệm thu**

- A1. Bản cập nhật sai chữ ký bị từ chối.
- A2. Mất mạng giữa chừng thì bản đang dùng vẫn chạy.
- A3. Tắt kiểm tra cập nhật thì app không gọi mạng lần nào.

### F-REL-03 Lần chạy đầu

**Phase:** P3 · **Phụ thuộc:** F-CAP-01

Không có màn hình chào. Một note hướng dẫn dạng checklist xuất hiện, người dùng học bằng cách làm.

**Nghiệm thu**

- A1. Người mới tạo được note đầu tiên trong 30 giây ở ít nhất 4 trên 5 lượt thử.
- A2. Xóa note hướng dẫn thì nó không xuất hiện lại.

### F-ACC-01 Tiếp cận

**Phase:** P3 · **Phụ thuộc:** F-MGR-01

Dùng được bằng bàn phím và trình đọc màn hình; tôn trọng giảm chuyển động, tương phản cao và cỡ chữ hệ thống.

**Nghiệm thu**

- A1. Hoàn thành tạo, sửa, đặt nhắc, tìm và xóa note chỉ bằng bàn phím.
- A2. Trình đọc màn hình đọc được tên của mọi nút, và trạng thái của mọi việc trong checklist.
- A3. Ở cỡ chữ 200% không mất chức năng nào.

## AI qua MCP

Danh sách công cụ và mô hình an toàn ở [08. MCP](08-mcp.md).

### F-MCP-01 Bật và kết nối

**Phase:** P4 · **Phụ thuộc:** F-SYS-01

Mặc định tắt. Khi bật, cài đặt hiện cấu hình để sao chép vào ứng dụng AI và trạng thái kết nối.

**Nghiệm thu**

- A1. Khi tắt, mọi yêu cầu bị từ chối kèm lời giải thích, không lộ dữ liệu nào.
- A2. Làm theo hướng dẫn trong app, kết nối xong dưới hai phút.
- A3. Không mở cổng mạng nào.

### F-MCP-02 AI đọc note

**Phase:** P4 · **Phụ thuộc:** F-MCP-01, F-MGR-02

Liệt kê, tìm và đọc note, có phân trang.

**Nghiệm thu**

- A1. Kết quả tìm giống trang quản lý, trừ note riêng tư và note trong thùng rác.
- A2. Mỗi lần trả tối đa 50 note và cho biết còn nữa hay không.

### F-MCP-03 AI ghi note

**Phase:** P4 · **Phụ thuộc:** F-MCP-01, F-DATA-02

Tạo, sửa, đánh dấu việc, đặt nhắc, lưu trữ, chuyển vào thùng rác. Không có công cụ xóa hẳn.

**Nghiệm thu**

- A1. Thay đổi hiện trên note ngay, không cướp con trỏ.
- A2. Người dùng đang gõ note nào thì AI không ghi đè note đó, AI nhận lỗi xung đột.
- A3. Không công cụ nào xóa vĩnh viễn được dữ liệu.

### F-MCP-04 Quyền và note riêng tư

**Phase:** P4 · **Phụ thuộc:** F-MCP-01

Quyền đọc và quyền ghi bật riêng. Note đánh dấu riêng tư thì với AI coi như không tồn tại.

**Nghiệm thu**

- A1. Chỉ bật quyền đọc thì mọi công cụ ghi bị từ chối.
- A2. Note riêng tư không lộ qua danh sách, tìm kiếm, số đếm, nhãn hay thông báo lỗi.
- A3. Tắt quyền có hiệu lực ngay với kết nối đang mở.

### F-MCP-05 Nhật ký và hoàn tác

**Phase:** P4 · **Phụ thuộc:** F-MCP-03

Xem AI đã làm gì, lúc nào, với note nào. Hoàn tác từng thay đổi hoặc cả một phiên.

**Nghiệm thu**

- A1. Mọi lần ghi có trong nhật ký, kèm nội dung trước khi đổi.
- A2. Hoàn tác cả phiên trả note về như trước, trừ note người dùng đã sửa sau đó; các note này được liệt kê để chọn.
- A3. Nhật ký chỉ nằm trên máy và tự dọn sau 30 ngày.

## Gói mở rộng

Định dạng và quy tắc kiểm tra ở [07. Gói mở rộng](07-goi-mo-rong.md).

### F-PACK-01 Đọc và kiểm tra gói

**Phase:** P5 · **Phụ thuộc:** không

Mở file `.fudypack`, kiểm tra cấu trúc, dung lượng và nội dung trước khi cài. Gói không chạy được code.

**Nghiệm thu**

- A1. Mọi file trong bộ gói độc hại thử nghiệm bị từ chối, không để lại file nào trên đĩa.
- A2. Lỗi nói rõ sai ở đâu để người làm gói sửa được.

### F-PACK-02 Theme

**Phase:** P5 · **Phụ thuộc:** F-PACK-01, F-SET-01

Đổi bảng màu giấy, chất giấy, màu giao diện, font và âm thanh nhắc. Có xem trước khi áp dụng.

**Nghiệm thu**

- A1. Áp dụng theme không đổi nội dung hay cách bố trí note.
- A2. Theme có chữ kém tương phản được cảnh báo trước khi áp dụng.
- A3. Theme hỏng hoặc bị gỡ thì app về theme mặc định, vẫn dùng được.

### F-PACK-03 Item

**Phase:** P5 · **Phụ thuộc:** F-PACK-01, F-NOTE-11

Sticker dán lên note, kiểu giấy (kẻ dòng, ô vuông, giấy kraft) và mẫu note soạn sẵn.

**Nghiệm thu**

- A1. Gỡ gói, note vẫn mở được; sticker mất được thay bằng khung trống có thể xóa.
- A2. Sticker không che việc bấm và chọn chữ bên dưới khi đang soạn.

### F-PACK-04 Cài và gỡ

**Phase:** P5 · **Phụ thuộc:** F-PACK-01

Cài bằng cách nhấn đúp vào file, kéo thả hoặc chọn file. Xem danh sách đã cài, cập nhật, gỡ.

**Nghiệm thu**

- A1. Luôn hiện tên, tác giả, giấy phép và nội dung gói trước khi cài.
- A2. Cập nhật lỗi thì bản cũ vẫn hoạt động.

### F-PACK-05 Kho cộng đồng

**Phase:** P5 · **Phụ thuộc:** F-PACK-04

Duyệt và cài gói ngay trong app. Kho là một repo GitHub công khai, đóng góp qua pull request.

**Nghiệm thu**

- A1. Gói tải về sai mã băm bị từ chối.
- A2. Không có mạng thì gói đã cài vẫn dùng được, kho hiện thông báo rõ ràng.
- A3. App chỉ gọi mạng khi người dùng mở kho hoặc bật kiểm tra cập nhật gói.
- A4. Gói bị gỡ khỏi kho vì lý do an toàn được báo cho người đã cài.

### F-PACK-06 Tạo theme trong app

**Phase:** P5 · **Phụ thuộc:** F-PACK-02

Chỉnh màu, chất giấy và font, xem trực tiếp trên note mẫu, rồi xuất ra `.fudypack`.

**Nghiệm thu**

- A1. Người không biết code làm và xuất được một theme trong 10 phút.
- A2. File xuất ra qua được bộ kiểm tra của kho mà không cần sửa tay.

## Nền tảng

### F-PLAT-01 macOS

**Phase:** P6 · **Phụ thuộc:** các chức năng P1 đến P3

Note hiện trên mọi Space. Thanh menu thay cho khay. Phím theo thói quen macOS. Bản phát hành được ký và công chứng.

**Nghiệm thu**

- A1. Bộ kiểm thử lõi đạt trên hai phiên bản macOS gần nhất.
- A2. Từ chối một quyền hệ thống thì chỉ chức năng liên quan tắt, kèm hướng dẫn bật.

### F-PLAT-02 Linux X11

**Phase:** P6 · **Phụ thuộc:** các chức năng P1 đến P3

Hỗ trợ đầy đủ. Phát hành AppImage và `.deb`.

**Nghiệm thu**

- A1. Bộ kiểm thử lõi đạt trên Ubuntu LTS mới nhất với phiên X11.
- A2. Máy không có khay hệ thống vẫn mở được trang quản lý và thoát được app.

### F-PLAT-03 Linux Wayland

**Phase:** P6 · **Phụ thuộc:** F-PLAT-02

Wayland không cho ứng dụng tự đặt vị trí cửa sổ hay biết ứng dụng nào đang mở. Fudy dùng được phần nào hệ thống cho phép và nói rõ phần còn lại.

**Nghiệm thu**

- A1. Chức năng không dùng được bị ẩn hoặc giải thích, không có nút bấm vào mà không xảy ra gì.
- A2. Bảng khác biệt tính năng công khai và khớp với thực tế trên GNOME và KDE.

## Plugin code

### F-PLUG-01 Sandbox

**Phase:** P7 · **Phụ thuộc:** F-PACK-04

Plugin chạy bằng WebAssembly, bị giới hạn bộ nhớ và thời gian, không tự truy cập được file, mạng hay tiến trình khác.

**Nghiệm thu**

- A1. Plugin lặp vô hạn hoặc ngốn bộ nhớ bị dừng, app vẫn phản hồi.
- A2. Plugin gọi thứ không được cấp quyền nhận lỗi, không có tác dụng phụ.

### F-PLUG-02 Quyền

**Phase:** P7 · **Phụ thuộc:** F-PLUG-01

Plugin khai báo quyền cần dùng: đọc note, ghi note, gọi một địa chỉ mạng cụ thể, thêm lệnh. Người dùng duyệt khi cài và thu lại bất cứ lúc nào.

**Nghiệm thu**

- A1. Bản cập nhật đòi thêm quyền thì phải được duyệt lại.
- A2. Plugin vừa đọc note vừa gọi mạng bị cảnh báo riêng.
- A3. Note riêng tư không bao giờ đến tay plugin nếu chưa được cho phép riêng.

### F-PLUG-03 API và bộ công cụ

**Phase:** P7 · **Phụ thuộc:** F-PLUG-02

API có phiên bản, tài liệu, kiểu dữ liệu và plugin mẫu.

**Nghiệm thu**

- A1. Theo hướng dẫn, một lập trình viên làm xong plugin đầu tiên trong một giờ.
- A2. Plugin viết cho API 1.0 vẫn chạy trên mọi bản 1.x của API.

## Khác biệt so với bản mẫu

[Bản mẫu](../design/prototype/index.html) dùng để chốt giao diện và cảm giác, chạy trong trình duyệt nên khác bản thật ở các điểm sau.

| Bản mẫu                                               | Bản thật                                                           |
| ----------------------------------------------------- | ------------------------------------------------------------------ |
| Phím đơn N, M, H                                      | Tổ hợp phím toàn hệ thống, đổi được (F-CAP-01, F-SYS-02, F-CAP-04) |
| Note là văn bản hoặc checklist                        | Trộn được trong một note (F-NOTE-08)                               |
| Chỉ hiểu giờ dạng `15h30`, `15:30`, có thể thêm "mai" | Đủ bảng ở F-CAP-02                                                 |
| Hai ứng dụng giả lập                                  | Mọi ứng dụng trên máy (F-CTX-02)                                   |
| Bấm Xong thì xóa giờ nhắc và mở rộng note             | Note về trạng thái trước khi nhắc (F-REM-02)                       |
| Xóa hẳn không hỏi, có nút hoàn tác                    | Phải xác nhận (F-MGR-04)                                           |
| Chưa có định dạng chữ, ảnh, tiếng Anh, sao lưu        | F-NOTE-12, F-NOTE-13, F-SET-02, F-DATA-03                          |
| Nút "Khôi phục dữ liệu mẫu", "Thử nhắc sau 5 giây"    | Không có, chỉ phục vụ trình diễn                                   |
