<!-- workspace:start -->
> Repo này nằm trong `minhman-workspace`. Trước khi làm việc, đọc [`../../AGENTS.md`](../../AGENTS.md):
> quy tắc chung cho Claude Code, Codex, Antigravity và bộ nhớ chung ở `../../ai/`.
> Về git, an toàn và công cụ, file đó thắng nếu file này nói khác.
<!-- workspace:end -->

# DaysLeft, chỉ dẫn cho agent

App đếm ngược và nhắc ngày quan trọng, tính được âm lịch Việt Nam. Viết bằng Rust và Tauri 2, trên macOS nằm ở thanh menu, trên Windows là widget ở màn hình nền. Bản 0.2.0 cài ở `/Applications/DaysLeft.app` (28/12/2026). Repo công khai, tên `daysleft`.

Đọc [`docs/ky-thuat.md`](docs/ky-thuat.md) trước. Nó có bản đồ mã, quyết định, số đo, phần đã kiểm. Việc còn mở là mục "Chưa kiểm" ở đó. [`README.md`](README.md) dành cho người dùng nên giữ ngắn.

## Điều cần giữ

- `core` không đọc đồng hồ, không đọc file, không gọi hệ điều hành. Giao diện không tự tính ngày, mọi ngày và chữ lấy từ `core`.
- Người dùng chính ở macOS, còn một người dùng Windows. Không có máy Windows để thử tay, nên thay đổi chạm tới Windows phải qua `scripts/check-windows.sh` và GitHub Actions.
- Lúc panel đóng thì không có hoạt ảnh và không có bộ hẹn giờ dày. Đo lại bằng `scripts/weigh.sh` khi sửa `clock.rs` hoặc `panel.rs`. Widget trên Windows thì xem dòng đo CPU trong nhật ký của `scripts/try-windows.ps1`.
- Không giữ khoá của `store` khi gọi khay hoặc cửa sổ. Các lệnh đó chờ luồng chính, còn luồng chính có thể đang chờ `store`.

## Lệnh kiểm tra trước khi báo xong

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
sh scripts/check-windows.sh
sh scripts/bundle.sh
```

`check-windows.sh` tải một bộ Rust riêng về `/tmp/winrust` ở lần đầu. Mỗi lần push, nhánh nào cũng vậy, GitHub Actions chạy test trên Windows và dựng bộ cài.

## Thử trên máy đang có người dùng

- Chạy bản thử với `DAYSLEFT_DIR=/tmp/<thư mục>` để không đụng sự kiện thật, mở bằng `open --env DAYSLEFT_DIR=… dist/DaysLeft.app`. Bản thử vẫn dùng chung danh sách lời nhắc của macOS với bản thật, nên thử xong phải mở lại bản thật để nó đặt lại lời nhắc.
- `DAYSLEFT_THEME=dark` hoặc `light` và `DAYSLEFT_TODAY=2027-02-06` để xem chế độ và ngày khác.
- `days-left --check` in quyền thông báo và các lời nhắc hệ điều hành đang giữ.
- App trên Windows không có chỗ in lỗi. Đọc `log.txt` trong thư mục dữ liệu, hoặc mục **screenshots** của lượt GitHub Actions (có ảnh và nhật ký). Ghi thêm bằng `log::note`, không ghi tên sự kiện.
- Không tắt app khi hộp hỏi quyền thông báo đang hiện. macOS ghi nhận là từ chối và không hỏi lại (đã xảy ra 28/12/2026).
- Chỉ đóng gói bằng `scripts/bundle.sh`. Bản dựng thẳng từ `tauri build` thiếu định danh cố định, và lời nhắc nó đặt sẽ kẹt lại, chiếm chỗ của bản thật. Kiểm bằng `scripts/try-reminders.sh`. Nếu đã lỡ, `killall usernoted` dọn được.
- macOS trả lời "Denied" cả khi chưa hỏi lần nào, nên đừng dựa vào trạng thái để quyết định có hỏi hay không.
