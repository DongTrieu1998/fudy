# 0009. Cách dựng cửa sổ note

**Trạng thái:** đã chốt theo số đo P0

## Bối cảnh

Note cần nền trong suốt để hiện góc cong và bóng mềm. Có hai cách, và chọn sai sẽ phải viết lại phần lớn phần cửa sổ.

|                       | A. Mỗi note một cửa sổ             | B. Một lớp phủ trong suốt mỗi màn hình |
| --------------------- | ---------------------------------- | -------------------------------------- |
| Ghim riêng từng note  | Tự nhiên, hệ điều hành lo          | Khó: cả lớp cùng nằm trên hoặc dưới    |
| RAM khi nhiều note    | Tăng theo số note                  | Gần như cố định                        |
| Bấm xuyên vùng trống  | Chỉ cần xử lý vùng bóng quanh note | Phải theo hình của mọi note            |
| Kéo qua màn hình khác | Hệ điều hành lo                    | Phải chuyển note giữa hai lớp          |
| Trình đọc màn hình    | Mỗi note là một cửa sổ có tên      | Phải tự mô tả                          |

Trên máy Windows thật, A không đạt thời gian mở với 10 note và RAM với 30 note; B, đo với một lớp, đạt cả bốn chỉ tiêu đã đo: thời gian mở, RAM với 10 và 30 note, CPU khi nghỉ. Số đo ở [báo cáo P0](../10-bao-cao-p0.md).

## Quyết định

Dùng **B, hai lớp** cho mỗi màn hình có note:

- **Lớp ghim:** luôn nằm trên app khác. Note mặc định ở đây.
- **Lớp thường:** chứa note bỏ ghim, bị app khác che. Bấm một note thì cả nhóm bỏ ghim cùng nổi lên, nhưng vẫn nằm dưới note ghim.

Bổ sung 2027-01-02, chủ dự án đồng ý: lớp ghim được tạo sẵn trên mọi màn hình, kể cả khi chưa có note, để note mới gõ được trong 200 ms; đổi lại tốn thêm RAM cho mỗi màn hình.

## Đánh đổi

- Được: mở nhanh, RAM gần như không tăng theo số note.
- Mất: note bỏ ghim không xen riêng lẻ giữa các cửa sổ khác được.
- Mất: phải tự lo việc kéo note sang màn hình khác và mô tả note cho trình đọc màn hình.
- Mất: một lớp hỏng thì mọi note trong lớp đó cùng mất, phải tự dựng lại lớp.
- Đã thử hai lớp trên một máy Windows thật: đạt thời gian mở, RAM, CPU, và cách nổi lên theo nhóm. Số đo ở [báo cáo P0](../10-bao-cao-p0.md#hai-lớp).
- Mất: app che hết note bỏ ghim thì không còn note nào để bấm. Gọi lại bằng ẩn, hiện tất cả (F-SYS-02).
- **Rủi ro:** macOS chưa có bấm xuyên cho lớp phủ, phải giải quyết ở P6.

**Đường lùi:** lớp thường khó dùng hoặc quá nặng thì note bỏ ghim dùng cửa sổ riêng như A, note ghim vẫn ở B. Khi đó bỏ ghim nhiều note sẽ gặp lại giới hạn của A.

## Xem lại khi

Đo trên máy tham chiếu không đạt, hoặc người dùng than phiền về note bỏ ghim đi theo nhóm.
