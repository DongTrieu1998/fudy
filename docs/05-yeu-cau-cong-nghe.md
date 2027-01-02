# 05. Yêu cầu công nghệ

Tài liệu đi từ **điều sản phẩm cần** đến **công nghệ được chọn**. Lý do đầy đủ của từng quyết định nằm trong [ADR](adr/README.md).

## Yêu cầu phi chức năng

Các con số đánh dấu † là **mục tiêu tạm**. [P0](10-bao-cao-p0.md) đạt NFR-01 đến NFR-05 với lớp phủ, cả một lớp và hai lớp, trên một máy mạnh hơn, nên vẫn phải đo lại bằng app thật trên máy tham chiếu: 4 nhân, 8 GB RAM, SSD, Windows 11.

**Cách tính như Task Manager:** RAM là phần riêng đang nằm trong bộ nhớ (private working set), cộng mọi tiến trình của app. CPU là phần trăm của cả máy.

| Mã     | Yêu cầu                                             | Chỉ tiêu                                |
| ------ | --------------------------------------------------- | --------------------------------------- |
| NFR-01 | Khởi động đến khi note đang dán hiện đủ (10 note)   | dưới 1,5 giây †                         |
| NFR-02 | Mở ô ghi nhanh, 95% số lần                          | dưới 150 ms †                           |
| NFR-03 | RAM khi có 10 note đang dán, tính cả tiến trình con | dưới 300 MB †                           |
| NFR-04 | RAM khi có 30 note đang dán                         | dưới 500 MB †                           |
| NFR-05 | CPU khi nghỉ, có 10 note đang dán                   | dưới 0,5% †                             |
| NFR-06 | Kéo note                                            | theo tần số quét của màn hình †         |
| NFR-07 | Mất dữ liệu khi tắt đột ngột                        | nhiều nhất 1 giây chữ cuối              |
| NFR-08 | Dung lượng bộ cài, không tính WebView2              | dưới 20 MB †                            |
| NFR-09 | Hoạt động không cần mạng                            | mọi chức năng trừ kho gói và cập nhật   |
| NFR-10 | Không tự gửi dữ liệu ra ngoài                       | 0 lần gọi mạng khi người dùng không bật |
| NFR-11 | Quy mô dữ liệu                                      | 5.000 note, tìm dưới 100 ms             |
| NFR-12 | Lõi không phụ thuộc hệ điều hành                    | lõi build và test được trên cả ba hệ    |

## Từ yêu cầu đến công nghệ

| Điều cần có                                       | Phục vụ                             | Chọn                                      | Quyết định                                   |
| ------------------------------------------------- | ----------------------------------- | ----------------------------------------- | -------------------------------------------- |
| App nhẹ, chạy nền cả ngày, đa hệ điều hành        | F-NOTE-01, F-SYS-01, NFR-03, NFR-12 | Tauri 2, lõi Rust                         | [0001](adr/0001-tauri-react-rust.md)         |
| Giao diện tùy biến sâu, theme được, giống bản mẫu | F-NOTE-11, F-PACK-02                | React, TypeScript, Vite                   | [0001](adr/0001-tauri-react-rust.md)         |
| Lưu chắc chắn, tìm nhanh, một file dễ sao lưu     | F-DATA-01, F-MGR-02, NFR-07, NFR-11 | SQLite chế độ WAL, FTS5                   | [0002](adr/0002-sqlite-mot-noi-ghi.md)       |
| Văn bản trộn checklist, xuất được, AI đọc được    | F-NOTE-08, F-DATA-04, F-MCP-02      | Nội dung lưu dạng tập con Markdown        | [0003](adr/0003-noi-dung-markdown.md)        |
| Người dùng tải theme, item mà không sợ mã độc     | F-PACK-01, F-PACK-05                | Gói chỉ có dữ liệu, kho trên GitHub       | [0004](adr/0004-goi-du-lieu-truoc-plugin.md) |
| Plugin chạy code trong giới hạn                   | F-PLUG-01, F-PLUG-02                | WebAssembly                               | [0005](adr/0005-wasm-cho-plugin.md)          |
| AI dùng được note                                 | F-MCP-01, NFR-10                    | MCP cục bộ qua stdio, SDK Rust chính thức | [0006](adr/0006-mcp-cuc-bo-mac-dinh-tat.md)  |
| Ra Windows trước, không khóa đường sang hệ khác   | F-PLAT-01, F-PLAT-02, NFR-12        | Lớp nền tảng tách riêng                   | [0007](adr/0007-windows-truoc.md)            |
| Chuẩn chung, ít tốn lượt chạy GitHub              | mọi phase                           | Kiểm tra ở máy, CI tối thiểu              | [0008](adr/0008-kiem-tra-o-may-truoc.md)     |
| Note trong suốt, bấm xuyên qua vùng bóng          | F-NOTE-01, F-NOTE-11, NFR-03        | Lớp phủ, hai lớp mỗi màn hình             | [0009](adr/0009-cach-dung-cua-so-note.md)    |

## Bộ công nghệ

Phiên bản ổn định mới nhất vào ngày 29/12/2026, dùng làm mốc khi tạo dự án. File khóa (`Cargo.lock`, `package-lock.json`) mới là nguồn đúng sau đó.

| Lớp                | Công nghệ                              | Mốc         | Từ phase |
| ------------------ | -------------------------------------- | ----------- | -------- |
| Khung app          | Tauri                                  | 2.13        | P0       |
| Lõi                | Rust, edition 2024                     | bản ổn định | P0       |
| Giao diện          | React                                  | 19.3        | P0       |
| Ngôn ngữ giao diện | TypeScript, chế độ `strict`            | 7.1         | P0       |
| Build giao diện    | Vite                                   | 8.4         | P0       |
| Database           | SQLite qua `rusqlite`, biên dịch kèm   | 0.44        | P1       |
| Kiểu TypeScript    | `ts-rs`, sinh từ Rust, chỉ khi test    | 12.0        | P1       |
| API Windows        | crate `windows`, cùng bản Tauri dùng   | 0.62        | P0       |
| Sự kiện WebView2   | `webview2-com`, cùng bản Tauri dùng    | 0.39        | P1       |
| Phím tắt           | `tauri-plugin-global-shortcut`         | 2.4         | P0       |
| Một phiên chạy     | `tauri-plugin-single-instance`         | 2.5         | P1       |
| Cập nhật           | `tauri-plugin-updater`                 | 2.14        | P1       |
| MCP                | `rmcp`, chuẩn MCP 2026-07-28           | 3.17        | P4       |
| Plugin             | `wasmtime`, hoặc `extism` dựng trên nó | 52.0 / 1.42 | P7       |
| Format, hook       | Prettier, lefthook                     | 3.10 / 2.3  | hiện tại |

**Hai bản TypeScript:** `tsc` là bản 7, dùng để kiểm tra kiểu. `typescript-eslint` chưa chạy được với bản 7 (tra ngày 31/12/2026) nên gói tên `typescript` trong `package.json` trỏ tới bản 6, chỉ cho ESLint. Khi `typescript-eslint` hỗ trợ bản 7 thì bỏ bản 6.

**Chọn khi bắt đầu P1, chưa chốt ở đây**

- **Bộ soạn thảo:** thử `textarea` tự xử lý checklist và một thư viện như TipTap hoặc Lexical. Tiêu chí loại: gõ tiếng Việt sai ở thí nghiệm E-05.
- **Quản lý trạng thái giao diện:** bắt đầu bằng công cụ sẵn có của React. Chỉ thêm thư viện khi có vấn đề cụ thể.

## So sánh khung app

| Tiêu chí                       | Tauri 2                            | Electron                     | Flutter                         | Qt/QML                        |
| ------------------------------ | ---------------------------------- | ---------------------------- | ------------------------------- | ----------------------------- |
| Dung lượng, RAM nền            | Nhỏ, dùng webview của hệ điều hành | Lớn, kèm Chromium            | Vừa                             | Vừa                           |
| Dùng lại bản mẫu               | Gần như trực tiếp                  | Gần như trực tiếp            | Viết lại phần vẽ                | Viết lại phần vẽ              |
| Nhiều cửa sổ trong suốt        | Có, lớp phủ đạt ở P0               | Có, dùng nhiều trong thực tế | Nhiều cửa sổ còn hạn chế        | Có, Fudy cũ đã làm            |
| Theme bằng CSS                 | Có                                 | Có                           | Không                           | Không                         |
| Lõi dùng chung cho MCP, plugin | Rust, chung một mã nguồn           | Cần thêm tiến trình Node     | Cần viết riêng                  | C++                           |
| Rủi ro chính                   | Webview khác nhau giữa các hệ      | Nặng khi chạy nền cả ngày    | Cảm giác máy tính chưa tự nhiên | Đã quyết định không dùng tiếp |

**Đường lùi:** P0 đạt nên giữ Tauri. Nếu sau này không dùng được, Electron là lựa chọn kế tiếp. Giao diện React và lõi Rust giữ lại được, lõi chạy như tiến trình phụ.

## Giới hạn đã biết của nền tảng

| Giới hạn                                                                                                    | Ảnh hưởng | Cách xử lý                                                                                       |
| ----------------------------------------------------------------------------------------------------------- | --------- | ------------------------------------------------------------------------------------------------ |
| Bản Windows chưa ký, hoặc mới ký, bị SmartScreen cảnh báo. Chứng chỉ EV không còn được miễn ngay từ đầu [1] | F-REL-01  | Hướng dẫn ở trang tải, công bố mã băm; trước 1.0 xin ký qua SignPath Foundation                  |
| Bộ cập nhật của Tauri bắt buộc có chữ ký, không tắt được [2]                                                | F-REL-02  | Giữ khóa ký ngoài repo, có bản dự phòng. Mất khóa thì người dùng không cập nhật tự động được nữa |
| Wayland không cho ứng dụng đặt vị trí cửa sổ [3]                                                            | F-PLAT-03 | Hỗ trợ một phần, ghi rõ khác biệt                                                                |
| FTS5 bỏ dấu tiếng Việt được, nhưng coi `đ` và `d` là hai chữ khác nhau (đã thử với SQLite 3.55)             | F-MGR-02  | Tự chuẩn hóa chữ trước khi đưa vào chỉ mục và khi tìm                                            |
| Nhãn "chỉ đọc", "phá hủy" của công cụ MCP chỉ là gợi ý, không phải rào chắn [4]                             | F-MCP-04  | Kiểm tra quyền trong app, không dựa vào phía AI                                                  |

## Phát hành

- **Kênh:** GitHub Releases, đăng tự động theo [ADR 0011](adr/0011-phat-hanh-tu-dong.md), kèm mã băm và ghi chú thay đổi. Có thể thêm `winget` sau 1.0.
- **Bộ cài:** NSIS, cài cho người dùng hiện tại, tiếng Việt và tiếng Anh. Gỡ cài đặt giữ dữ liệu, chỉ xóa khi người dùng chọn. Mã định danh app là `app.fudy.desktop`, không đổi sau bản đầu tiên, vì đổi thì Windows coi là một app khác.
- **Đánh số:** SemVer. Bản có đổi cấu trúc dữ liệu phải ghi rõ trong ghi chú.
- **Hỗ trợ:** Windows 10 22H2 trở lên. Bộ cài tự cài WebView2 nếu máy chưa có.
- **Chứng thư số của Windows:** các bản đầu chưa có. Trước 1.0 xin ký miễn phí qua [SignPath Foundation](https://signpath.org/terms), khi đó tên nhà phát hành hiện ra là SignPath Foundation. Chưa có bằng chứng cách này làm hết cảnh báo ngay.
- **Khóa ký cập nhật:** khác với chứng thư số, chỉ để app nhận ra bản cập nhật thật; nằm trong GitHub Secrets và một bản ngoại tuyến do chủ dự án giữ. Không bao giờ nằm trong repo.

## Nguồn

Tra ngày 29/12/2026.

1. [Tauri: Windows Code Signing](https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/distribute/Sign/windows.mdx)
2. [Tauri: Updater](https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/plugin/updater.mdx)
3. [Electron: Tech talk về Wayland](https://electronjs.org/blog/tech-talk-wayland)
4. [MCP Blog: Tool Annotations](https://blog.modelcontextprotocol.io/posts/2026-03-16-tool-annotations/)
5. [MCP: đặc tả 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28), [SDK Rust](https://github.com/modelcontextprotocol/rust-sdk)
