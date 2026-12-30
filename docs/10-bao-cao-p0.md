# 10. Báo cáo P0

**Kết luận:** Tauri đạt trên Windows, trong phần đã thử. Note dựng bằng lớp phủ trong suốt (cách B), chia hai lớp, theo [ADR 0009](adr/0009-cach-dung-cua-so-note.md). Lớp thứ hai chưa được thử, là việc đầu tiên của P1.

Đo ngày 30/12/2026. **Cách A:** mỗi note một cửa sổ. **Cách B:** một lớp phủ mỗi màn hình.

## Máy đo

| Nơi đo   | Cấu hình                                                           | Dùng để                      |
| -------- | ------------------------------------------------------------------ | ---------------------------- |
| Máy thật | Windows 11, 16 nhân, 24 GB RAM, một màn hình 1920×1080, tỉ lệ 100% | Kết luận                     |
| GitHub   | Windows, máy ảo không có card đồ họa                               | Bắt lỗi khi đổi code         |
| Linux ảo | Xvfb, máy ảo không có card đồ họa                                  | Dùng thử bằng chuột phím giả |

Máy thật **mạnh hơn máy tham chiếu** (4 nhân, 8 GB) ở [tài liệu 05](05-yeu-cau-cong-nghe.md), nên các chỉ tiêu ở đó vẫn là tạm.

## Kết quả từng thí nghiệm

| Mã   | Kết quả                 | Căn cứ                                                                                                                                     |
| ---- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| E-01 | Cách B đạt, A không đạt | Bảng số đo bên dưới                                                                                                                        |
| E-02 | Đạt với một màn hình    | Góc cong, bóng đúng ở 100%, 150%, 200%, xem bằng mắt. Tự đo bấm xuyên ở 100%: đúng mọi điểm, cả hai cách. Hai màn hình khác tỉ lệ chưa thử |
| E-03 | Đạt                     | 50 lần, không trượt: 95% dưới 130 ms (chỉ tiêu 150 ms), lâu nhất 206 ms                                                                    |
| E-04 | Đạt trên GitHub         | 30/30 lần, 95% dưới 1,1 ms, không đo thấy CPU khi nghỉ. Trên máy thật chỉ mới thử tay, xem "Chưa chắc"                                     |
| E-05 | Đạt với Telex           | Gõ thường, gõ nhanh, sửa giữa từ, gõ trong ô ghi nhanh đều đúng. VNI và bàn phím của Windows chưa thử                                      |
| E-06 | Đạt                     | Build và mở được cửa sổ trên Windows, macOS, Linux khi kiểm tra pull request. Khác biệt ở mục "macOS và Linux"                             |

## Số đo E-01 trên máy thật

Mỗi ô là trung vị của 3 lần, trong ngoặc là nhỏ nhất và lớn nhất. RAM và CPU tính như Task Manager: RAM là phần riêng đang nằm trong bộ nhớ (private working set), CPU là phần trăm của cả máy, chỉ ghi trung vị; lần cao nhất trong mọi trường hợp là 0,11%.

| Số note | Cách | Mở app (giây)      | RAM (MB)      | CPU khi nghỉ |
| ------- | ---- | ------------------ | ------------- | ------------ |
| 1       | A    | 0,69 (0,63–0,77)   | 95 (95–95)    | 0,03%        |
| 1       | B    | 0,72 (0,61–0,73)   | 104 (99–105)  | 0,01%        |
| 10      | A    | 2,05 (1,92–2,07)   | 289 (271–297) | 0,05%        |
| 10      | B    | 0,84 (0,71–0,85)   | 111 (108–116) | 0,09%        |
| 30      | A    | 31,41 (5,86–39,57) | 604 (570–610) | 0,01%        |
| 30      | B    | 1,05 (0,91–1,05)   | 134 (134–144) | 0,04%        |

| Chỉ tiêu                     | Cách A       | Cách B |
| ---------------------------- | ------------ | ------ |
| NFR-01: mở 10 note, 1,5 giây | Không đạt    | Đạt    |
| NFR-03: RAM 10 note, 300 MB  | Đạt, sát mức | Đạt    |
| NFR-04: RAM 30 note, 500 MB  | Không đạt    | Đạt    |
| NFR-05: CPU nghỉ, 0,5%       | Đạt          | Đạt    |

- Tính RAM chặt hơn, theo toàn bộ bộ nhớ app đã xin (private bytes), thì với 10 note A dùng 498 MB, B dùng 193 MB; với 30 note là 986 MB và 223 MB. Tính CPU theo một nhân thì với 10 note là 0,76% và 1,39%.
- Cách B được đo với **một** lớp. Có đủ hai lớp thì RAM và thời gian mở sẽ tăng, chưa đo.
- Đây là mở nóng. Lần đầu sau khi bật máy sẽ chậm hơn, chưa đo.
- Chưa tính bộ nhớ của card đồ họa, điều này **có thể làm lợi cho cách B** vì lớp phủ rộng cả màn hình. Cũng chưa tính ô ghi nhanh chạy ẩn. App thật sẽ tốn hơn.
- CPU đo trong 10 giây nên dao động nhiều, chỉ dùng để biết đạt hay không.

## Chưa chắc

- **Tự đo E-04 không chạy được trên máy thật:** 0 trên 30 lần có số đo. Nhiều khả năng Windows không cho hai cửa sổ thử lên trên cùng, nhưng không có log để chắc. Thử tay chuyển app thì tên hiện đúng.
- **E-03 không dư nhiều:** 1 trên 50 lần quá 150 ms, và 1 lần nữa sát mức đó. Phải đo lại trong app thật.
- **CHUOT-04 (vẩy nhanh rồi thả):** file kết quả ghi "Sai", người thử đã đính chính là bình thường.

## Chưa thử

- **Gõ:** kiểu VNI, bàn phím tiếng Việt của Windows.
- **Màn hình:** bấm xuyên ở 150% và 200%, hai màn hình khác tỉ lệ, đổi tỉ lệ khi note đang mở, rút màn hình.
- **Khác:** chạm và bút; app từ Store, app thu nhỏ hoặc đóng, app quyền quản trị ở phần nhận biết app.

Phần gõ, màn hình, chạm và bút thử trên app thật ở P1. Phần nhận biết app thử ở P3, khi làm F-CTX-01.

## macOS và Linux

- **macOS:** mới build và mở được cửa sổ. Chưa có bấm xuyên, nên lớp phủ còn chặn mọi cú bấm xuống desktop. Chưa có nhận biết app.
- **Linux X11:** chạy đủ các phần đã thử.
- **Linux Wayland:** không cho app đặt vị trí cửa sổ hay đọc vị trí con trỏ; phím tắt và nhận biết app không chạy.

Hai hệ này làm ở P6.

## Cách đo lại

Code và hướng dẫn nằm trong [`spikes/p0`](../spikes/p0/README.md), sẽ xóa khi thử xong lớp thứ hai.
