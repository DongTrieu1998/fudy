# 0007. Windows trước

**Trạng thái:** đã chốt

## Bối cảnh

Mục tiêu dài hạn là đa nền tảng. Phần khó của Fudy (cửa sổ nổi, phím tắt, nhận biết ứng dụng) lại khác nhau nhiều nhất giữa các hệ điều hành. Wayland còn không cho ứng dụng tự đặt vị trí cửa sổ.

## Quyết định

Bản 1.0 chỉ hỗ trợ Windows. macOS và Linux ở P6. Từ đầu, mọi thứ riêng của hệ điều hành nằm trong `fudy-platform`, và lõi được build, test trên cả ba hệ.

## Đánh đổi

- Được: ra 1.0 sớm và hoàn thiện; đường sang hệ khác không bị khóa.
- Mất: người dùng macOS và Linux phải chờ. Interface nền tảng có thể phải sửa khi gặp hệ thứ hai.

## Xem lại khi

Có người đóng góp sẵn sàng nhận bảo trì một nền tảng sớm hơn.
