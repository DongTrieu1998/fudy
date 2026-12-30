# 0001. Tauri, React và Rust

**Trạng thái:** đã chốt, đã kiểm chứng ở [P0](../10-bao-cao-p0.md)

## Bối cảnh

Fudy chạy nền cả ngày nên phải nhẹ. Giao diện cần tùy biến sâu để vẽ giấy và đổi theme. Chủ dự án không muốn dùng QML nữa, quen C++, và bản mẫu giao diện đã viết bằng công nghệ web.

## Quyết định

Tauri 2 làm khung, React và TypeScript làm giao diện, Rust làm lõi.

## Đánh đổi

- Được: dùng webview có sẵn của hệ điều hành nên bộ cài nhỏ; dùng lại bản mẫu; một lõi Rust cho app, MCP và plugin.
- Mất: webview khác nhau giữa các hệ điều hành, phải thử trên từng hệ. Nhiều cửa sổ webview có thể tốn RAM. Phải học Rust.
- Không chọn Electron vì nặng khi chạy nền, nhưng giữ làm đường lùi. Không chọn Flutter vì phần nhiều cửa sổ trên máy tính còn hạn chế và phải viết lại phần vẽ.

## Xem lại khi

Thí nghiệm E-01 hoặc E-02 không đạt ở cả hai cách dựng cửa sổ.
