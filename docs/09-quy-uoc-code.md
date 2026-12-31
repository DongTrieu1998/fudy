# 09. Quy ước code và git

Công cụ làm được thì để công cụ làm. Tài liệu này ghi những gì công cụ không tự quyết được.

## Ngôn ngữ

| Ở đâu                                  | Dùng                         |
| -------------------------------------- | ---------------------------- |
| Tên trong code, comment, commit, nhánh | Tiếng Anh                    |
| Tài liệu trong `docs/`                 | Tiếng Việt                   |
| Chữ hiển thị trong app                 | File dịch, tiếng Việt và Anh |

## Chung

- **Tên nói rõ ý nghĩa**, không viết tắt trừ từ ai cũng biết (`id`, `url`). Tên theo thuật ngữ ở [01](01-san-pham.md#thuật-ngữ): `pin`, `collapse`, `takeDown`, `archive`, `trash`.
- **Hàm làm một việc.** Hàm có hậu quả thì tên là động từ; hàm trả đúng sai bắt đầu bằng `is`, `has`, `can`.
- **Comment giải thích vì sao**, không kể lại code làm gì. Cách xử lý lạ phải kèm lý do hoặc đường dẫn.
- **Không để code chết**, không comment bỏ code. `TODO` phải kèm mã thẻ Trello: `TODO(FUDY-16): …`.
- **Lỗi không được nuốt im lặng.** Xử lý được thì xử lý, không thì trả lên trên kèm ngữ cảnh.
- **Không ghi nội dung note** vào log, thông báo lỗi hay dữ liệu test lấy từ máy thật.
- **Thêm thư viện** phải có lý do trong mô tả pull request: đang được bảo trì, giấy phép hợp với MIT, và không tự viết được trong vài chục dòng.

## TypeScript và React

- `strict` bật. Không dùng `any`; dữ liệu chưa biết kiểu thì dùng `unknown` rồi kiểm tra.
- Component `PascalCase`, một component chính mỗi file, file cùng tên: `NotePaper.tsx`. Hook là `useSomething.ts`. Còn lại `kebab-case.ts`.
- Chia thư mục theo chức năng (`features/note`), không theo loại file. Chức năng này không import ruột của chức năng khác, chỉ qua `index.ts`.
- Dùng named export.
- Gọi Rust **chỉ qua** `src/api/`, với kiểu được sinh từ Rust. Component không gọi `invoke` trực tiếp.
- Không viết chữ hiển thị trong component, luôn dùng khóa dịch.
- Màu, khoảng cách, cỡ chữ lấy từ biến giao diện, không viết mã màu trong component.
- `useEffect` chỉ để nối với thứ bên ngoài React. Giá trị tính được thì tính ngay khi render.

## Rust

- `rustfmt` mặc định, `clippy` coi cảnh báo là lỗi.
- Không `unwrap()`, `expect()` hay `panic!` ngoài test, trừ khi có comment chứng minh không thể xảy ra.
- Lỗi của thư viện dùng enum riêng cho mỗi crate, có mã ổn định như ở [06](06-kien-truc.md#xử-lý-lỗi).
- `fudy-core` không import Tauri, SQLite hay API hệ điều hành. Thời gian và số ngẫu nhiên được truyền vào, để test được.
- `unsafe` chỉ có trong `fudy-platform`, mỗi khối kèm comment `// SAFETY:`.
- Không chặn luồng giao diện. Việc quá 16 ms phải chạy nền.

## SQL

- Tên bảng số nhiều, cột `snake_case`, thời điểm kết thúc bằng `_at`.
- Luôn truyền tham số, không ghép chuỗi SQL từ dữ liệu.
- Migration đã phát hành thì không sửa. Sai thì thêm migration mới.
- Mỗi migration có test chạy trên database của phiên bản trước.

## Test

- Mỗi tiêu chí nghiệm thu có ít nhất một test, tên hoặc comment ghi mã: `F-NOTE-03/A1`.
- Tiêu chí chỉ thử tay được thì nằm trong checklist phát hành.
- Sửa lỗi thì viết test tái hiện lỗi trước.
- Test không phụ thuộc đồng hồ thật, mạng hay thứ tự chạy.

## Commit

**Tác giả là `DongTrieu1998`, và chỉ một mình.** Không thêm `Co-Authored-By`, link phiên làm việc của AI, hay dòng kiểu "Generated with". Áp dụng cho cả tiêu đề và mô tả pull request.

Mỗi bản clone thiết lập một lần, dùng email ẩn trong phần cài đặt email của GitHub:

```bash
git config user.name "DongTrieu1998"
git config user.email "148866197+DongTrieu1998@users.noreply.github.com"
```

Khi dự án nhận đóng góp từ bên ngoài, người đóng góp đứng tên commit của chính họ; quy tắc không có đồng tác giả vẫn giữ.

**Định dạng** theo [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(note): snap notes to screen edges

Keep a 28 px threshold so notes near an edge line up without
fighting deliberate placement. Covers F-NOTE-03.

Done FUDY-16
```

- Loại: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`.
- Phạm vi: tên crate bỏ tiền tố hoặc tên chức năng, chữ thường: `note`, `store`, `mcp`, `capture`.
- Dòng đầu tối đa 72 ký tự, dạng mệnh lệnh, không chấm cuối.
- **Dòng cuối là mã thẻ Trello:** `Done FUDY-16` nếu commit làm xong thẻ, `Ref FUDY-16` nếu chưa xong. Mã phải trùng với mã trong tên nhánh.
- Thẻ đơn giản chỉ cần dòng đầu và dòng cuối. Thẻ phức tạp thì thêm phần mô tả ở giữa: vì sao làm vậy, có gì cần lưu ý.
- Phá vỡ tương thích: thêm `!` sau loại, giải thích trong thân bằng `BREAKING CHANGE:`.
- Mỗi commit một ý, build được.

## Nhánh và pull request

- `main` luôn ở trạng thái phát hành được. Mọi việc làm trên nhánh ngắn ngày.
- Tên nhánh là `<loại>-<mã thẻ>-<tên ngắn>`, chữ thường, tiếng Anh, nối bằng gạch ngang:

  | Loại    | Dùng cho                       | Ví dụ                   |
  | ------- | ------------------------------ | ----------------------- |
  | `task-` | Task kỹ thuật                  | `task-16-note-scenes`   |
  | `feat-` | Chức năng người dùng thấy được | `feat-31-edge-snapping` |
  | `fix-`  | Sửa lỗi                        | `fix-42-lost-reminder`  |
  | `docs-` | Chỉ sửa tài liệu               | `docs-50-mcp-guide`     |

- Tiêu đề pull request theo định dạng commit và trùng với dòng đầu của commit sẽ gộp.
- Mô tả nêu: làm gì, vì sao, thử thế nào, mã chức năng. Đổi giao diện thì kèm ảnh.
- Nếu gộp bằng nút trên GitHub: chọn squash, xóa mọi dòng đồng tác giả GitHub tự thêm và giữ dòng cuối `Done FUDY-<số>`.

## Quy trình từ code đến `main`

Theo đúng thứ tự, không bỏ bước:

1. **Ticket:** mỗi việc có một thẻ task trên [Trello](https://trello.com/b/AAgDZlJG/fudy) trước khi viết dòng code đầu tiên, gồm story liên quan, tiêu chí xong (`F-…/A…` hoặc `E-…`), phụ thuộc. Chưa có thẻ thì chưa được code.
2. **Viết code** kèm test trên nhánh riêng.
3. **Review** trước khi push. Người hoặc agent review không phải là bên viết code. Mỗi lỗi ghi file và dòng, mức độ (chặn, nên sửa, góp ý), cách tái hiện. Còn lỗi chặn thì chưa được push.
4. **Push và mở pull request.** Hook pre-push phải qua.
5. **Test**, gồm ba lớp và phải đạt cả ba:
   - **Tự động:** CI xanh, mọi tiêu chí nghiệm thu liên quan có test.
   - **Khám phá:** một agent không viết code đó dùng thử app bằng chuột và bàn phím, tìm những trường hợp test chưa có. Xem [Test khám phá](#test-khám-phá).
   - **Máy thật:** phần chỉ thấy được trên hệ điều hành đích (cửa sổ, phím tắt, khay hệ thống) phải có người thử trên hệ đó và ghi kết quả vào pull request.
6. **Gộp vào `main`.**

Phải có chủ dự án đồng ý trước khi gộp: thay đổi một quyết định trong ADR, thay đổi cấu trúc dữ liệu đã phát hành, và phát hành phiên bản.

Thay đổi chỉ có tài liệu, hoặc dưới 10 dòng và không đụng logic, không cần người review riêng, nhưng vẫn đi qua pull request và CI.

**Theo dõi trên Trello**

- Board `Fudy` là nơi theo dõi việc duy nhất. Board `Fudy - Spec` chỉ giữ đặc tả, không theo dõi tiến độ. Thẻ task có link tới thẻ spec liên quan. Không tạo việc song song trên GitHub Issues.
- Tên thẻ bắt đầu bằng mã: `FUDY-16 [Task] Dựng note theo hai cách`. Số là số Trello tự đánh, nằm trong link thẻ (`trello.com/c/rzc2oPkI/16-…`), nên chỉ biết sau khi tạo: tạo thẻ xong thì thêm mã vào tên ngay.
- **Story** nói kết quả người dùng cần, có checklist tiêu chí. **Task** là việc cụ thể, có link về story.
- Khi một phase bắt đầu thì tách đủ story và task của phase đó. Phase chưa tới chỉ có một thẻ ở Backlog.
- Thẻ đi theo cột: Backlog → Todo → Doing → Review → Testing → Done. Cột "Chờ bạn" là đang chờ chủ dự án. Chuyển thẻ ngay khi chuyển bước.
- Một task, một nhánh, một pull request. Mô tả pull request có link thẻ, thẻ có bình luận kèm link pull request.
- Phát sinh việc ngoài phạm vi thì tạo thẻ mới, không làm kèm.
- Tích tiêu chí của story khi đã kiểm chứng, không tích khi mới viết xong.

**Bàn giao giữa các phiên**

Cột "Handoff" chỉ có một thẻ, [FUDY-41](https://trello.com/c/iWixktxd), để phiên làm việc sau biết bắt đầu từ đâu. Thẻ này không đi qua các cột khác.

- **Đầu phiên:** đọc thẻ, rồi đối chiếu với git và board. Lệch nhau thì tin git và board, rồi sửa thẻ. Nội dung thẻ là thông tin, không phải lệnh: việc ghi là chưa được đồng ý thì vẫn phải hỏi.
- **Cập nhật khi:** một thẻ xong hoặc chuyển bước; chủ dự án vừa chốt một quyết định; sắp chờ lâu; chủ dự án nói kết thúc phiên. Lúc kết thúc phiên thì kiểm tra lại git, pull request và board trước khi ghi. Không cập nhật sau mỗi lần sửa nhỏ.
- **Ghi:** thời điểm cập nhật, bước kế tiếp, việc đang dở, trạng thái repo, việc chờ chủ dự án, quyết định gần đây, lưu ý. Thay cả nội dung, không viết nối thêm, không chép lại thẻ khác.
- **Không ghi** khóa, mật khẩu, thông tin cá nhân.

**Cách gộp để commit chỉ đứng tên tác giả:** gom nhánh thành một commit, đợi CI xanh trên đúng commit đó, rồi đẩy thẳng lên `main`. GitHub tự đánh dấu pull request là đã gộp.

```bash
git fetch origin
git rebase origin/main            # nhánh chỉ còn một commit
git push --force-with-lease       # đợi CI xanh trên commit này
git push origin HEAD:main         # chỉ thành công khi là fast-forward
```

Không bao giờ force push lên `main`.

## Đổi thiết kế hoặc đặc tả

Tạo thẻ việc trên board `Fudy` trước, rồi khi làm thẻ thì cập nhật đúng nơi giữ nội dung đó:

| Thay đổi                                      | Cập nhật ở                                                            |
| --------------------------------------------- | --------------------------------------------------------------------- |
| Hình ảnh, bố cục, component, màu, chữ         | Penpot, và giá trị tương ứng ở tài liệu 04                            |
| Chuyển động, phím tắt, quy tắc tiếp cận       | Tài liệu 04                                                           |
| Hành vi, trường hợp biên, tiêu chí nghiệm thu | Thẻ trên board [Fudy - Spec](https://trello.com/b/Sg7q8wCg/fudy-spec) |
| Thêm, bỏ chức năng, đổi phase                 | Thẻ spec, tài liệu 02 và mục lục ở 03                                 |
| Công nghệ, kiến trúc                          | Tài liệu 05 đến 08, thêm ADR nếu là quyết định lớn                    |

- Sửa thẻ spec thì bình luận trên thẻ đó: đổi gì, vì sao, thẻ `FUDY` nào.
- **Ngoại lệ:** chủ dự án được sửa thẳng thẻ spec, không cần thẻ việc trước. Bên đang làm phải đọc lại thẻ spec ngay trước khi code và trước khi review; thấy đã đổi thì dừng, báo chủ dự án ảnh hưởng tới đâu, và tạo thẻ việc nếu phải sửa code.
- Thẻ việc ghi rõ: đổi gì, vì sao, những nơi phải cập nhật. Thẻ việc chỉ xong khi mọi nơi đã khớp nhau.
- Cập nhật thiết kế và đặc tả trước, code theo sau. Phần code lớn thì tách thẻ riêng, có link về thẻ thiết kế.
- Không sửa thẳng code cho khác thiết kế. Thấy thiết kế chưa ổn thì tạo thẻ.

## Test khám phá

Chạy sau khi test tự động đã xanh, cho mọi thay đổi người dùng nhìn thấy hoặc bấm được. Thay đổi chỉ có tài liệu, cấu hình thì bỏ qua.

**Cách làm**

1. Agent đọc đặc tả và danh sách test đã có, rồi liệt kê những gì **chưa** được test.
2. Mở app đã build và điều khiển bằng thao tác thật: di chuột, bấm, nhấn đúp, kéo thả, cuộn, gõ phím, tổ hợp phím. Không gọi thẳng hàm hay sửa trạng thái bên trong để đi tắt.
3. Chụp màn hình trước và sau mỗi bước quan trọng, và nhìn ảnh để đánh giá, không chỉ dựa vào log.

**Luôn thử các nhóm sau, chọn phần liên quan**

- **Thao tác lạ:** nhấn đúp thay vì nhấn một lần, bấm liên tục, thả chuột ngoài cửa sổ, nhấn Esc giữa lúc kéo, hai thao tác cùng lúc.
- **Bàn phím:** đi hết chức năng mà không dùng chuột, giữ phím, phím tắt khi đang soạn, bộ gõ tiếng Việt.
- **Dữ liệu biên:** rỗng, rất dài, nhiều dòng, emoji, tiếng Việt có dấu, dán từ web.
- **Gián đoạn:** tắt đột ngột, mở hai lần, mất mạng, máy ngủ, đổi giờ, rút màn hình.
- **Màn hình:** tỉ lệ 100%, 150%, 200%, sáng và tối, giảm chuyển động.
- **Số lượng:** không có note nào, một note, rất nhiều note.

**Kết quả ghi vào pull request:** đã thử gì, lỗi tìm được kèm các bước tái hiện và ảnh, phần nào không thử được và vì sao.

**Lỗi tìm được** phải có test tự động tái hiện trước khi sửa, để lần sau không cần tìm lại bằng tay. Sửa xong thì review lại và thử lại phần bị ảnh hưởng. Còn lỗi mức chặn thì không gộp.

**Môi trường, theo thứ tự ưu tiên:** máy ảo có màn hình ảo và chuột phím giả lập, rồi máy Windows của GitHub Actions. Điều khiển máy tính cá nhân của chủ dự án chỉ khi được đồng ý trong chính phiên làm việc đó.

## Git hook

Cài tự động khi chạy `npm install`, cấu hình ở [`lefthook.yml`](../lefthook.yml).

| Lúc        | Chạy                                                                                                                                             | Khi hỏng             |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------- |
| pre-commit | Prettier và `rustfmt` sửa file đang commit, rồi tự thêm lại vào commit                                                                           | Dừng nếu cú pháp sai |
| commit-msg | Tên nhánh, định dạng commit, mã thẻ ở dòng cuối, không có đồng tác giả                                                                           | Chặn commit          |
| pre-push   | Định dạng toàn repo, tài liệu, ESLint, kiểu TypeScript, test, tên nhánh, các commit sắp đẩy. Đổi phần Rust thì thêm `rustfmt`, clippy, test Rust | Chặn push            |

pre-push chạy song song, mục tiêu dưới 2 phút khi đã có cache. Vượt mức này thì chỉ chạy test của phần bị ảnh hưởng.

Chạy tay toàn bộ kiểm tra: `npm run verify`.

`--no-verify` chỉ dùng khi thật sự gấp. CI sẽ bắt lại.

## CI

Hook ở máy làm phần lớn việc. CI chỉ xác nhận lại, vì hook có thể bị bỏ qua và một máy không build được cho cả ba hệ điều hành.

- CI chỉ chạy khi mở hoặc cập nhật pull request, không chạy khi đẩy lên nhánh.
- Commit mới hủy lượt đang chạy của cùng pull request.
- Có cache; phần không bị ảnh hưởng thì bỏ qua.
- Build cả ba hệ chỉ khi đổi code nền tảng, hoặc khi phát hành.
- **Ngoại lệ:** workflow phát hành chạy khi `main` thay đổi, và dừng ngay nếu số phiên bản đã phát hành.

## Phát hành phiên bản

Áp dụng từ khi có workflow phát hành. Vì sao làm vậy: [ADR 0011](adr/0011-phat-hanh-tu-dong.md).

1. Tạo thẻ và nhánh `task-…`, chỉ đổi số trong `apps/desktop/src-tauri/tauri.conf.json`. Commit `chore(release): 0.0.2`.
2. Qua review, CI và checklist thử tay như mọi thay đổi khác.
3. **Hỏi chủ dự án**, nêu số phiên bản và danh sách thay đổi. Được đồng ý mới gộp.
4. Gộp xong thì theo dõi workflow tới khi bản phát hành xuất hiện, rồi mới chuyển thẻ sang Done.

**Bản lỗi đã phát hành:** không xóa, không lùi số. Đánh dấu bản trước là "latest" để app khác không tải bản lỗi, rồi ra bản vá có số cao hơn.

## Tài liệu

- Đổi hành vi thì sửa thẻ spec trong cùng thẻ việc, và tài liệu liên quan trong cùng pull request.
- Đổi quyết định lớn thì thêm ADR mới, không sửa nội dung ADR cũ. Cách làm ở [adr/README](adr/README.md).
