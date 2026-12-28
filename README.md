<p align="center"><img src="app/icons/128x128@2x.png" width="112" alt="Biểu tượng DaysLeft"></p>

<h1 align="center">DaysLeft</h1>

DaysLeft đếm ngược tới những ngày quan trọng và nhắc bạn trước, ví dụ "Tết 1 tháng 9 ngày". Trên macOS app nằm ở thanh menu. Trên Windows app là một widget luôn có trên màn hình nền. App tính được cả âm lịch Việt Nam, nên dùng được cho ngày giỗ, rằm và mùng 1.

## Cài đặt

**Windows 10 và 11.** Chạy file `DaysLeft_…_x64-setup.exe`. App chưa có chữ ký số, nên Windows có thể hiện "Windows protected your PC". Khi đó bấm **More info**, rồi **Run anyway**. Widget hiện ở góc trên bên phải màn hình nền và tự mở cùng máy. Tắt việc này trong trang cài đặt.

**macOS 13 trở lên.** Cần Rust và Node (`brew install rust node`). Chạy lệnh sau trong thư mục này.

```sh
sh scripts/install.sh
```

Khi macOS hỏi quyền thông báo, chọn **Allow**. Kính Liquid Glass cần macOS 26 trở lên, bản cũ hơn dùng nền mờ.

## Cách dùng

| Việc | Cách làm |
|---|---|
| Mở, đóng trên macOS | Bấm vào chữ trên thanh menu. Bấm ra ngoài hoặc nhấn Esc để đóng |
| Mở rộng, thu nhỏ widget trên Windows | Bấm vào widget để xem đủ danh sách. Bấm ra ngoài hoặc nhấn Esc để thu nhỏ |
| Dời widget | Giữ chuột vào widget rồi kéo. App nhớ chỗ mới |
| Thấy widget khi đang mở nhiều cửa sổ | Nhấn Windows+D, hoặc bật **Luôn nổi trên cửa sổ khác** trong trang cài đặt |
| Thêm nhanh | Bấm dấu cộng rồi gõ một câu, ví dụ `Giỗ bà nội 12/3 âm`, `Cúng rằm hằng tháng`, `Họp lớp 20/2/2027`, `Tái khám sau 10 ngày` |
| Xem còn bao lâu tới một ngày | Kéo thấu kính trên dải năm |
| Đổi sự kiện hiện trên thanh menu hoặc widget | Chọn sự kiện rồi bấm **Ghim** |
| Đổi giờ nhắc, mở cùng máy, giảm trong suốt | Nút cài đặt cạnh dấu cộng |
| Thoát | Bấm chuột phải vào biểu tượng ở thanh menu hoặc khay hệ thống, chọn **Thoát DaysLeft** |

## Cách app tính ngày

- Đếm đủ tháng trước, phần dư tính bằng ngày. Từ 28/12 tới 6/2 là 1 tháng 9 ngày.
- Âm lịch theo giờ Việt Nam, có dữ liệu từ 1968 tới 2100.
- Ngày giỗ hằng năm tính theo tháng thường, bỏ qua tháng nhuận. Sự kiện hằng tháng thì tính cả tháng nhuận.
- Giỗ ngày 30 rơi vào tháng chỉ có 29 ngày thì nhắc ngày 29. Sinh nhật 29/2 rơi vào năm không nhuận thì nhắc ngày 28/2.

## Nhắc

Lời nhắc được giao cho hệ điều hành giữ, nên vẫn tới khi app đã tắt. Nếu máy tắt lúc tới giờ, app gộp các lời nhắc bị lỡ thành một thông báo ở lần mở sau. macOS chỉ giữ một số lời nhắc cho mỗi app, nên DaysLeft đặt 50 lời nhắc gần nhất và tự đặt tiếp mỗi ngày.

## Dữ liệu

Mọi thứ nằm trên máy và app không gọi mạng. Sự kiện ở `events.json`, chép file này sang máy khác là có cùng danh sách.

- macOS dùng `~/Library/Application Support/io.github.phamkhanhminhman97.daysleft`
- Windows dùng `%APPDATA%\io.github.phamkhanhminhman97.daysleft`

App ghi một nhật ký ngắn `log.txt` cạnh file này để tìm lỗi. Nhật ký không chứa tên sự kiện. Khi app gặp trục trặc, hãy gửi file đó.

Phần kỹ thuật nằm ở [docs/ky-thuat.md](docs/ky-thuat.md).
