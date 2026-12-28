# DaysLeft, phần kỹ thuật

Cập nhật 28/12/2026, bản 0.2.0.

## Bản đồ mã

| Chỗ | Việc |
|---|---|
| `core/` | Tính ngày còn lại, âm lịch, lặp lại, đọc câu nhập nhanh, lập danh sách nhắc. Không đọc đồng hồ, không gọi hệ điều hành |
| `core/src/table.rs` | Bảng âm lịch 1968 tới 2100, sinh từ thư viện thiên văn ephem 4.2.1 theo giờ UTC+7 |
| `app/src/store.rs` | `events.json` và `state.json`, ghi qua file tạm rồi đổi tên |
| `app/src/notify/` | Giao lời nhắc cho hệ điều hành. `macos.rs` dùng `UNUserNotificationCenter`, `windows.rs` dùng `ScheduledToastNotification` |
| `app/src/clock.rs` | Qua ngày mới, máy thức dậy, đổi giờ, nhắc bù |
| `app/src/panel.rs` | Cửa sổ và kính trên macOS |
| `app/src/widget.rs` | Widget trên Windows: chỗ đứng, lớp trên dưới, đọc hình nền. Đóng vai `panel` khi dựng cho Windows |
| `app/src/spot.rs` | Tính chỗ đứng của widget trên màn hình |
| `app/ui/glass.js` | Vẽ kính trên Windows bằng WebGL |
| `app/src/tray.rs` | Chữ trên thanh menu, ô số cho khay Windows |
| `app/src/log.rs` | Nhật ký `log.txt` cạnh `events.json`, chỉ ghi mã sự kiện, không ghi tên |
| `app/src/view.rs` | Dữ liệu và chữ cho giao diện |
| `app/ui/` | Giao diện, HTML và JavaScript thường, không có bước build |

## Quyết định

1. **Tauri 2 cho cửa sổ.** Yêu cầu Liquid Glass cần kính thật phía sau nội dung trong suốt. Trên macOS app tự đặt hai `NSGlassEffectView` dưới web view, vì hiệu ứng có sẵn của Tauri chỉ có một tấm cho cả cửa sổ. Trên Windows xem quyết định 13 và 14.
2. **Không dùng plugin thông báo của Tauri.** Trên máy tính nó bỏ qua giờ hẹn và hiện ngay.
3. **Đặt lại toàn bộ lời nhắc mỗi khi có thay đổi.** Mỗi lời nhắc có mã cố định `sự kiện@ngày-số ngày trước`, nên đặt lại không sinh bản trùng. Tối đa 50. Quá mức cho phép macOS bỏ bớt mà vẫn báo thành công, nên app đọc lại danh sách sau khi đặt. Mức đo được là 55, còn con số hay được nhắc là 64. Chưa rõ 9 chỗ chênh là do bản thử để lại hay do macOS 27.
4. **Ký tạm kèm định danh cố định** (`scripts/bundle.sh`). macOS gắn lời nhắc với chữ ký của app. Chữ ký tạm đổi theo từng bản dựng, nên nếu không có định danh cố định thì sau khi cập nhật, lời nhắc của bản cũ không bắn ra, bản mới không thấy chúng, và chúng vẫn chiếm chỗ trong mức đó. Đã thử cả hai cách ngày 28/12/2026.
5. **Nhắc bù** so lần cuối app còn chạy (`last_alive`, ghi mỗi 30 phút và khi thoát) với lúc mở lại, bỏ những lời nhắc hệ điều hành còn đang hiện.
6. **Web view chỉ sống khi cần.** Panel đóng 20 giây thì cửa sổ bị huỷ, trừ khi đang gõ dở trong form. Chỉ áp dụng cho macOS, vì widget trên Windows luôn hiện.
7. **Bảng âm lịch thay cho công thức.** Công thức của Hồ Ngọc Đức lệch 2 tháng trong 1.645 tháng so với ephem (12/2072 và 11/2077), vì trăng mới rơi sát nửa đêm.
8. **Cửa sổ luôn tạo từ luồng riêng.** Tài liệu của Tauri cảnh báo tạo cửa sổ trong lúc xử lý sự kiện thì treo trên Windows. Bản đầu tạo trên luồng chính.
9. **Lời nhắc đặt trước, khay cập nhật sau.** Lệnh đổi khay chờ luồng chính, nên lời nhắc chạy ở luồng riêng để không phụ thuộc vào nó.
10. **Trên Windows, app hiện một thông báo ẩn rồi gỡ ngay trước khi đặt lời nhắc đầu tiên.** Windows nhận lời nhắc của app chưa từng hiện thông báo nào, nhưng tới giờ thì bỏ đi mà không báo lỗi. Đã thử 19 ca trên Windows Server 2025 ngày 28/12/2026: 8 ca chưa từng hiện gì đều mất lời nhắc, 11 ca có hiện một thông báo trước giờ nhắc đều giữ được. Lối tắt trong Start, biểu tượng và mã kích hoạt không thay được bước này.
11. **Nền cửa sổ Windows đặt trong suốt lúc tạo.** Nếu không, một lớp trắng đục nằm sau trang. Tauri chỉ tự bỏ lớp đó cho cửa sổ khai báo trong file cấu hình.
12. **Bấm vào thông báo thì sự kiện đó không được nhắc bù nữa**, vì hệ điều hành đã gỡ thông báo khỏi danh sách và app sẽ tưởng là bị lỡ.
13. **Windows dùng widget nằm trên màn hình nền, bỏ cửa sổ bật từ khay.** Người dùng Windows chê cách cũ vì phải bấm mới thấy, và người dùng chính chọn mặc định là nằm dưới các cửa sổ khác (28/12/2026). Cửa sổ có chủ là `Progman` nên Windows+D không ẩn nó. Mở rộng thì nổi lên trên, mất tiêu điểm thì thu nhỏ và về lớp dưới. Lần chạy đầu app tự bật mở cùng máy.
14. **Kính trên Windows do app tự vẽ từ hình nền.** Acrylic chỉ làm mờ, không có khúc xạ ở mép và viền sáng. `glass.js` lấy đúng phần hình nền sau widget, bẻ cong ở mép theo định luật Snell, tách màu nhẹ, rồi chỉnh độ sáng để chữ nhỏ nhất đạt tương phản 4,5. Chữ tối hay sáng tuỳ hình nền. Chỉ vẽ lại khi có thay đổi. Hệ quả là khi nổi trên cửa sổ khác, kính vẫn cho thấy hình nền.

## Số đo

MacBook Pro M1 Pro, macOS 27.3, 28/12/2026, một lượt đo bằng `scripts/weigh.sh`.

| | Giá trị |
|---|---|
| App đóng gói | 3,9 MB |
| Bộ nhớ lúc để yên, chưa mở panel | 18 MB |
| CPU trong 60 giây để yên | dưới 0,01 giây |
| Bộ nhớ khi panel mở | 29 MB cho app, thêm khoảng 42 MB cho ba tiến trình web view |
| Sau khi đóng 26 giây | 28 MB cho app, còn 2 tiến trình web view |

Widget trên Windows, đo trong bài thử của GitHub Actions (máy ảo không có card đồ hoạ), 28/12/2026.

| | Giá trị |
|---|---|
| Bộ nhớ riêng của app và web view, 7 tiến trình | 115 MB |
| CPU trong 30 giây để yên | 0,09 giây |

## Đã kiểm

- 17 test trên macOS, thêm 1 test riêng của Windows. Vòng kiểm từng ngày từ 29/1/1968 tới hết 2100 đổi sang âm lịch rồi đổi ngược.
- Lời nhắc tới lúc 09:49 khi app đã tắt hẳn, trên macOS với bản ký tạm.
- Quyền thông báo và danh sách lời nhắc giữ nguyên sau khi đóng gói lại.
- 50 lời nhắc được giữ đủ, kể cả sau khi đổi giờ nhắc của tất cả (`scripts/try-reminders.sh`).
- Hai lời nhắc bị lỡ gộp thành một thông báo ở lần mở sau.
- Gõ Simple Telex của macOS, và chữ gửi theo kiểu OpenKey, EVKey.
- Kính ở nền sáng và nền tối trên hình nhiều màu.
- Mã Windows qua kiểm kiểu và clippy trên Mac.
- Trên Windows Server 2025, cùng nhân với Windows 11 24H2, bằng [lượt GitHub Actions 52234473521](https://github.com/phamkhanhminhman97/daysleft/actions/runs/52234473521) và ảnh chụp của nó: bộ cài, widget đứng đúng góc, kính đổi theo hình nền, nằm dưới cửa sổ khác, còn lại sau Windows+D, mở rộng và thu nhỏ bằng chuột và Esc, kéo đi rồi nhớ chỗ, chế độ luôn nổi (bật qua `state.json`), gõ một câu tiếng Việt, 18 lời nhắc được giữ, banner hiện khi app đã tắt, bấm vào banner thì mở đúng sự kiện, màn hình 1920×1080 phóng 150%.

## Chưa kiểm

- Trên máy Windows của người dùng thật: UniKey, Windows 10, card đồ hoạ thật, máy ngủ qua giờ nhắc.
- Widget khi có nhiều màn hình, khi Explorer khởi động lại, khi hình nền là trình chiếu, và việc tự nhường chỗ cho phim hay game toàn màn hình.
- Bấm vào thông báo để mở đúng sự kiện trên macOS.
- Nút Xoá, Hoàn tác và trang Cài đặt trên app thật. Phần lưu trữ của xoá và hoàn tác có test, giao diện mới thử ở bản vẽ.
- Nhiều màn hình, thanh menu tự ẩn, macOS cũ hơn 26.
- Mở cùng máy tính.

## Giới hạn đã biết

- Kính trên Windows chỉ biết hình nền của Windows. Với hình nền động của app khác (ví dụ Wallpaper Engine), kính vẫn vẽ theo hình tĩnh bên dưới.
- App đang tắt, lời nhắc hiện ra và người dùng gạt đi. Nếu sau đó mới mở app thì lời nhắc ấy có thể được nhắc bù thêm một lần, vì hệ điều hành không cho biết nó đã hiện. Suy ra từ mã, chưa gặp khi chạy.

## Học từ các repo khác

Đọc ngày 28/12/2026, chỉ lấy ý, không chép mã.

| Repo | Ý đã dùng |
|---|---|
| [dayslats](https://github.com/stefankommm/dayslats) (MIT) | Giữ bản sao của file không đọc được, đọc được file của bản mới hơn, mục Đã qua |
| [Calimo](https://github.com/useimo/calimo) (MIT) | Nhập bằng một câu, hoàn tác 8 giây |
| [MoonBar](https://github.com/cuongnm63/MoonBar) (MIT) | Báo khi thông báo bị tắt, mức trần lời nhắc, nghe ba tín hiệu đổi ngày giờ của macOS |
| [TokenHell](https://github.com/ghostpengu/tokenhell) (MIT) | Bỏ qua cú bấm vừa làm panel đóng, ghi nhận trạng thái quyền trực tiếp từ macOS |
| [PodsPal](https://github.com/Achilles822/podspal) (MIT) | Tắt hiệu ứng mở cửa sổ của Windows để không nháy trắng |
| [Tiny Chinese Lunar Calendar](https://github.com/cjhuaxin/tiny-chinese-lunar-calendar) (MIT) | Huỷ cửa sổ khi ẩn, đóng panel khi bấm chuột ở app khác |
| [LunarBar](https://github.com/LunarBar-app/LunarBar) (MIT) | Mở panel ở lần chạy đầu |
