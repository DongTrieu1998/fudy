# Thử rủi ro P0

Code thử nghiệm, sẽ bỏ đi sau P0. Hiện có khung app chạy được trên Windows, macOS, Linux (E-06) và các cách dựng note nổi để so sánh ([lộ trình](../../docs/02-lo-trinh.md#p0-thử-rủi-ro)). Phép đo đã có: [RAM, CPU, thời gian mở](#đo-một-lớp-và-hai-lớp) (E-01), [độ trễ ghi nhanh](#ghi-nhanh-và-độ-trễ-e-03) (E-03) và [nhận biết app đang ở trên cùng](#app-đang-ở-trên-cùng-e-04) (E-04); số đo một lớp trên máy Windows thật ở [báo cáo P0](../../docs/10-bao-cao-p0.md), hai lớp thì chưa đo trên máy thật.

## Cách chạy

Cần Rust bản ổn định. Riêng Linux cần thêm gói hệ thống (tên trên Ubuntu): `libwebkit2gtk-4.1-dev`, `librsvg2-dev`.

```bash
cd spikes/p0/src-tauri
cargo run                                           # mở cửa sổ điều khiển (xem Bảng điều khiển)
cargo run --release -- --scene windows --notes 10   # cách A, không có cửa sổ điều khiển
cargo run --release -- --scene overlay --notes 10   # cách B, một lớp
cargo run --release -- --scene layers --notes 10    # cách B, hai lớp
cargo run --release -- --smoke                      # tự thoát khi giao diện đã hiện
cargo run --release -- --click-test out              # tự thử bấm xuyên
cargo test
```

## Bảng điều khiển

Mở app không tham số (bấm đúp file `.exe`). Cửa sổ có bốn mục, không cần dòng lệnh:

1. **Mở note:** như trước.
2. **Đo tự động:** chạy lần lượt `--measure`, `--foreground-test`, `--capture-test`, `--click-test`, mỗi lệnh là một tiến trình của chính file đang chạy. "Đo nhanh" thêm `--quick` cho `--measure`. Một bước hỏng thì các bước sau vẫn chạy; câu "Đo xong cả bốn bước" chỉ hiện khi cả bốn đều đo được. "Đo xong" hay "không đo được" lấy từ mã thoát (riêng `capture` và `click-test` thoát 1 cả khi đo đủ mà có lỗi, nên đọc thêm file kết quả); đạt hay không thì xem trong báo cáo. Nút đầy đủ ghi "Đo đầy đủ (7–10 phút)". Bấm đúp thì cú bấm thứ hai bị bỏ. Trước khi đo, app đóng note và nhả `Ctrl+Alt+N`. Cửa sổ điều khiển thu về 600×640 (bỏ phóng to), xong thì trả lại cỡ và chỗ cũ. Ở bước đo RAM, CPU, thời gian mở, nó nằm ở góc dưới phải và luôn nằm trên, để bấm Fudy trên thanh tác vụ là tới được nút "Dừng" dù note đang che (đừng nhấn Esc: note đóng thì lần đo đó hỏng); trong ba bước sau nó được thu nhỏ. Trên Windows, app giữ máy và màn hình không ngủ tới khi đo xong (`SetThreadExecutionState`); hệ khác thì không làm gì, phải tự tắt chế độ ngủ. Màn hình chờ và khóa tự động vẫn phải tự tắt, và nên tắt Unikey, EVKey trong lúc đo. Đo đầy đủ khoảng 7 đến 10 phút (ước từ mã), đo nhanh khoảng 2 phút (đo trên Xvfb).
3. **Thử tay:** 35 mục có mã cố định (`LOP`, `GO`, `GOC`, `CHUOT`, `NHANH`, `APP`), khai báo ở `src-tauri/src/checklist_items.rs`, và hai ô gõ thử tiếng Việt. Chữ gõ thử không rời khỏi trang, chỉ lưu có khớp câu mẫu hay không.
4. **Kết quả:** thư mục `Fudy-P0-ket-qua` trong Documents (không có thì trong thư mục nhà), và nút mở nó.

Trong thư mục có `report.md`, `report.json`, `foreground.json`, `capture.json`, `click-test.json`, `do-tu-dong.json`, `checklist.md`, `checklist.json`. Đầu mỗi lượt đo, `foreground.json`, `capture.json`, `click-test.json` cũ được đổi tên thành `*-truoc.json` (đè bản trước nữa), nên file không có `-truoc` là của lượt này; đổi tên không được thì bước đó không đo và màn hình nói rõ. Riêng `click-test.json` chưa đo xong (không có `points`) thì không đổi tên đè lên `click-test-truoc.json`, `do-tu-dong.json` ghi lại ở `notes`; nếu lượt này không tới bước 4 thì file dở đó vẫn còn. `report` cũ do `--measure` tự giữ thành `report-truoc`. `do-tu-dong.json` ghi giờ UTC bắt đầu, kết thúc, kiểu đo, đã dừng hay chưa, trạng thái và câu kết quả từng bước; ghi sau mỗi bước, bị tắt ngang thì `finishedAtUtc` là `null`. Checklist tự lưu sau khoảng nửa giây và khi đóng app, mở lại thì nạp lại. File đang bị chương trình khác giữ thì app thử lại, báo lỗi ở đáy cửa sổ và giữ câu trả lời để ghi sau. Lúc mở app mà không đọc được `checklist.json` thì app không ghi đè và nói câu trả lời sẽ không được lưu; hết nguyên nhân thì lần sửa tiếp theo đọc lại file cũ, gộp vào rồi lưu. Ô gõ thử lưu theo chữ đang có trong ô: trống thì không có kết quả, khác câu mẫu (kể cả gõ dở) là "không khớp". File `checklist.json` hỏng được đổi tên thành `checklist-hong-<số>.json`. Checklist kèm hệ điều hành, cỡ và tỉ lệ màn hình, giờ UTC; không kèm tên máy, tên người dùng hay đường dẫn. Ghi chú được lưu nguyên văn.

**Dừng giữa chừng:** "Dừng", đóng cửa sổ hay tắt ngang app đều tắt cả cây tiến trình: app giữ stdin của lệnh đo, lệnh đo giữ stdin của tiến trình con của nó, stdin đóng thì thoát.

**Giới hạn:**

- `report.json` là ngoại lệ: bước đo đầu tiên không chạy được thì `report` cũ còn nguyên tên; xem `do-tu-dong.json`.
- Dừng giữa chừng thì thư mục tạm `fudy-p0-foreground-*` hay `fudy-measure-profile-*` có thể bị bỏ lại.
- Bước độ trễ ô ghi nhanh để lại thư mục `fudy-p0-decoy` (hồ sơ webview của cửa sổ đóng vai app khác) trong thư mục tạm của máy; xóa tay được.
- Đang thử nhận biết app, hai cửa sổ thử liên tục giành tiêu điểm, có thể phải bấm "Dừng" hơn một lần.
- Ở bước độ trễ ô ghi nhanh, cửa sổ đóng vai app khác che cửa sổ điều khiển trên màn hình nhỏ (thấy ở 1280×1024) và liên tục giành lại tiêu điểm; muốn dừng thì chờ bước sau hoặc đóng app từ thanh tác vụ.
- Cách B che cả màn hình; trên Linux không có compositor, lúc đo sẽ không thấy tiến độ.
- Linux: thư viện phím tắt (global-hotkey 0.8) không gửi ngay lệnh nhả phím, app phải gọi nhả hai lần.
- Mở hai bản app cùng lúc thì chúng ghi đè checklist của nhau.
- Phần hai lớp mới chạy `--click-test` ba lượt và `--measure` một lượt trên một máy Windows thật, và thử tay một phần. Những gì đã thử ở máy thật xem [báo cáo P0](../../docs/10-bao-cao-p0.md).

## Các cách dựng note

- **A (`windows`):** mỗi note một cửa sổ trong suốt, không viền, không bóng của hệ điều hành, không lên thanh tác vụ, luôn nằm trên.
- **B (`overlay`):** mỗi màn hình có note thì có một lớp phủ trong suốt đúng bằng vùng làm việc (chừa thanh tác vụ), chứa các note của màn hình đó.
- **B hai lớp (`layers`):** như B nhưng mỗi màn hình có hai lớp phủ, xem [Hai lớp](#hai-lớp-fudy-37).

Các cách dùng chung HTML, CSS, JS và chung cách xếp chỗ. `--notes` nhận từ 1 đến 30; note được chia lần lượt cho các màn hình.

**Đóng note:** nhấn Esc khi một note hoặc cửa sổ điều khiển đang nhận phím, hoặc bấm "Đóng note". Chạy bằng `--scene` thì đóng hết note là thoát app; cũng có thể đóng từng cửa sổ bằng Alt+F4, hoặc Ctrl+C ở terminal (bản release trên Windows không nhận Ctrl+C). Đóng cửa sổ điều khiển thì app thoát.

Esc chỉ có tác dụng khi note đang nhận phím đã tải xong. Trên Linux không GPU, với 30 note ở cách A, việc này có thể mất khoảng 20 s; cần kiểm tra lại trên Windows.

Khi mở note từ cửa sổ điều khiển, cửa sổ này được đưa lên trên note ở mọi cách. Bấm vào note thì note (ở cách B là cả lớp phủ) có thể che lại nó; khi ấy nhấn Esc để đóng.

## Hai lớp (FUDY-37)

Thử [ADR 0009](../../docs/adr/0009-cach-dung-cua-so-note.md): lớp **ghim** luôn ở trên, lớp **thường** là cửa sổ bình thường nên app khác che được; bấm một note trong đó thì cả nhóm nổi lên, vẫn dưới lớp ghim. Lúc mở, note số lẻ (Note 1, 3, …) được ghim. Cả hai lớp được tạo sẵn cho mỗi màn hình có note, kể cả lớp đang trống. Trên Windows mọi cửa sổ note có `WS_EX_TOOLWINDOW`, nên không vào Alt+Tab.

Nút **Ghim** ở chân note chuyển note sang lớp kia: Rust nâng lớp thường (nếu là đích) mà không trao tiêu điểm, trang đích vẽ note, chờ vẽ xong rồi trang nguồn mới bỏ note. Nhờ vậy note không nháy và không mất nếu trang đích chậm hay hỏng.

**Giới hạn:**

- Trang đích không bao giờ trả lời thì note vẫn ở trên màn hình nhưng nút của nó đứng ở trạng thái tắt, màu có thể không khớp lớp; đóng rồi mở lại note.
- Chưa kéo được note sang màn hình khác; hai lớp chiếm thêm bộ nhớ (xem phép đo).
- Linux: hai lớp thấp hơn vùng làm việc 2 px, vì openbox coi cửa sổ to bằng màn hình là toàn màn hình và đè lớp thường lên lớp ghim.
- macOS chưa nâng được lớp thường và chưa bấm xuyên.
- Trên một máy Windows thật (một màn hình, tỉ lệ 100%): sau hai lần Win+D, note ghim và một note bỏ ghim vẫn hiện, còn note bỏ ghim kia bị app khác che; bấm vào nhóm thì nó vẫn **không** nổi lên, vì Windows vẫn coi lớp thường là cửa sổ đang hoạt động. Mỗi cú bấm note giờ tự nâng cả lớp thường (`raise_layer`); chạy lại trên cùng máy thì cả nhóm nổi lên. Trong một lần chạy, lớp thường bị che kín vẫn vẽ kịp khi bỏ ghim; lúc đó trang báo `visible`, tức WebView2 không coi nó là ẩn. Tỉ lệ khác và nhiều màn hình chưa thử.

## Bấm xuyên

Ở mọi cách, chỉ tờ giấy nhận chuột. Bấm vào vùng bóng, góc cong trong suốt hay khoảng trống giữa các note thì trúng cửa sổ bên dưới. Giao diện lấy đúng đường viền giấy đã vẽ (`ui/scene.js`) gửi cho Rust, nên hai nơi không lệch nhau. Cửa sổ vừa mở, chưa gửi đường viền, thì không chặn chuột ở đâu cả (trừ macOS). Ở cách B, trong lúc đang kéo một note thì cả lớp phủ nhận chuột, tới khi đường viền mới đến nơi sau lúc thả; nhờ vậy cú bấm ngay sau khi thả không rơi xuống cửa sổ bên dưới.

**Lấy lại phím để nhấn Esc:** bấm xuống cửa sổ bên dưới thì phím đi theo cửa sổ đó. Bấm vào một tờ giấy rồi nhấn Esc, hoặc dùng "Đóng note" ở cửa sổ điều khiển.

| Hệ      | Cách làm                                                                                                                                                                                                   |
| ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux   | Đặt vùng nhận chuột (input shape) cho cửa sổ; chỉ đặt lại khi mở, kéo xong hoặc đổi cỡ                                                                                                                     |
| Windows | Hook chuột mức thấp (`WH_MOUSE_LL`, luồng riêng) bật tắt `WS_EX_TRANSPARENT` trên cửa sổ luôn có `WS_EX_LAYERED`, khi con trỏ qua mép giấy. Đang giữ nút chuột thì không đổi. Máy nghỉ thì hook không chạy |
| macOS   | Chưa làm: cả cửa sổ vẫn nhận chuột, lớp phủ B vẫn chặn desktop (bấm vào màn hình một lần rồi nhấn Esc để đóng)                                                                                             |

**Tự thử:** `--click-test <thư mục ra>` mở một cửa sổ nền (tiến trình thứ hai) rồi bấm giả lập vào giữa giấy, vùng bóng, góc cong, khoảng trống, ở cả ba cách, và ghi cửa sổ thật sự nhận vào `click-test.json`. Với hai lớp còn thử: app khác che lớp thường, bấm để nhóm nổi lên, thứ tự chồng, đổi ghim (đọc liên tục một điểm trên giấy để bắt nháy), bỏ ghim cả khi app khác che kín lớp thường (ghi ở `painted by` trang đích vẽ kịp theo khung hình hay phải chờ hẹn giờ 200 ms), và trên Windows thêm thanh tác vụ/Alt+Tab và Win+D. Lúc đổi ghim, điểm trên giấy được đọc tới khi trang đích báo đã vẽ (tối đa 5 giây); hai lần đọc cách nhau quá 50 ms, hoặc trang đích không báo, thì điểm đó ghi `notTried`. Win+D chỉ được tính khi cửa sổ nền cạnh các note biến mất khỏi màn hình; không thấy nó biến đi, trở lại hay lên trước thì các điểm sau ghi `notTried` kèm lý do, và không nhấn tiếp. U2 nằm ở nửa màn hình không có cửa sổ nền, nên chỉ được bấm khi còn thấy giấy của nó (không thấy thì tính là sai). Mục `observed` chỉ để ghi lại, không chấm. Mã thoát khác 0 nếu có điểm sai hoặc không thử được. Linux không bật compositor thì các điểm đọc màu màn hình được ghi `skipped`, không tính là sai. Windows dùng `SendInput`; Linux X11 cần `xdotool`; macOS không thử được. Không chạm chuột, bàn phím trong lúc chạy.

**Trước khi chạy trên Windows:** lưu việc đang làm, đóng hoặc thu nhỏ các app khác. Bước này bấm chuột thật và nhấn Win+D, mọi cửa sổ bị thu nhỏ và có thể vẫn còn thu nhỏ khi xong.

**Phải thử trên máy thật:** bấm xuyên ở tỉ lệ 150%, 200%, tọa độ âm và hai màn hình khác tỉ lệ trên Windows mới chỉ có unit test (Linux đã chạy tỉ lệ 200% trên màn hình ảo). Trên Windows còn phải xem: note có mất hình hay nháy không; cảm ứng và bút (cú chạm không rê chuột trước); cửa sổ chạy quyền quản trị.

**Khi app bị treo:** trên Windows, chuột cả máy có thể giật nhẹ lúc con trỏ qua mép giấy (mỗi lần chờ tối đa 50 ms, rồi nghỉ 500 ms mới hỏi lại), và note chưa đổi trạng thái cho đến lần di hoặc nhấn chuột sau khi app trả lời lại.

Nếu một cửa sổ note không vẽ được, app đóng mọi note, ghi lỗi ra stderr và báo ở cửa sổ điều khiển; chạy bằng `--scene` thì thoát với mã 1.

**Thời gian mở trên Linux không GPU không đại diện cho Windows.** Với 30 note, cách A mất 19,6 s, hoặc 8,3 s khi đặt `WEBKIT_DISABLE_DMABUF_RENDERER=1`; cách B mất 1,3 s.

**Giới hạn:**

- Cách B chưa kéo được note sang màn hình khác (note dừng ở mép); cách A kéo được.
- Cách B: lớp phủ không đổi cỡ khi đổi độ phân giải lúc đang mở; đóng rồi mở lại note.
- Cỡ chữ hệ thống 150% làm cách A cắt nội dung cửa sổ, cách B tràn mép phải màn hình. Phải đo ở E-02.
- Cách A: khi các note đè nhau, thứ tự chồng không cố định.
- Cách A: đóng giữa lúc đang mở mất 2 đến 5 giây trên máy không GPU.
- Cách A: app tự dời cửa sổ theo con trỏ, không dùng lệnh kéo của hệ điều hành, nên không có các tiện ích đi kèm lệnh đó (ví dụ hít vào cạnh màn hình). Kéo giữa hai màn hình khác tỉ lệ trên Windows, note có thể nhấp nháy hoặc lệch khỏi con trỏ ở ranh giới; độ mượt khi kéo cũng phải thử trên máy thật.
- Cách A: rê chuột tiếp trong vài mili giây sau khi thả thì note dừng lệch theo, đo được 10 đến 20 px. Kéo được note ra gần hết màn hình, chỉ còn vài px; bản thật phải giữ lại một phần.
- Linux chỉnh riêng cỡ chữ (ví dụ `GDK_DPI_SCALE=1.5`): bấm xuyên vẫn theo đúng giấy đã vẽ, nhưng `--click-test` báo sai ở cách A và B vì note to hơn chỗ đã xếp.
- Linux không bật compositor thì vùng trong suốt hiện màu đen, với cách B là che cả màn hình.
- Wayland không cho app đọc vị trí con trỏ hay đặt vị trí cửa sổ, nên cách A không kéo được note và cách xếp chỗ của A có thể không đúng.

`--smoke` thoát với mã 0 khi mọi cửa sổ đã vẽ xong những gì nó chứa. Quá 30 giây thì thoát với mã 1. Tham số sai, kể cả số note ngoài 1 đến 30, thoát với mã 2. Linux không có màn hình thì thoát với mã 101; khi đó chạy qua `xvfb-run -a dbus-run-session --`. Thiếu `dbus-run-session`, GTK có thể đứng chờ dịch vụ `xdg-desktop-portal` hơn 30 giây trước khi mở cửa sổ.

Giao diện là HTML, CSS, JS tĩnh trong `ui/`, được nhúng vào file chạy lúc build. Kiểu giấy lấy từ [bản mẫu](../../design/prototype/index.html); `ui/grain.png` là vân nhám do đoạn vẽ của bản mẫu tạo ra, thu về 420 px.

## Đo một lớp và hai lớp

```bash
cargo run --release -- --measure <thư mục ra>           # đủ: 1, 10, 30 note, mỗi trường hợp 3 lần, vài phút
cargo run --release -- --measure <thư mục ra> --quick   # rút gọn cho CI: 1, 10 note, 1 lần, đo ngắn
```

Lệnh ghi `report.md` (bảng một lớp so với hai lớp, cách A đã bị loại nên không đo nữa; đối chiếu chỉ tiêu ở [tài liệu 05](../../docs/05-yeu-cau-cong-nghe.md), cách đo) và `report.json` (từng lần đo). Báo cáo không chứa tên máy, tên người dùng hay đường dẫn. Mỗi lần đo mở note thật trong một tiến trình mới, nên **đừng đụng chuột, bàn phím khi đang đo**, và đóng hoặc thu nhỏ các app khác: lớp thường bị che hoàn toàn thì ngừng vẽ và số đẹp hơn thật, nên trang nào bị ẩn thì lần đo đó tính là hỏng. Mã thoát khác 0 nếu có trường hợp không lần nào đo được thời gian mở, RAM hoặc CPU. Trên Linux không có màn hình thì chạy qua `xvfb-run -a dbus-run-session --`.

**Đọc số cho đúng:**

- Đây là **mở nóng** (app vừa chạy trước đó), không phải lần mở đầu tiên sau khi bật máy.
- **Bộ nhớ của card đồ họa không được tính**; lớp phủ, nhất là hai lớp, có thể tốn thêm ở đó mà số đo không thấy.
- Trong lúc đo phải **tắt chế độ ngủ và khóa màn hình, cắm sạc**, không đụng chuột, bàn phím, không mở app khác.
- Đóng một note giữa lúc đo thì lần đó tính là hỏng. Dừng phép đo giữa chừng thì báo cáo ghi "CHƯA ĐO XONG" và không kết luận gì.
- Đo lại vào cùng thư mục thì báo cáo đã xong của lần trước được đổi tên thành `report-truoc`, chỉ giữ một lần gần nhất.
- Lúc đo không có ô ghi nhanh; app thật giữ sẵn ô này nên tốn thêm RAM.
- RAM trên Windows có hai số, chưa chốt chỉ tiêu dùng số nào: private bytes (qua crate `sysinfo`) và private working set, số Task Manager hiện (đọc `Win32_PerfRawData_PerfProc_Process` bằng PowerShell). Phép đo không cần `unsafe`.
- macOS chỉ đo được thời gian mở: tiến trình của WKWebView không phải con của app.
- Bản release trên Windows không in gì ra cửa sổ lệnh; chờ nó thoát bằng `Start-Process -Wait` rồi mở `report.md`.

## Ghi nhanh và độ trễ (E-03)

Mở app không tham số thì `Ctrl+Alt+N` mở ô ghi nhanh từ mọi ứng dụng, Esc ẩn ô. Ô được tạo sẵn và ẩn. Phím tắt đã bị app khác giữ thì cửa sổ điều khiển báo. Ô chưa lưu gì.

```bash
cargo run --release -- --capture-test <thư mục ra>   # ghi capture.json, khoảng nửa phút
```

Lệnh đo mở thêm một tiến trình đóng vai app khác (chính file chạy với `--capture-decoy`). Trong lúc đo đừng đụng chuột, bàn phím. Mỗi lần trong 50 lần:

1. App kia gõ một phím thử và phải tự nhận được nó, để chắc nó đang giữ bàn phím.
2. App kia nhấn `Ctrl+Alt+N`, **nhả cả ba phím**, rồi gõ chữ `a`, nghỉ 5 ms giữa hai chữ, không đợi tin gì từ ô. Nhịp đo được thực tế ghi ở `letterIntervalMs`.
3. Trước đó ô phải đang ẩn và đã cạn chữ cũ: trang của ô trả lời một lượt ping rồi im 200 ms. Chữ chỉ được tính khi phím tắt của chính lần này đã tới.
4. Số đo là từ ngay trước lệnh nhấn đến khi sự kiện `input` đầu tiên của ô tới được Rust.

Cách này tránh hai sai số: chữ gửi sớm chỉ rơi vào app kia (đếm ở `lettersElsewhere`) và chữ sau vẫn đến; không phải đợi ô báo đã nhận tiêu điểm rồi mới gửi. Số đo dùng một đồng hồ (`Instant` của tiến trình chính), **gồm cả** đường ống tới app kia, độ trễ từ webview sang Rust và tối đa một nhịp gõ, nên hơi xấu hơn thực tế. `chordSentMs` (app kia báo đã gửi xong tổ hợp, để tách trễ của phép đo khỏi trễ của ô), `hotkeyMs` (phím tắt tới Rust) và `focusMs` (ô nhận tiêu điểm) để tham khảo.

**Kiểm tra chức năng** (ghi ở `checks`), sau 50 lần đo, mỗi loại 3 lượt, ô đã từng đóng bằng Esc: mở lại rồi gõ 3 chữ thì ô phải đủ cả 3 (`typed-after-reopening`); mở rồi Esc ngay thì một lần Esc phải đóng (`one-esc-closes`). Chỉ có kết quả đúng hay sai rời khỏi trang, nội dung ô thì không. Hỏng một lượt là "không đạt" và mã thoát 1, vì đây là lỗi chức năng chứ không phải máy chậm.

**Lần trượt:** quá 2 giây ô không nhận được chữ (`timeout`), hoặc trong nửa sau của 100 ms kể từ chữ đầu, ô không nhận thêm chữ hay app kia lại nhận chữ (`focus-lost`), hoặc ô không cạn được chữ cũ trong 10 giây (`not-drained`), hay không ẩn được (`box-visible`). Lần trượt được tính là chậm hơn mọi lần đo được; phân vị (lấy theo hạng gần nhất) hay max rơi vào lần trượt thì ghi `null`. **Đạt** khi ít nhất 95% số lần, kể cả lần trượt, dưới 150 ms.

Mã thoát: 0 khi đo được, **kể cả khi "không đạt" vì chậm** (xem `summary.verdict`), để máy ảo chậm trên CI không làm đỏ; 1 khi không đo được hoặc đo không đủ 50 lần (không lấy được phím tắt, app kia không giữ được bàn phím, quá 300 giây, không lần nào ô nhận được chữ, không ghi được file) hoặc khi kiểm tra chức năng hỏng; khi đo không đủ, `capture.json` vẫn giữ các lần đã đo, `complete` là `false` và `verdict` là "chưa đủ"; 2 khi sai tham số.

**Cần thử tay trên Windows:** mở app, mở 10 note, chuyển sang Notepad, nhấn `Ctrl+Alt+N`, nhấn Esc rồi gõ tiếp: chữ phải vào Notepad.

**Giới hạn:**

- Chưa chốt: bấm ra ngoài thì ô vẫn hiện nhưng mất bàn phím (nhấn lại phím tắt để lấy lại).
- Chưa chốt: mở note khi ô đang hiện thì ô có thể bị che.
- Chưa chốt: tắt bản app đang giữ phím tắt thì bản còn lại không tự lấy lại.
- Số đo trên CI hay máy ảo không thay cho máy Windows thật.
- Ô được mở lại sau vài trăm ms, chưa đo lần mở sau khi máy để yên lâu (webview bị giảm tốc hay đẩy ra khỏi RAM).
- App kia không chạy quyền quản trị. Windows có thể chặn hoặc đổi hành vi khi app đang ở trên cùng chạy quyền cao hơn.
- Linux: thư viện phím tắt đọc sự kiện mỗi 50 ms, nên số đo cộng thêm 0 đến 50 ms. Chỉ chạy trên X11; Wayland thuần thì phím tắt không chạy và app không báo được.
- macOS: chưa thử. Ẩn ô không trả bàn phím về app trước, và lệnh đo cần quyền Accessibility.
- `Ctrl+Alt` trùng AltGr trên một số bàn phím châu Âu.

## App đang ở trên cùng (E-04)

Mở app không tham số thì cửa sổ điều khiển hiện "App đang ở trên cùng: <tên file chạy>". Chính Fudy bị bỏ qua: quay lại Fudy vẫn thấy app vừa dùng. App chỉ đọc tên file chạy, không đọc tiêu đề cửa sổ, không ghi tên ra file hay log.

App nghe sự kiện của hệ điều hành, **không quét liên tục**:

- **Windows:** `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND`, `MINIMIZESTART/END`), ngoài tiến trình. Sự kiện có thể đến trước khi đổi xong và thu nhỏ không phải lúc nào cũng báo đổi cửa sổ, nên sau mỗi sự kiện có **một** hẹn giờ 100 ms nhìn lại một lần. Riêng khung app Store chưa có app bên trong thì nhìn lại tối đa 10 lần, cách nhau 200 ms, rồi dừng. Thanh tác vụ và ô Alt+Tab được bỏ qua. App từ Store nằm trong khung của `ApplicationFrameHost`, tên lấy từ cửa sổ con của nó.
- **Linux X11:** `PropertyNotify` của `_NET_ACTIVE_WINDOW` trên cửa sổ gốc, tên lấy theo `_NET_WM_PID`. Trình quản lý cửa sổ không hỗ trợ thì báo "chưa hỗ trợ".
- **macOS: chưa hỗ trợ.**

```bash
cargo run --release -- --foreground-test <thư mục ra>   # ghi foreground.json, khoảng nửa phút
```

Lệnh đo chép file chạy sang thư mục tạm thành `fudy-decoy-a` và `fudy-decoy-b`, mở hai cửa sổ, chuyển qua lại 30 lần rồi xóa thư mục. Tiến trình đo không có cửa sổ, chỉ nghe. Trong lúc đo đừng đụng chuột, bàn phím. Số đo từ ngay trước lệnh chuyển tới khi bộ nghe có tên đúng, **gồm cả** đường ống tới app kia và lúc nó tự đưa cửa sổ lên; trên Windows, nếu `SetForegroundWindow` bị từ chối thì thư viện cửa sổ (tao) giả lập một lần nhấn Alt rồi gọi lại, thời gian đó cũng nằm trong số đo. **Trượt:** quá 2 giây (`timeout`), báo tên khác hoặc không đọc được tên trong lúc chuyển hay 300 ms sau đó (`wrong-app`; báo cáo chỉ ghi "app khác"), hoặc không đưa được app còn lại lên trước (`not-ready`). Lần trượt tính là chậm nhất. **Đạt** khi p95 dưới 200 ms. `idleCpu` là CPU của tiến trình nghe trong 10 giây không chuyển gì (không gồm webview của app thật); không đo được thì ghi lý do. Windows đo CPU theo bước khoảng 15,6 ms.

**Quá giờ:** sau 240 giây (ví dụ hầu hết các lần đều trượt, mỗi lần chờ nhiều giây) lệnh ghi các lần đã đo, tắt hai app thử, xóa thư mục tạm rồi thoát với mã 1. Chưa lần nào đo được thì báo cáo cũ đã đủ (`complete: true`) được giữ nguyên.

Mã thoát: 0 khi đo được, kể cả "không đạt" vì chậm; 1 khi không đo được, không lần nào nhận đúng, quá 240 giây hoặc không ghi được file (báo cáo khi đó có `complete: false`, `verdict` "chưa đủ"); 2 khi sai tham số. Lệnh bị tắt giữa chừng thì `foreground.json` cũ còn nguyên, nhưng thư mục tạm `fudy-p0-foreground-*` bị bỏ lại.

**Cần thử tay trên Windows** (chưa thử trên máy thật), xem dòng "App đang ở trên cùng" sau mỗi bước rồi bấm lại vào Fudy:

- Chuyển qua Notepad, trình duyệt bằng chuột, Alt+Tab (nhanh và giữ lâu), bấm thanh tác vụ, Win+D.
- App từ Store (Máy tính, Cài đặt): phải ra tên của app, không phải `ApplicationFrameHost.exe`, cả lúc mới mở và lúc khôi phục từ thu nhỏ.
- App chạy quyền quản trị (Task Manager): ra tên hoặc "không đọc được tên", không được giữ tên app trước.
- Thu nhỏ app đang ở trên, đóng app đang ở trên, chuyển thật nhanh nhiều lần: trạng thái cuối phải đúng.

**Giới hạn:**

- Đóng app đang ở trên mà Fudy nhận tiêu điểm ngay sau đó thì dòng này vẫn ghi tên app đã đóng.
- Linux: chỉ thấy app X11; trong phiên Wayland chỉ thấy app chạy qua XWayland. Tên dựa vào `_NET_WM_PID` do app tự khai: app không khai thì "không đọc được tên", app trong sandbox có thể khai sai. Tiến trình của người dùng khác chỉ đọc được 15 ký tự đầu của tên.
- Windows: app Store mở lâu hơn khoảng 2 giây có thể vẫn "không đọc được tên" cho tới lần chuyển app kế tiếp.
- Linux: mở Fudy trước trình quản lý cửa sổ thì báo "chưa hỗ trợ" cho tới khi mở lại Fudy.
- Linux: hiện desktop trống (Win+D) mà app chưa thu nhỏ thì có thể vẫn ghi tên app vừa dùng.
- Đừng chạy hai lệnh đo cùng lúc: hai lần đo giành tiêu điểm của nhau và dùng app thử trùng tên.
- Số đo trên Xvfb hay máy ảo CI không thay cho máy thật.

## Khác biệt giữa ba hệ

| Điểm             | Windows                                                                                                         | macOS                            | Linux                                                                               |
| ---------------- | --------------------------------------------------------------------------------------------------------------- | -------------------------------- | ----------------------------------------------------------------------------------- |
| Webview          | WebView2, máy phải có sẵn runtime                                                                               | WKWebView của hệ điều hành       | WebKitGTK 4.1, cài thêm gói hệ thống                                                |
| Biểu tượng       | `icons/icon.ico` nhúng vào file `.exe`                                                                          | Chưa có, vì chưa đóng gói `.app` | `icons/icon.png`                                                                    |
| Chạy `--smoke`   | Bản release là app đồ họa, shell phải chờ nó thoát                                                              | Chạy thẳng                       | Cần màn hình, CI dùng `xvfb-run`                                                    |
| Kiểm tra trên CI | clippy, test, build, mở cửa sổ, tự thử bấm xuyên, tải lên file chạy, đo rút gọn, đo ghi nhanh, đo nhận biết app | build, mở cửa sổ                 | fmt, clippy, test, build, mở cửa sổ, đo rút gọn, tự thử bấm xuyên, đo nhận biết app |

Bản release trên Windows không in được thông báo lỗi ra cửa sổ lệnh; dựa vào mã thoát.
