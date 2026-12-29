# 0009. Cách dựng cửa sổ note

**Trạng thái:** chờ số đo từ P0

## Bối cảnh

Note cần nền trong suốt để hiện góc cong và bóng mềm. Có hai cách, và chọn sai sẽ phải viết lại phần lớn phần cửa sổ.

## Các lựa chọn

|                       | A. Mỗi note một cửa sổ             | B. Một lớp phủ trong suốt mỗi màn hình |
| --------------------- | ---------------------------------- | -------------------------------------- |
| Ghim riêng từng note  | Tự nhiên, hệ điều hành lo          | Khó: cả lớp cùng nằm trên hoặc dưới    |
| RAM khi nhiều note    | Tăng theo số note                  | Gần như cố định                        |
| Bấm xuyên vùng trống  | Chỉ cần xử lý vùng bóng quanh note | Phải đổi liên tục theo vị trí chuột    |
| Kéo qua màn hình khác | Hệ điều hành lo                    | Phải chuyển note giữa hai lớp          |
| Trình đọc màn hình    | Mỗi note là một cửa sổ có tên      | Phải tự mô tả                          |

## Quyết định tạm

Nghiêng về **A** vì hành vi tự nhiên hơn. Chuyển sang B, hoặc cách lai, nếu A vượt NFR-03 hay NFR-04 ở thí nghiệm E-01.

## Xem lại khi

Có báo cáo P0. Khi đó cập nhật trạng thái file này kèm số đo.
