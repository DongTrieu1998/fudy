# 07. Gói mở rộng

## Hai loại, hai mức tin cậy

|           | Gói (theme, item)            | Plugin                            |
| --------- | ---------------------------- | --------------------------------- |
| Từ phase  | P5                           | P7                                |
| Chứa gì   | Chỉ dữ liệu: màu, ảnh, font  | Code WebAssembly                  |
| Rủi ro    | Thấp, kiểm tra được bằng máy | Cao hơn, cần sandbox và xin quyền |
| Chức năng | F-PACK-01 đến F-PACK-06      | F-PLUG-01 đến F-PLUG-03           |

Lý do tách: [ADR 0004](adr/0004-goi-du-lieu-truoc-plugin.md).

## Định dạng `.fudypack`

File ZIP có `manifest.json` ở gốc.

```
rice-paper.fudypack
├── manifest.json
├── theme.json
├── preview.webp
├── LICENSE
└── assets/
    ├── grain.webp
    └── paper-font.woff2
```

```json
{
  "schema": 1,
  "id": "io.github.example.rice-paper",
  "version": "1.0.0",
  "kind": "theme",
  "name": { "vi": "Giấy dó", "en": "Rice paper" },
  "author": "example",
  "license": "CC-BY-4.0",
  "minAppVersion": "1.2.0",
  "preview": "preview.webp"
}
```

| Trường          | Quy tắc                                                       |
| --------------- | ------------------------------------------------------------- |
| `schema`        | Phiên bản định dạng. App từ chối số lớn hơn số nó hiểu        |
| `id`            | Dạng tên miền ngược, chữ thường, không đổi giữa các phiên bản |
| `version`       | SemVer                                                        |
| `kind`          | `theme` hoặc `items`                                          |
| `name`          | Ít nhất một ngôn ngữ                                          |
| `license`       | Mã SPDX. Kho chỉ nhận giấy phép cho phép chia sẻ lại          |
| `minAppVersion` | App cũ hơn thì báo cần cập nhật                               |

## Theme

`theme.json` chỉ chứa giá trị cho các khóa có sẵn. Khóa thiếu lấy từ theme mặc định; khóa lạ bị từ chối. Không có CSS tự do, vì CSS có thể gọi mạng, che nút và vỡ khi app cập nhật.

```json
{
  "paper": {
    "colors": {
      "cream": "#F2E4B7",
      "peach": "#F2D5CE",
      "sage": "#D5E5D5",
      "powder": "#D4E2F0",
      "ivory": "#EAE7DF"
    },
    "ink": "#222222",
    "inkSoft": "#555555",
    "grain": { "image": "assets/grain.webp", "opacity": 0.03 },
    "curl": 1.0,
    "crease": 1.0
  },
  "ui": {
    "light": {
      "panel": "#FFFFFF",
      "side": "#F5F6F6",
      "ink": "#20262A",
      "soft": "#5D676C",
      "line": "#E6E9EA",
      "accent": "#C4421C"
    },
    "dark": {
      "panel": "#1D2427",
      "side": "#171D20",
      "ink": "#ECEFF0",
      "soft": "#A5B0B4",
      "line": "#303A3E",
      "accent": "#FF9470"
    }
  },
  "font": { "note": "assets/paper-font.woff2" },
  "sound": { "reminder": "assets/bell.ogg" }
}
```

- Khóa màu giấy cố định năm khóa, nên đổi theme không làm note mất màu.
- `curl` và `crease` từ 0 đến 2; `grain.opacity` từ 0 đến 0,15.
- Tương phản chữ trên giấy dưới 4,5:1 thì app cảnh báo, kho từ chối.

### Làm theme từ khuôn

Trang "4. Theme mẫu" trong file Penpot của dự án là khuôn cho mọi theme. Token trên Penpot trùng tên với khóa trong `theme.json`, nên chốt màu xong là chép thẳng sang.

1. Trong Penpot, nhân bản bộ token `theme/mac-dinh`, đặt tên `theme/<tên-theme>`.
2. Sửa bảy giá trị bắt buộc. Xóa khỏi bộ mới những giá trị không đổi; phần thiếu tự lấy của theme mặc định, giống cách app đọc `theme.json`.
3. Trong nhóm theme "Theme", tạo mục mới gồm `theme/mac-dinh` rồi đến bộ vừa tạo. Bật mục đó, các khung xem thử đổi màu theo.
4. Kiểm tra theo [quy tắc chọn màu](04-thiet-ke-giao-dien.md#chọn-màu-cho-theme-mới).
5. Chép giá trị sang `theme.json`.

| Trên Penpot                                   | Khóa trong `theme.json`                                           | Bắt buộc khi làm theme mới |
| --------------------------------------------- | ----------------------------------------------------------------- | -------------------------- |
| `paper.colors.cream` đến `paper.colors.ivory` | Như trên                                                          | Có                         |
| `paper.ink`, `paper.inkSoft`                  | Như trên                                                          | Có                         |
| `paper.grain.opacity`                         | Như trên                                                          | Không                      |
| Ảnh vân giấy                                  | `paper.grain.image`                                               | Không                      |
| `paper.curl`, `paper.crease`                  | Như trên                                                          | Không                      |
| `ui.light.*`, `ui.dark.*`                     | Như trên. `*` là `panel`, `side`, `ink`, `soft`, `line`, `accent` | Không                      |
| Font chữ note                                 | `font.note`                                                       | Không                      |
| Âm nhắc                                       | `sound.reminder`                                                  | Không                      |

Penpot chỉ ghi lại `paper.curl` và `paper.crease`, hình xem thử không đổi theo hai giá trị này. Muốn thấy thật phải xem trong app.

Theme thứ hai "Giấy dó" có sẵn trong file, làm ví dụ cho các bước trên.

## Item

`items.json` liệt kê một hoặc nhiều thứ:

| Loại       | Nội dung                                                      |
| ---------- | ------------------------------------------------------------- |
| `sticker`  | Ảnh WebP, PNG hoặc SVG đã làm sạch, kèm tên để tìm            |
| `paper`    | Kiểu giấy: hoa văn lặp lại, khoảng cách dòng                  |
| `template` | Mẫu note: tiêu đề, nội dung Markdown rút gọn, màu, nhãn gợi ý |

## Kiểm tra gói

App và kho dùng **chung một bộ kiểm tra** là crate `fudy-packs`. Kiểm tra xong mới ghi ra đĩa, theo thứ tự:

1. File không quá 20 MB; sau giải nén không quá 60 MB và 500 file; tỉ lệ nén bất thường thì từ chối.
2. Đường dẫn chỉ gồm đường dẫn tương đối nằm trong gói. Không có `..`, đường dẫn tuyệt đối, liên kết tượng trưng hay tên trùng khi bỏ qua hoa thường.
3. Chỉ nhận `json`, `webp`, `png`, `svg`, `woff2`, `ogg`, `LICENSE`, `README.md`. Loại file xác định bằng nội dung, không theo đuôi.
4. `manifest.json`, `theme.json`, `items.json` đúng schema, không có khóa lạ.
5. Ảnh giải mã được, mỗi chiều không quá 4096 px.
6. SVG chỉ giữ các phần tử và thuộc tính trong danh sách cho phép. Có script, sự kiện, `foreignObject` hay liên kết ra ngoài thì từ chối.
7. Không có URL nào trong dữ liệu, trừ trang của tác giả trong `manifest.json`.

Cài vào thư mục tạm, kiểm tra xong mới đổi tên vào `packs/<id>/`. Lỗi giữa chừng thì bản cũ còn nguyên.

## Kho cộng đồng

Một repo GitHub công khai riêng, dự kiến tên `fudy-packs`:

- Người đóng góp mở pull request thêm file gói và thông tin.
- CI chạy bộ kiểm tra, dựng ảnh xem trước. Người duyệt xem tên, hình ảnh, giấy phép.
- Khi gộp, CI tạo `index.json` gồm id, phiên bản, dung lượng, mã băm SHA-256 và danh sách gói bị thu hồi, rồi ký file này.
- App tải `index.json`, kiểm tra chữ ký, và chỉ cài gói khớp mã băm.

**Không nhận:** hình ảnh vi phạm bản quyền hoặc nhãn hiệu, nội dung thù ghét hoặc khiêu dâm, giao diện giả mạo hệ điều hành hay app khác.

## Hướng cho plugin

Chi tiết chỉ chốt khi bắt đầu P7. Những điều đã quyết:

- Chạy bằng WebAssembly, xem [ADR 0005](adr/0005-wasm-cho-plugin.md).
- Dùng lại `manifest.json` với `kind: "plugin"`, thêm `apiVersion` và `permissions`.
- Plugin gửi **cùng loại lệnh** như giao diện và MCP, với `actor = Plugin(id)`. Không có đường riêng vào database.
- Giao diện plugin mô tả bằng dữ liệu, app vẽ. Plugin không chèn HTML vào note.

| Quyền            | Cho phép                          |
| ---------------- | --------------------------------- |
| `notes:read`     | Đọc note không riêng tư           |
| `notes:write`    | Tạo, sửa note. Không xóa hẳn      |
| `network:<host>` | Gọi HTTPS đến đúng một tên miền   |
| `commands`       | Thêm lệnh vào menu và ô ghi nhanh |

**Chuẩn bị từ P1 để không phải làm lại:** mọi thay đổi đi qua lớp lệnh, có `actor`; màu và kiểu giấy lưu bằng khóa, không lưu mã màu.
