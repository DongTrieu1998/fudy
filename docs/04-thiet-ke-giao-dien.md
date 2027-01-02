# 04. Thiết kế giao diện

**Bản chuẩn về hình ảnh là file `Fudy` trên [Penpot](https://design.penpot.app/?screen=workspace&team-id=af0d4999-2a12-80e9-8009-2c7ac2dbb27f&file-id=af0d4999-2a12-80e9-8009-2c7be3feaeb4)**, gồm component và các màn hình sáng, tối. File chỉ mở được khi chủ dự án cấp quyền. Tài liệu này ghi các giá trị và quy tắc mà hình không nói hết: chuyển động, trạng thái, phím tắt, tiếp cận.

- Giá trị ở đây và ở Penpot lệch nhau là lỗi, phải sửa cho khớp trong cùng một thẻ.
- [Bản mẫu](../design/prototype/index.html) là bản chạy thử ban đầu, giữ lại để xem chuyển động và công thức vẽ giấy. Bản mẫu không được cập nhật nữa.

## Tinh thần

- **Note là nhân vật chính.** Mọi thứ khác lùi lại: ít màu, ít viền, nút chỉ hiện khi cần.
- **Tả thực nhẹ.** Giống giấy thật ở chất liệu và ánh sáng, nhưng vẫn sạch và dễ đọc. Không bóng loáng, không cứng như nhựa.
- **Yên tĩnh.** Màu cam chỉ dành cho việc cần chú ý: đến giờ nhắc, quá hạn, xóa, lỗi.

## Màu giấy

Note mới xoay vòng theo đúng thứ tự này. Màu giấy **không đổi** giữa chế độ sáng và tối: như giấy thật dán trên mặt bàn tối.

| Thứ tự | Tên             | Khóa     | Mã        |
| ------ | --------------- | -------- | --------- |
| 1      | Vàng kem        | `cream`  | `#F2E4B7` |
| 2      | Hồng đào nhạt   | `peach`  | `#F2D5CE` |
| 3      | Xanh sage       | `sage`   | `#D5E5D5` |
| 4      | Xanh dương phấn | `powder` | `#D4E2F0` |
| 5      | Trắng ngà       | `ivory`  | `#EAE7DF` |

**Chữ trên giấy**

| Dùng cho                             | Mã        |
| ------------------------------------ | --------- |
| Tiêu đề, nội dung                    | `#222222` |
| Nhãn, giờ nhắc, nút Gỡ, Lưu trữ, Xóa | `#555555` |

### Chọn màu cho theme mới

Bắt đầu từ trang "4. Theme mẫu" trên Penpot, không chọn từ đầu. Cách làm ở [tài liệu 07](07-goi-mo-rong.md#làm-theme-từ-khuôn).

| Quy tắc                                             | Giới hạn                           |
| --------------------------------------------------- | ---------------------------------- |
| Độ sáng của giấy (L\* trong CIELAB)                 | 83 đến 92                          |
| Chênh lệch độ sáng giữa tờ sáng nhất và tối nhất    | Không quá 5                        |
| Độ đậm màu (C\*)                                    | Không quá 15; riêng `cream` tới 24 |
| Chữ chính và chữ phụ trên cả năm màu giấy           | Từ 4,5:1                           |
| Màu nhấn của chế độ sáng trên giấy (viền, icon)     | Từ 3:1                             |
| Chữ chính, chữ phụ, màu nhấn trên nền bảng, nền phụ | Từ 4,5:1                           |

- Giữ đúng sắc của từng khóa: `cream` ngả vàng, `peach` ngả hồng, `sage` ngả xanh lá, `powder` ngả xanh dương, `ivory` gần trắng. Người dùng nhớ note theo màu, nên đổi theme không được làm lẫn màu.
- Chữ không dùng đen tuyệt đối. Chọn màu rất tối cùng sắc với giấy.

## Màu giao diện

Dùng cho trang quản lý, ô ghi nhanh, menu.

| Vai trò         | Sáng      | Tối       |
| --------------- | --------- | --------- |
| Nền bảng        | `#FFFFFF` | `#1D2427` |
| Nền phụ         | `#F5F6F6` | `#171D20` |
| Chữ chính       | `#20262A` | `#ECEFF0` |
| Chữ phụ         | `#5D676C` | `#A5B0B4` |
| Đường kẻ        | `#E6E9EA` | `#303A3E` |
| Nhấn (cảnh báo) | `#C4421C` | `#FF9470` |

Màu nhấn trên giấy luôn dùng mã của chế độ sáng, và **chỉ dùng cho viền, icon**: tương phản với giấy là 3,7 đến 4,1:1, chưa đủ cho chữ.

## Chất giấy

Hình tờ giấy vẽ bằng vector theo kích thước thật của note, nên không vỡ khi phóng to. Code ở `packages/paper`, xem thử bằng `npm run demo -w @fudy/paper`.

- **Dáng:** góc vuông sắc, không bo tròn. Mép trên phẳng như đã dán. Góc dưới bên phải cong lên khoảng 9 px, giảm dần với note thấp hơn 130 px.
- **Ánh sáng:** từ trên bên trái. Chỗ giấy bắt đầu uốn hơi tối, đầu góc cong hứng sáng nhẹ. Không có vệt bóng. Nhấc góc cao hơn mức nằm yên thì chỗ uốn không tối thêm, để chữ phụ giữ được 4,5:1.
- **Bóng đổ:** hai lớp. Lớp mảnh sát mép giấy, và lớp mềm sâu dần về phía góc cong. Mép trên gần như không có bóng. Trên nền tối dùng bóng đen và đậm hơn.
- **Vân giấy:** hạt mịn và sợi ngắn, cả lớp phủ ở mức 3%. Chỉ nhìn gần mới thấy. Ảnh hạt giấy 840 px cho ô 420 px, xuất từ bộ sinh trong bản mẫu; đây là phần duy nhất của tờ giấy không phải vector.
- **Nếp nhăn:** một nếp rất mờ mỗi tờ, vị trí suy ra từ mã note nên ổn định và không tờ nào giống hệt tờ nào.

**Độ nhấc góc**

| Trạng thái   | Hệ số | Chuyển động             |
| ------------ | ----- | ----------------------- |
| Nằm yên      | 1,0   | không                   |
| Rê chuột vào | 1,3   | tiến dần, khoảng 200 ms |
| Đang kéo     | 2,1   | tiến dần, khoảng 200 ms |
| Trong thẻ    | 0,6   | như trên, theo tỉ lệ    |

## Chữ

- Font: **Be Vietnam Pro**, đóng gói kèm app để chạy không cần mạng. Dự phòng là font hệ thống.
- Tiêu đề note 15 px, đậm 600. Nội dung 14,5 px, giãn dòng 1,55. Thông tin phụ 13 px. Không dùng chữ nhỏ hơn 13 px.
- Câu chữ trong app: ngắn, tiếng Việt thường, nói rõ việc gì sẽ xảy ra. Nút là động từ: "Dán lên màn hình", "Lưu trữ".

## Bố cục

| Thành phần        | Kích thước, vị trí                                                 |
| ----------------- | ------------------------------------------------------------------ |
| Note              | Rộng mặc định 236 px, nhỏ nhất 180 × 96 px, lề trong 16 px         |
| Thanh tiêu đề     | Cao 42 px, là vùng kéo                                             |
| Nút trên note     | Ba nút (tùy chỉnh, thu gọn, gỡ), hiện khi rê chuột hoặc có con trỏ |
| Ô ghi nhanh       | Rộng 580 px, cách mép trên 20% chiều cao màn hình                  |
| Trang quản lý     | Thanh bên 208 px, lưới thẻ so le                                   |
| Cửa sổ Giới thiệu | 420 × 476 px tính cả thanh tiêu đề, không đổi kích thước           |

Thanh dock trong bản mẫu chỉ để trình diễn. Bản thật dùng khay hệ thống và phím tắt.

## Nút

Component "Nút" trên Penpot, có hai loại (Chính, Phụ), năm trạng thái, sáng và tối.

Cao 38 px, lề ngang 16 px (`space.md`), bo góc 10 px (`radius.button`), chữ 14 px đậm 500, rộng theo chữ. Đổi trạng thái không làm đổi kích thước, viền luôn vẽ vào trong.

| Loại  | Trạng thái     | Nền                     | Chữ     | Viền trong   |
| ----- | -------------- | ----------------------- | ------- | ------------ |
| Chính | Thường         | `ink`                   | `panel` | Không có     |
| Chính | Rê chuột       | `soft`                  | `panel` | Không có     |
| Chính | Đang bấm       | `ink`                   | `panel` | 2 px, `soft` |
| Chính | Có con trỏ     | `ink`                   | `panel` | Không có     |
| Chính | Không bấm được | `line`                  | `soft`  | Không có     |
| Phụ   | Thường         | `panel`                 | `ink`   | 1 px, `line` |
| Phụ   | Rê chuột       | Sáng `side`, tối `line` | `ink`   | 1 px, `soft` |
| Phụ   | Đang bấm       | Sáng `line`, tối `side` | `ink`   | 2 px, `soft` |
| Phụ   | Có con trỏ     | `panel`                 | `ink`   | 1 px, `soft` |
| Phụ   | Không bấm được | `side`                  | `soft`  | 1 px, `line` |

- Tên màu là token `ui.*` ở chế độ sáng và `ui.dark.*` ở chế độ tối, giá trị ở mục [Màu giao diện](#màu-giao-diện).
- "Có con trỏ" là khi đi tới nút bằng bàn phím: thêm vòng 2 px màu `ink` nằm ngoài, cách nút 2 px, bo góc 14 px (`radius.panel`). Vòng không được bị khung chứa cắt mất.
- Nút đặt được trên cả nền bảng và nền phụ.

## Giới thiệu và cập nhật

Component "Cửa sổ Giới thiệu", "Khay hệ thống" và "Công tắc" trên Penpot. Hành vi ở thẻ [F-REL-02](https://trello.com/c/m0JpGfk4).

| Trạng thái    | Tiêu đề                                            | Nút                           |
| ------------- | -------------------------------------------------- | ----------------------------- |
| Chưa kiểm tra | Chưa kiểm tra bản mới                              | Kiểm tra cập nhật             |
| Đang kiểm tra | Đang kiểm tra bản mới                              | Đang kiểm tra, không bấm được |
| Đã mới nhất   | Bạn đang dùng bản mới nhất                         | Kiểm tra lại                  |
| Có bản mới    | Có bản 0.2.0, kèm ngày phát hành và thay đổi       | Tải bản mới                   |
| Đang tải      | Đang tải bản 0.2.0, kèm phần trăm và thanh tiến độ | Không có                      |
| Sẵn sàng cài  | Bản 0.2.0 đã sẵn sàng                              | Cài và mở lại                 |
| Lỗi           | Nói việc gì không làm được, kèm icon               | Thử lại                       |

- Cửa sổ giữ nguyên kích thước khi đổi trạng thái. Danh sách thay đổi dài thì cuộn trong khung, nút luôn ở chỗ cũ.
- Tải và cài là hai lần bấm riêng. Trước khi cài, cửa sổ nói rõ Fudy sẽ lưu note, đóng lại rồi tự mở.
- Câu báo lỗi nêu lý do và việc cần làm, ví dụ "Máy đang không có mạng. Kiểm tra kết nối rồi thử lại."
- Đang kiểm tra thì đổi chữ và khóa nút, không có vòng xoay.
- **Dấu bản mới ở khay** là chấm tối ở góc trên bên phải của tờ giấy trong biểu tượng, không dùng màu cam. Mục "Giới thiệu và cập nhật" trong menu khay đổi thành "Có bản mới 0.2.0", nên không phải chỉ nhìn chấm mới biết.
- Biểu tượng app giữ nguyên màu khi đổi theme.

## Phím tắt mặc định

| Phím               | Việc                         | Phạm vi       |
| ------------------ | ---------------------------- | ------------- |
| `Ctrl+Alt+N`       | Ghi nhanh                    | Toàn hệ thống |
| `Ctrl+Alt+H`       | Ẩn, hiện tất cả              | Toàn hệ thống |
| `Ctrl+Alt+M`       | Trang quản lý                | Toàn hệ thống |
| `Ctrl+B`, `Ctrl+I` | Đậm, nghiêng                 | Trong note    |
| `Ctrl+Z`           | Hoàn tác                     | Trong note    |
| `Ctrl+Shift+C`     | Đổi dòng thành checklist     | Trong note    |
| `Esc`              | Đóng ô nhập, menu, thôi soạn | Đang mở       |

`Ctrl+Alt` trùng với AltGr trên một số bàn phím châu Âu, nên phím mặc định cần được thử lại trước 1.0 và luôn đổi được (F-CAP-04).

## Chuyển động

- Dưới 200 ms, chỉ để giải thích điều vừa xảy ra. Không có hoạt ảnh trang trí chạy liên tục.
- Đến giờ nhắc: lắc ba nhịp rồi dừng, sau đó chỉ còn viền cam.
- Hệ điều hành bật giảm chuyển động thì mọi thứ đổi trạng thái ngay.

## Tiếp cận

- Tương phản chữ từ 4,5:1. Ý nghĩa không chỉ dựa vào màu: note đến giờ có cả viền, icon và nút.
- Mọi nút chỉ có icon phải có tên cho trình đọc màn hình.
- Vùng bấm ít nhất 30 px bằng chuột, 38 px bằng cảm ứng.
- Viền chỉ vị trí con trỏ luôn thấy rõ khi dùng bàn phím.

## Theme có thể đổi gì

Theme đổi được màu giấy, chất giấy, màu giao diện, font, âm thanh. Theme **không** đổi được bố cục, phím tắt, câu chữ hay thứ tự nút. Danh sách khóa ở [07. Gói mở rộng](07-goi-mo-rong.md#theme).
