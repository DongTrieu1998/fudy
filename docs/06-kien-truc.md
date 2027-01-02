# 06. Kiến trúc

## Nguyên tắc

1. **Lõi không biết giao diện.** Nghiệp vụ và dữ liệu nằm trong các crate Rust không phụ thuộc Tauri.
2. **Một nơi ghi.** Chỉ tiến trình app ghi database. Giao diện, MCP và plugin gửi yêu cầu.
3. **Khác biệt hệ điều hành nằm sau một interface.** Thêm nền tảng là thêm một bản cài đặt của interface, không sửa lõi.
4. **Mọi đường vào đều qua cùng một cửa.** Quyền, kiểm tra dữ liệu và nhật ký đặt ở lớp lệnh, nên không đường nào bỏ qua được.

## Tổng thể

```mermaid
flowchart TB
  subgraph webview["Webview (React)"]
    N[Note]
    C[Ghi nhanh]
    M[Trang quản lý]
  end
  subgraph app["Tiến trình Fudy (Rust)"]
    T[fudy-desktop<br/>cửa sổ, khay, phím tắt]
    K[fudy-core<br/>lệnh, quyền, nhắc giờ]
    S[fudy-store]
    P[fudy-platform]
    G[fudy-packs]
  end
  AI[Ứng dụng AI] -->|stdio| X[fudy-mcp]
  X -->|kênh nội bộ| K
  N & C & M <-->|lệnh và sự kiện| T
  T --> K
  T --> P
  K --> S
  K --> G
  S --> DB[(SQLite)]
  S --> F[Thư mục ảnh]
  G --> Q[Thư mục gói]
  P --> OS[Hệ điều hành]
```

## Cấu trúc mã nguồn

```
apps/desktop/
  src/                 React: features/note, capture, manager, settings
  src-tauri/           fudy-desktop: nối Tauri với lõi
crates/
  fudy-core/           Nghiệp vụ, lệnh, sự kiện, quyền, hiểu câu ghi nhanh
  fudy-store/          SQLite, migration, tìm kiếm, sao lưu
  fudy-platform/       Interface nền tảng và bản cài đặt windows, macos, linux
  fudy-packs/          Đọc, kiểm tra, cài gói
  fudy-ipc/            Kiểu thông điệp giữa app và fudy-mcp
  fudy-mcp/            File chạy MCP
packages/
  paper/               Component vẽ tờ giấy
  ui/                  Component và biến giao diện dùng chung
```

**Hướng phụ thuộc cho phép**

| Module          | Được dùng                                                         |
| --------------- | ----------------------------------------------------------------- |
| `fudy-core`     | không module nào của Fudy; khai báo interface mà nơi khác cài đặt |
| `fudy-store`    | `fudy-core`                                                       |
| `fudy-packs`    | `fudy-core`                                                       |
| `fudy-platform` | `fudy-core`                                                       |
| `fudy-ipc`      | `fudy-core`                                                       |
| `fudy-mcp`      | `fudy-ipc`                                                        |
| `fudy-desktop`  | tất cả, trừ `fudy-mcp`                                            |

Trong sơ đồ tổng thể, mũi tên từ `fudy-core` là hướng gọi lúc chạy, qua interface. Hướng phụ thuộc khi biên dịch là bảng này. `fudy-desktop` là nơi duy nhất ghép các phần lại.

## Tiến trình và cửa sổ

- **Tiến trình chính:** giữ database, bộ hẹn giờ, phím tắt, khay hệ thống. Chỉ có một phiên cho mỗi người dùng. Mở Fudy lần nữa thì gọi phiên đang chạy, phiên này hiện cửa sổ Giới thiệu khi chưa có note.
- **Thoát:** thoát từ khay, hay bị Windows hoặc bộ cài yêu cầu đóng, Fudy đều chờ tối đa 3 giây cho các lần ghi đã nhận, rồi đóng database để mọi dữ liệu nằm trong `fudy.db`. Yêu cầu của Windows được chặn trước khi tới tao, vì tao sập khi yêu cầu đến đúng lúc một cửa sổ đang được tạo ([FUDY-68](https://trello.com/c/yVF57eix)). Việc lưu dữ liệu không bao giờ được chỉ dựa vào `RunEvent::Exit`. Lần ghi đến sau khi đã đóng bị từ chối với `app.closing`.
- **Webview:** note, ô ghi nhanh, trang quản lý. Ô ghi nhanh được tạo sẵn và ẩn đi để mở tức thì. Trang quản lý chỉ tạo khi mở.
- **`fudy-mcp`:** tiến trình nhỏ do ứng dụng AI khởi chạy, không đọc database.
- **Cách dựng note:** mỗi màn hình có tối đa hai lớp phủ trong suốt, một cho note ghim, một cho note bỏ ghim, xem [ADR 0009](adr/0009-cach-dung-cua-so-note.md). Giao diện note là một component React nhận mã note, không phụ thuộc vào lớp đang chứa nó, để còn đường lùi.

### Lớp phủ note

Code ở `apps/desktop/src-tauri/src/layers.rs` (cửa sổ, dựng lại), `crates/fudy-platform/src/overlay/` (bấm xuyên) và `apps/desktop/src/features/layer/` (trang).

- **Vùng nhận chuột:** trang gửi đường viền các tờ giấy, không tính bóng. Con trỏ ở ngoài giấy thì cả cửa sổ để chuột đi xuyên xuống ứng dụng bên dưới.
- **Biết con trỏ ở đâu:** Fudy nghe mọi chuyển động chuột của hệ điều hành trước khi cửa sổ nhận được. Điều khiển từ xa và công cụ tự động có thể cho con trỏ nhảy mà không tạo chuyển động nào, nên khi có note trên màn hình, Fudy còn tự xem vị trí con trỏ mỗi 50 ms. Bấm trong khoảng 50 ms ngay sau cú nhảy thì Windows có thể bỏ cú bấm đó.
- **Không lấy bàn phím:** lớp phủ hiện ra mà không thành cửa sổ đang dùng, không có trên thanh tác vụ và trong Alt+Tab.
- **Lớp chờ sẵn:** mỗi màn hình luôn có một lớp ghim, kể cả khi chưa có note nào, vì tạo cửa sổ lâu hơn nhiều so với 200 ms mà note mới được phép. Lớp thường chỉ tạo khi có note. Lớp trống không có hẹn giờ hay vòng thăm dò nào.
- **Trao bàn phím:** trang không tự lấy được bàn phím. Chỉ Rust biết note nào người dùng vừa tạo; trang vẽ xong note đó rồi gọi `focus_layer` kèm mã note, và Rust trao bàn phím đúng một lần.
- **Note mới:** nằm trên màn hình đang có con trỏ, ghim, màu kế tiếp màu của note tạo gần nhất, ở chỗ trống đầu tiên của dãy bậc thang. Vị trí lưu tính từ góc màn hình, còn trang vẽ tính từ góc vùng làm việc; `placement.rs` là nơi duy nhất đổi qua lại. Màn hình của note không còn thì note hiện tạm ở màn hình chính, vị trí đã lưu giữ nguyên.
- **Nạp lại:** khi một lớp có note mới, Rust gửi sự kiện `layer:notes` cho riêng cửa sổ đó, trang gọi `layer_notes` để lấy lại danh sách. Chữ đang gõ trong ô không bị thay.
- **Tự dựng lại:** lớp hỏng (trang lỗi, tiến trình web chết, cửa sổ bị đóng, quá 20 giây chưa vẽ xong) lập tức cho chuột đi xuyên rồi được dựng lại. Hỏng liên tiếp thì chờ 0, 1, 5, 30 rồi 60 giây, không bỏ cuộc.
- **Thử trên cửa sổ thật:** `npm run app -- build --no-bundle --features layer-test` tạo bản thử. Chạy `fudy-desktop.exe --layer-test <thư mục>` thì nó tự rê chuột, bấm, nhấn Win+D khoảng một phút rồi ghi `layer-test.json`; `--sample-notes 10` chỉ hiện note giả để thử tay. Bản phát hành không có các tham số này. CI chạy bài thử ở 100%, 150% và 175%.

## Lệnh và sự kiện

Mọi thay đổi là một **lệnh** gửi vào `fudy-core`; mọi kết quả được phát lại dưới dạng **sự kiện**.

```rust
pub struct CommandContext {
    pub actor: Actor,                  // User, Mcp, Plugin(id), Import
    pub session_id: SessionId,
    pub expected_rev: Option<u64>,     // conflict detection
}
```

Thứ tự xử lý một lệnh:

1. Kiểm tra quyền theo `actor`.
2. Kiểm tra dữ liệu.
3. So `expected_rev` với bản hiện tại. Lệch thì trả lỗi xung đột.
4. Ghi thay đổi và nhật ký trong **cùng một giao dịch**.
5. Phát sự kiện cho mọi cửa sổ.

Lệnh không làm đổi gì thì không ghi, không tăng `rev`, không phát sự kiện. Đổi vị trí và cách hiển thị cũng không tăng `rev`, để việc kéo note không gây xung đột với việc đang sửa chữ.

| Sự kiện            | Khi nào                                  |
| ------------------ | ---------------------------------------- |
| `note.changed`     | Nội dung, thuộc tính hoặc trạng thái đổi |
| `note.layout`      | Vị trí, kích thước, thu gọn, ghim đổi    |
| `reminder.due`     | Đến giờ nhắc                             |
| `context.changed`  | Ứng dụng đang dùng đổi                   |
| `settings.changed` | Cài đặt hoặc theme đổi                   |

Kiểu TypeScript của lệnh và sự kiện được sinh từ Rust vào `apps/desktop/src/api/bindings.ts`, không viết tay hai lần. Đổi kiểu ở Rust thì chạy `npm run types`; quên chạy thì test Rust trượt.

**Giữa webview và Rust**

- Mỗi thao tác là một lệnh Tauri riêng (`create_note`, `edit_note`, …), để cấp cho từng loại cửa sổ đúng lệnh nó cần. Cửa sổ chưa được cấp thì bị từ chối.
- `actor` và `session_id` do Rust đặt, webview không gửi được.
- Tauri không cho dấu chấm trong tên sự kiện, nên `note.changed` tới webview với tên `note:changed`.
- Việc đọc ghi database chạy ngoài luồng giao diện. Lệnh ghi được `src/api/` xếp hàng, lệnh trước xong mới gửi lệnh sau, để hai lần tự lưu sát nhau không bị đảo thứ tự.

## Luồng chính

### Ghi nhanh

```mermaid
sequenceDiagram
  actor U as Người dùng
  participant P as fudy-platform
  participant C as Ô ghi nhanh
  participant K as fudy-core
  participant S as fudy-store
  U->>P: Ctrl+Alt+N
  P->>P: nhớ ứng dụng đang dùng
  P->>C: hiện cửa sổ tạo sẵn
  loop mỗi lần gõ
    C->>K: phân tích câu
    K-->>C: tiêu đề, giờ, nhãn
  end
  U->>C: Enter
  C->>K: CreateNote
  K->>S: ghi note, lời nhắc, nhật ký
  S-->>K: đã ghi
  K-->>C: note.changed
  C->>P: trả con trỏ về ứng dụng cũ
```

Việc hiểu câu nằm trong `fudy-core` dưới dạng hàm thuần: nhận câu, thời điểm hiện tại, múi giờ; trả về kết quả. Nhờ vậy kiểm thử được bằng bảng câu mẫu (F-CAP-02).

### Nhắc giờ

```mermaid
sequenceDiagram
  participant H as Bộ hẹn giờ
  participant S as fudy-store
  participant D as fudy-desktop
  actor U as Người dùng
  Note over H: chạy lại khi mở app, máy thức dậy,<br/>đổi giờ hệ thống, đổi lời nhắc
  H->>S: lời nhắc gần nhất?
  S-->>H: 15:30
  H->>H: ngủ đến 15:30
  H->>S: đánh dấu đã báo
  H->>D: reminder.due
  D->>U: hiện note, thông báo, âm thanh
  U->>D: Xong hoặc Hoãn
  D->>S: cập nhật lời nhắc
```

Đánh dấu "đã báo" **trước** khi hiện, để khởi động lại app không báo hai lần (F-REM-03). Lời nhắc đã báo mà chưa được bấm Xong thì note vẫn ở trạng thái chờ xử lý khi mở lại app, nên không bị bỏ sót.

### AI sửa note

```mermaid
sequenceDiagram
  participant A as Ứng dụng AI
  participant X as fudy-mcp
  participant K as fudy-core
  participant S as fudy-store
  A->>X: update_note(id, rev, nội dung)
  X->>K: lệnh, actor = Mcp
  K->>K: MCP đang bật? có quyền ghi?<br/>note riêng tư? đang được soạn?
  alt không hợp lệ
    K-->>X: lỗi có lời giải thích
  else hợp lệ
    K->>S: ghi note và nhật ký
    K-->>X: note mới, rev mới
  end
  X-->>A: kết quả
```

### Note theo ứng dụng

`fudy-platform` nghe sự kiện đổi cửa sổ đang dùng của hệ điều hành, không quét định kỳ. Trên Windows là `SetWinEventHook` với `EVENT_SYSTEM_FOREGROUND`.

- Cửa sổ của chính Fudy bị bỏ qua: ứng dụng đang dùng vẫn là ứng dụng trước đó (F-CTX-01/A2).
- Nhận dạng bằng tên file chạy trên Windows, bundle ID trên macOS, không dùng đường dẫn đầy đủ để vẫn đúng sau khi cập nhật.

## Interface nền tảng

```rust
pub trait Platform: Send + Sync {
    fn foreground_app(&self) -> Option<AppIdentity>;
    fn watch_foreground(&self, on_change: Box<dyn Fn(AppIdentity) + Send>) -> Result<WatchGuard>;
    fn restore_focus(&self, token: FocusToken) -> Result<()>;
    fn is_presenting(&self) -> bool;            // full screen, do not disturb
    fn capabilities(&self) -> Capabilities;     // what this OS lets us do
}
```

`capabilities()` cho giao diện biết cần ẩn chức năng nào, thay vì kiểm tra tên hệ điều hành rải rác trong code (F-PLAT-03/A1).

## Dữ liệu

### Vị trí

| Hệ điều hành | Dữ liệu                                               |
| ------------ | ----------------------------------------------------- |
| Windows      | `%APPDATA%\Fudy`                                      |
| macOS        | `~/Library/Application Support/Fudy`                  |
| Linux        | `$XDG_DATA_HOME/fudy`, mặc định `~/.local/share/fudy` |

```
fudy.db            Database
assets/<hash>      Ảnh, đặt tên theo mã băm nội dung
packs/<id>/        Gói đã cài
backups/           Bản sao tự động
logs/              Nhật ký kỹ thuật, không chứa nội dung note
```

### Bảng

```mermaid
erDiagram
  notes ||--o| note_layout : "vị trí trên máy này"
  notes ||--o{ note_tags : ""
  tags ||--o{ note_tags : ""
  notes ||--o| reminders : ""
  notes ||--o{ app_rules : ""
  notes ||--o{ note_assets : ""
  assets ||--o{ note_assets : ""
  notes ||--o{ change_log : ""

  notes {
    int row_id PK
    text id UK "UUIDv7"
    text title
    text body "Markdown rút gọn"
    text color "khóa màu"
    text state "live, archived, trashed"
    int is_private
    int rev
    int created_at
    int updated_at
    int trashed_at
    int deleted_at "dấu vết xóa"
  }
  note_layout {
    text note_id PK
    int on_screen
    int x
    int y
    int width
    int height "rỗng là tự động"
    text monitor_key
    int pinned
    int collapsed
    real opacity
    int z_order
  }
  tags {
    text id PK
    text name
    text name_key "để so sánh"
  }
  note_tags {
    text note_id FK
    text tag_id FK
  }
  reminders {
    text note_id PK
    int due_at "UTC"
    text status "scheduled, fired, done"
    int fired_at
  }
  app_rules {
    text note_id FK
    text platform
    text app_key
    text app_name
  }
  assets {
    text hash PK
    text mime
    int size
  }
  note_assets {
    text note_id FK
    text asset_hash FK
  }
  change_log {
    int id PK
    text note_id FK
    text actor
    text session_id
    text operation
    text before "JSON"
    int at
  }
```

Ngoài ra có `settings` (khóa, giá trị), `packs` (gói đã cài, phiên bản, bật hay tắt) và `notes_fts` (chỉ mục tìm kiếm).

### Quy tắc

- **Thời gian** lưu dạng mili giây UTC. Múi giờ chỉ áp dụng khi hiển thị và khi hiểu câu ghi nhanh.
- **Nội dung** là tập con Markdown: đoạn văn, đậm, nghiêng, gạch ngang, liên kết, danh sách việc, ảnh dạng `![](asset:<hash>)`. Thứ khác giữ nguyên thành chữ, không bao giờ bị bỏ.
- **Vị trí tách khỏi nội dung.** `note_layout` thuộc về từng máy, sau này không đồng bộ.
- **Nhật ký:** người dùng sửa hoặc chuyển liên tiếp một note trong cùng một phiên thì chung một dòng `change_log`, giữ bản trước lần đầu; quá một giờ kể từ dòng đó thì mở dòng mới, vì Fudy nằm ở khay hàng tuần và một dòng không được lùi về tận đầu phiên. Lý do: tự lưu chạy mỗi giây, chép cả nội dung mỗi lần sẽ đầy đĩa. Các nguồn khác mỗi lần ghi một dòng, để hoàn tác được từng lần.
- **Tìm kiếm:** chữ được đưa về dạng thường, bỏ dấu và đổi `đ` thành `d` bằng cùng một hàm, lúc lập chỉ mục cũng như lúc tìm.
- **An toàn khi ghi:** chế độ WAL, `synchronous=FULL`, khóa ngoại bật.
- **Migration:** đánh số tăng dần, chạy trong một giao dịch, sao file trước khi chạy. Không sửa migration đã phát hành. Bản sao nằm ở `backups/before-schema-<phiên bản mới>.db`; không sao được thì không nâng cấp.
- **Xóa hẳn:** xóa nội dung, ảnh và nhật ký của note, chỉ giữ `id` và `deleted_at`.

### Sẵn sàng cho đồng bộ

Chưa làm đồng bộ, nhưng ba thứ phải có từ P1 vì thêm sau rất tốn kém: `id` không trùng giữa các máy, `updated_at` cùng `rev` trên mỗi note, và dấu vết xóa để máy khác biết note đã bị xóa.

## Bảo mật

| Mối nguy                       | Cách chặn                                                                                       |
| ------------------------------ | ----------------------------------------------------------------------------------------------- |
| Nội dung dán vào note chứa mã  | Hiển thị từ Markdown đã phân tích, không chèn HTML thô; CSP cấm script ngoài và script nội dòng |
| Webview bị chiếm quyền         | Mỗi loại cửa sổ chỉ có đúng lệnh nó cần, theo capabilities của Tauri; không tải trang web ngoài |
| Gói độc hại                    | Chỉ có dữ liệu, kiểm tra trước khi giải nén. Xem [07](07-goi-mo-rong.md#kiểm-tra-gói)           |
| AI bị nội dung note điều khiển | Quyền tách riêng, không có xóa hẳn, có nhật ký. Xem [08](08-mcp.md#mô-hình-an-toàn)             |
| Bản cập nhật giả               | Kiểm tra chữ ký                                                                                 |
| Người khác dùng chung máy      | Dữ liệu trong thư mục riêng của người dùng; kênh nội bộ chỉ cho chính người dùng đó             |

**Không chặn được:** phần mềm độc hại chạy dưới chính tài khoản của người dùng đọc được file database. Database không mã hóa trong 1.0, và điều này phải được nói rõ trong README khi phát hành.

## Xử lý lỗi

- Lỗi nghiệp vụ có mã ổn định (`note.conflict`, `note.not_found`, `note.invalid`, `permission.denied`). Giao diện dịch mã thành câu cho người dùng, kèm việc có thể làm tiếp.
- Lỗi kỹ thuật ghi vào `logs/`, không có nội dung note, tiêu đề, nhãn hay tên ứng dụng.
- Mỗi lỗi là một dòng trong `logs/fudy.log`. Trước khi file vượt 512 KiB, nó được đổi tên thành `fudy.old.log`, đè lên bản cũ hơn, nên nhật ký chiếm tối đa khoảng 1 MiB.
- Khi code panic, chỉ ghi vị trí trong mã nguồn, không ghi thông báo đi kèm, vì thông báo có thể trích lại nguyên văn nội dung note.
- App không khởi động được thì hiện hộp thông báo nêu lý do, rồi thoát.
- Database hỏng thì app không ghi đè: giữ nguyên file, báo cho người dùng rồi thoát. Đề nghị khôi phục từ bản sao gần nhất thuộc P3. Mỗi lần mở, app kiểm tra file bằng `quick_check` trước khi ghi bất cứ thứ gì. `fudy.db` rỗng hoặc bị mất mà `fudy.db-wal` còn dữ liệu cũng tính là hỏng, vì SQLite sẽ xóa `-wal` đó.
- Chỉ một note không đọc được thì các note khác vẫn hiện, kèm số note không đọc được để giao diện báo. Giá trị trái với ràng buộc của bảng (ví dụ `rev` bằng 0) thì tính là file hỏng.

## Kiểm thử

| Lớp                 | Cách                                                                       |
| ------------------- | -------------------------------------------------------------------------- |
| `fudy-core`         | Test đơn vị; hiểu câu ghi nhanh có bảng câu mẫu                            |
| `fudy-store`        | Test với SQLite thật; mở lại database của mọi phiên bản cũ                 |
| Độ bền dữ liệu      | Tắt cưỡng bức tiến trình khi đang ghi, lặp nhiều lần, kiểm tra chữ còn lại |
| `fudy-packs`        | Bộ gói hợp lệ và bộ gói độc hại                                            |
| `fudy-mcp`          | Gọi từng công cụ, thử quyền và note riêng tư                               |
| Giao diện           | Test component; vài luồng chính chạy trên app thật                         |
| Cửa sổ, đa màn hình | Checklist thử tay cho mỗi bản phát hành                                    |
