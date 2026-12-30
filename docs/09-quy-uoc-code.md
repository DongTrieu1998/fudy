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
- **Không để code chết**, không comment bỏ code. `TODO` phải kèm số issue: `TODO(#12): …`.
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
fighting deliberate placement.

Refs: F-NOTE-03
```

- Loại: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`.
- Phạm vi: tên crate bỏ tiền tố hoặc tên chức năng, chữ thường: `note`, `store`, `mcp`, `capture`.
- Dòng đầu tối đa 72 ký tự, dạng mệnh lệnh, không chấm cuối.
- Phá vỡ tương thích: thêm `!` sau loại, giải thích trong thân bằng `BREAKING CHANGE:`.
- Mỗi commit một ý, build được.

## Nhánh và pull request

- `main` luôn ở trạng thái phát hành được. Nhánh ngắn ngày: `feat/note-snapping`, `fix/…`, `docs/…`.
- Tiêu đề pull request theo định dạng commit và trùng với dòng đầu của commit sẽ gộp.
- Mô tả nêu: làm gì, vì sao, thử thế nào, mã chức năng. Đổi giao diện thì kèm ảnh.
- Nếu gộp bằng nút trên GitHub: chọn squash và xóa mọi dòng đồng tác giả GitHub tự thêm.

## Quy trình từ code đến `main`

Theo đúng thứ tự, không bỏ bước:

1. **Đặc tả:** mục tiêu, file được sửa, tiêu chí nghiệm thu (`F-…/A…`), test cần có.
2. **Viết code** kèm test trên nhánh riêng.
3. **Review** trước khi push. Người hoặc agent review không phải là bên viết code. Mỗi lỗi ghi file và dòng, mức độ (chặn, nên sửa, góp ý), cách tái hiện. Còn lỗi chặn thì chưa được push.
4. **Push và mở pull request.** Hook pre-push phải qua.
5. **Test:** CI xanh, và mọi tiêu chí nghiệm thu liên quan đã được thử. Phần chỉ thấy được trên máy thật (cửa sổ, phím tắt, khay hệ thống) phải có người thử trên hệ điều hành đó và ghi kết quả vào pull request.
6. **Gộp vào `main`.**

Phải có chủ dự án đồng ý trước khi gộp: thay đổi một quyết định trong ADR, thay đổi cấu trúc dữ liệu đã phát hành, và phát hành phiên bản.

Thay đổi chỉ có tài liệu, hoặc dưới 10 dòng và không đụng logic, không cần người review riêng, nhưng vẫn đi qua pull request và CI.

**Cách gộp để commit chỉ đứng tên tác giả:** gom nhánh thành một commit, đợi CI xanh trên đúng commit đó, rồi đẩy thẳng lên `main`. GitHub tự đánh dấu pull request là đã gộp.

```bash
git fetch origin
git rebase origin/main            # nhánh chỉ còn một commit
git push --force-with-lease       # đợi CI xanh trên commit này
git push origin HEAD:main         # chỉ thành công khi là fast-forward
```

Không bao giờ force push lên `main`.

## Git hook

Cài tự động khi chạy `npm install`, cấu hình ở [`lefthook.yml`](../lefthook.yml).

| Lúc        | Chạy                                                                   | Khi hỏng             |
| ---------- | ---------------------------------------------------------------------- | -------------------- |
| pre-commit | Prettier và `rustfmt` sửa file đang commit, rồi tự thêm lại vào commit | Dừng nếu cú pháp sai |
| commit-msg | Định dạng commit, không có đồng tác giả                                | Chặn commit          |
| pre-push   | Định dạng toàn repo, tài liệu, các commit sắp đẩy                      | Chặn push            |

**Thêm vào pre-push khi có code ở P0:** ESLint, kiểm tra kiểu TypeScript, `clippy`, test. Chạy song song, mục tiêu dưới 2 phút khi đã có cache. Vượt mức này thì chỉ chạy test của phần bị ảnh hưởng.

Chạy tay toàn bộ kiểm tra: `npm run verify`.

`--no-verify` chỉ dùng khi thật sự gấp. CI sẽ bắt lại.

## CI

Hook ở máy làm phần lớn việc. CI chỉ xác nhận lại, vì hook có thể bị bỏ qua và một máy không build được cho cả ba hệ điều hành.

- Chỉ chạy khi mở hoặc cập nhật pull request, không chạy khi đẩy lên nhánh.
- Commit mới hủy lượt đang chạy của cùng pull request.
- Có cache; phần không bị ảnh hưởng thì bỏ qua.
- Build cả ba hệ chỉ khi đổi code nền tảng, hoặc khi phát hành.

## Tài liệu

- Đổi hành vi thì sửa tài liệu trong cùng pull request.
- Đổi quyết định lớn thì thêm ADR mới, không sửa nội dung ADR cũ. Cách làm ở [adr/README](adr/README.md).
