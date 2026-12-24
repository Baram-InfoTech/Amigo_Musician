# Bộ ứng dụng Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Tất cả ngôn ngữ](../../docs/readme/README.md) · **Tiếng Việt**

Hãy đánh trống trên điện thoại rồi dùng bàn phím máy tính để thêm giai điệu. Bạn có thể sáng tác bản nhạc đầu tay ngay cả khi chưa có nhạc cụ.

Hãy dùng phiên bản 0.2.0 trở lên để mở các tệp AMI và AMM dùng chung mẫu âm thanh. Một số ảnh chụp màn hình được lấy từ phiên bản 0.1.4.

[Tải bộ cài đặt](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Thu âm lần đầu](#first-take) · [Biểu diễn và chỉnh sửa](../../docs/playing.md) · [Ảnh chụp màn hình theo nền tảng](../../docs/screenshots/README.md)

[Hướng dẫn sử dụng](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi) · [Bài thực hành](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=vi) · [Tìm nhạc cụ](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Chính sách quyền riêng tư](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Giấy phép mã nguồn](../../LICENSE) · [Điều khoản sử dụng âm nhạc và nhạc cụ](../../MUSIC.md) · [Thông báo về phông chữ](../../assets/Korean-font-LICENSE.txt)

## Nên mở ứng dụng nào?

- [Amigo Musician](#musician) — Tạo nhạc cụ và thêm phần đệm cho giai điệu.
- [Amigo Instrument](#instrument) — Chơi piano hoặc đánh trống trên điện thoại.
- [Amigo Player](#player) — Nghe nhạc và tạo danh sách phát.

## Cài đặt

Bộ cài đặt cho máy tính có cả ba ứng dụng. Trên Android, Instrument và Player hiển thị dưới dạng hai ứng dụng riêng biệt.

- **Windows 10/11** — Cài gói MSI 64 bit rồi mở ứng dụng từ menu Bắt đầu. Với bản ZIP chạy không cần cài đặt, hãy giải nén toàn bộ tệp trước khi chạy.
- **Linux** — Trên Ubuntu, hãy dùng PPA hoặc gói DEB. Mở gói Flatpak bằng trình quản lý phần mềm.
- **Android 8+** — Mở tệp APK trong thư mục Tải xuống để cài đặt.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Bạn có thể cài cả ba ứng dụng cùng lúc từ PPA chính thức. PPA này cũng cung cấp các bản alpha.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Nếu không có lệnh `add-apt-repository`, hãy chạy lần lượt `sudo apt update` và `sudo apt install software-properties-common` trước.

Mở ứng dụng từ menu ứng dụng. Sau này, hãy dùng trình cập nhật phần mềm của Ubuntu để cập nhật. Dùng `apt policy amigo-suite` để kiểm tra phiên bản đã cài và phiên bản dự kiến cài đặt.

### Dùng riêng một ứng dụng trên Linux · AppImage x86_64

Lưu tệp AppImage của ứng dụng bạn muốn dùng, cấp quyền thực thi rồi nhấp đúp vào tệp. Để thêm ứng dụng vào menu ứng dụng và danh sách «Mở bằng» của trình quản lý tệp, hãy thay tên tệp cho đúng rồi chạy các lệnh sau trong thư mục tải xuống.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Chạy lại cùng lệnh để hủy đăng ký. Nếu không có hộp thoại nào hiện ra, hãy dùng `--integrate` để đăng ký và `--unintegrate` để hủy. Nếu di chuyển hoặc thay thế tệp, hãy đăng ký lại. [Chạy không cần FUSE](../../README.dev.md#linux-appimage)

## Đổi ngôn ngữ hiển thị

Lần đầu mở, ứng dụng dùng ngôn ngữ của hệ thống. Bạn có thể đổi ngôn ngữ riêng cho từng ứng dụng. Thay đổi có hiệu lực ngay và được giữ lại cho lần mở sau. Chọn mục đầu tiên để quay về chế độ tự động.

- **Amigo Musician** — `Cài đặt → Ngôn ngữ / Language`
- **Amigo Player** — Trên máy tính, hãy nhấp chuột phải. Trên Android, hãy nhấn giữ nút Mở. → `Ngôn ngữ / Language`
- **Amigo Instrument** — Chọn ngôn ngữ ở đầu Kho nhạc cụ.

Tên bản nhạc, lời bài hát và tên nhạc cụ bạn tự đặt vẫn giữ nguyên. Một số thông báo hiện bằng tiếng Anh hoặc tiếng Hàn. Bản dịch tiếng Quenya đang trong giai đoạn thử nghiệm.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Hãy thu tiếng vỗ tay rồi thử chơi âm thanh đó trên các phím đàn. Thu piano và trống vào hai kênh riêng để có thể thu lại hoặc chỉnh âm lượng riêng cho trống mà vẫn giữ nguyên phần piano.

[ACE Music](https://acemusic.ai) · [Dùng AI sáng tác bản nhạc và câu nhạc](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Xem video biểu diễn · Jingle Bells (1:03)">
  </picture>
</a>

[Xem video biểu diễn · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Thu âm lần đầu

[First Light · AMM](../../examples/first-light.amm) · [Bài thực hành](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=vi)

1. **Mở bản nhạc thực hành** — Tải bản First Light có sẵn nhạc cụ ở trên. Chọn first-light.amm trong Tệp → Mở bài… để tải kênh Melody và nhạc cụ Bell keys.
2. **Nghe thử ba nốt nhạc** — Trong chế độ Nhạc cụ, chọn Bell keys và kiểm tra thiết lập Q=C4. Lần lượt nhấn rồi thả các phím Q, E và T. Quan sát con trỏ phát trên dạng sóng và kiểm tra C4, E4, G4 trên các phím đàn.
3. **Thêm kênh biểu diễn** — Trong chế độ Biểu diễn, nhấn + Kênh ở danh sách kênh. Chọn kênh mới và kiểm tra xem ô nhạc cụ có hiển thị Bell keys không. Hai kênh dùng cùng âm sắc và kênh mới chưa có nốt nhạc nào.
4. **Thu âm từ nốt đầu tiên** — Chọn kênh mới, đặt phách bắt đầu là 0 rồi bật Căn lưới khi thu. Nhấn ● Thu âm để chờ nốt đầu tiên. Chơi lần lượt Q, E, T cách nhau một phách rồi nhấn ■ Dừng. Trên màn hình sẽ còn lại ba khối nốt nhạc.
5. **Di chuyển khối nốt nhạc và chỉnh độ dài** — Ở chế độ xem ngang của Chỉnh sửa, kéo phần giữa khối G4 sang phải nửa phách để nốt bắt đầu ở phách 2.5. Kéo cạnh phải để tăng độ dài nốt lên một phách. Nhấn Ctrl+Z để hoàn tác thay đổi độ dài rồi nhấn Ctrl+Y để làm lại.
6. **Lưu bản ghi âm của bạn** — Chọn Tệp → Lưu thành…, nhập my-first-take.amm rồi lưu. Tệp nhạc thực hành này đã có sẵn nhạc cụ. Đừng đóng bản nhạc cho đến khi bạn lưu xong lịch sử chỉnh sửa.
7. **Giữ lại lịch sử chỉnh sửa** — Giữ nguyên dự án đang mở rồi chọn Tệp → Lưu lịch sử chỉnh sửa…. Lưu lịch sử với tên my-first-take.amr trong cùng thư mục với bản nhạc vừa tạo. Tệp AMM chứa bản nhạc, còn tệp AMR lưu lịch sử để bạn có thể chuyển qua lại giữa các thời điểm chỉnh sửa.
8. **Xuất bốn phách đầu tiên sang WAV** — Chọn Tệp → Xuất âm thanh…. Chọn WAV, stereo và Vùng chọn, sau đó nhập 0 vào ô bắt đầu và 4 vào ô kết thúc. Chọn Bản phối đầy đủ rồi nhấn Xuất… để lưu my-first-take.wav.

### Bắt đầu sáng tác và phối khí với bốn ô nhịp

`Tệp → Bài mới` · Studio Kit / Studio Piano

1. Khi đã dừng phát, nhấn F8 rồi mở `Soạn nhạc`. Trong Studio Kit, chia một ô nhịp thành 16 bước. Đặt C2 ở các bước 1, 5, 9, 13 và D2 ở các bước 5, 13. Sao chép ô nhịp này thêm ba lần.
2. Trong Studio Piano, nhập lần lượt C · G · Am · F, mỗi hợp âm dài bốn phách, rồi thử rải các hợp âm. Bạn cũng có thể nhận gợi ý hợp âm phù hợp với giai điệu.
3. Các câu nhạc được liên kết trong bản phối sẽ thay đổi cùng nhau. Để chỉ sửa câu cuối, hãy giữ Ctrl và kéo để tạo một bản sao độc lập.
4. Dùng hiệu ứng chuyển âm chéo để nối các đoạn âm thanh chồng lên nhau. Bạn có thể thu riêng nhiều đầu vào của cùng một thiết bị rồi chọn lần thu ưng ý cho từng đầu vào.
5. Tạo âm thanh bằng phương pháp tổng hợp tương tự, FM hoặc bảng sóng. Chọn một trong mười đường cong để điều khiển sự thay đổi của âm sắc hoặc âm lượng.
6. Phân tích độ to tích hợp và mức đỉnh thực ở kênh tổng rồi so sánh với bản gốc.

[Soạn nhạc](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#studio-1) · [Phối khí](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#studio-2) · [Bộ tổng hợp âm](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#studio-3)

### Nhạc cụ · Bộ trộn

Mở AMI, SF2 hoặc SF3 qua Nhập nhạc cụ…, đánh dấu các thiết lập sẵn bạn muốn dùng rồi nhấn Đã chọn · Thêm. Tại đây, bạn cũng có thể trích xuất nhạc cụ từ tệp tracker. Trong Xuất bộ nhạc cụ…, chọn âm sắc bạn đã tạo rồi lưu thành bộ nhạc cụ AMI.

Bật bộ nén cho phần bass rồi đổi nguồn sidechain từ tín hiệu của chính phần bass sang kênh trống kick. Hạ ngưỡng để âm lượng bass chỉ giảm nhẹ khi tiếng trống kick vang lên. Nếu sang phách tiếp theo mà âm lượng bass vẫn nhỏ, hãy rút ngắn thời gian nhả.

### [Số chỉ nhịp và điểm bắt đầu đếm](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-1)

Dấu đầu tiên trên máy đếm nhịp là phách mạnh. Máy vẫn gõ khi đã dừng phát. Trong lúc chờ thu, máy sẽ đếm lại từ thời điểm bạn chơi nốt đầu tiên.

Trong “Biểu diễn”, chọn 4/4 và bật máy đếm nhịp. Đếm đủ bốn tiếng gõ rồi thử chuyển sang 6/8. Ở nhịp 6/8, hai nốt đen chấm dôi tạo thành một ô nhịp. Hãy kiểm tra xem tiếng gõ cao hơn có vang lên đúng lúc chỉ báo quay về dấu đầu tiên không.

### [Cảnh và đoạn](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-2)

Trong bảng “Trực tiếp”, mỗi hàng là một cảnh, mỗi cột là một kênh. Mỗi ô tham chiếu đến một đoạn trong bài gốc. Khi chuyển cảnh, kênh ứng với ô trống sẽ dừng.

Chọn một bài có nhiều ô nhịp và dừng phát. Trong “Trực tiếp”, nhấn “Gợi ý cảnh”, xem kết quả rồi nhấn “Áp dụng gợi ý”. Dùng “Tự điền” để đặt phách bắt đầu và độ dài cho các ô trống. Phát hàng đầu tiên rồi hẹn phát hàng thứ hai vào “Ô nhịp sau”. Khi sang ô nhịp mới, dấu đang phát sẽ chuyển theo. Nhấn vào một ô thì chỉ kênh tương ứng thay đổi.

### [Đưa buổi diễn vào bản phối](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-3)

“Thu buổi diễn” ghi lại những lần chuyển thực sự diễn ra. “Thêm vào bản phối” sẽ thêm các nốt cùng dữ liệu điều khiển âm lượng và pan vào cuối bài. Tiếng vang và hiệu ứng chồng âm có thể khác đi.

Bật “Thu buổi diễn” rồi chơi lần lượt hai cảnh. Kéo cần gạt xuống rồi đẩy lên, nhấn “Dừng tất cả”, sau đó nhấn “Thêm vào bản phối”. Nghe các ô nhịp vừa thêm, nhấn “Hoàn tác” một lần rồi nhấn “Làm lại”. Khi đóng bài, bạn sẽ mất những buổi diễn chưa thêm vào bản phối.

### [Chuyển nhạc trong trò chơi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-5)

Các kênh bắt đầu hoặc ngừng phát theo cường độ. Đặt cảnh tiếp theo và số lần lặp rồi bật điều kiện. Tại điểm chuyển, cường độ sẽ quyết định hướng đi tiếp theo.

Bật “Trạng thái trò chơi” và đặt ngưỡng của trống là 0.7. Tăng cường độ từ 0.6 lên 0.7. Đặt thời gian chuyển là 2 phách rồi chọn Linear và Ease trong mười đường cong để so sánh. Nghe âm lượng ở giữa đoạn chuyển khi bật “Công suất không đổi” và kiểm tra mức đỉnh. Nhấn ✦ để phát một câu nhạc ngắn đúng một lần trên nền nhạc. Trình phát thông thường sẽ phát bản phối mặc định.

[Điều khiển theo thời gian thực trong engine](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Chỉnh cao độ giọng hát](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-6)

Trong “Giọng hát”, nhập bản thu đơn ca rồi nhấn “Tự phân tích” để xem đường cao độ thực tế và các khối biểu thị nốt đích. Hệ thống bỏ qua nốt ngắn hơn 50 ms hoặc có cao độ không chắc chắn.

Cho ứng dụng tự chọn giọng rồi nhấn “Tự hiệu chỉnh”. Kéo các khối lên xuống, điều chỉnh mức hiệu chỉnh và thời gian chuyển. Đặt “Rung âm” ở 100% để giữ độ rung ban đầu. So sánh bản gốc với bản đã chỉnh rồi thêm kết quả vào kênh mới. Khi bạn nhấn “Chuyển thành nốt”, nhạc cụ đã chọn sẽ chơi các nốt đích từ phách hiện tại.

### [Tách các bè](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-7)

HPSS tách âm gõ và âm ngân, không thể dùng để tách riêng giọng hát. ACE-Step Base dùng mô hình đã cài trên máy để ước tính bè bạn chọn.

Nhập một bài dài tối đa 10 phút rồi nghe riêng từng phần do HPSS tách ra. Nếu đã có mô hình, hãy thử chỉ tách trống rồi so sánh cùng một đoạn. Nếu âm tách ra quá nhỏ, hãy xem cảnh báo. Kết quả có thể lẫn âm gốc hoặc thiếu âm, vì vậy chỉ thêm các bè cần thiết vào kênh mới. Chế độ mặc định giữ thời điểm phát và vị trí âm thanh nổi của bản gốc. Nếu tín hiệu AI quá yếu, trống và bass có thể có bản HPSS riêng chỉ dựa trên phân tích tín hiệu. Chọn riêng ACE-Step để nghe đầu ra của mô hình.

### [Thư viện và chia sẻ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-8)

Thêm thư mục vào “Tệp của tôi” để tìm các tệp AMI, AMM, AML nằm ngay trong thư mục đó. Khi tải nội dung chính thức, ứng dụng tải cả các tệp liên kết và kiểm tra kích thước cùng mã SHA-256.

Trong danh sách GitHub, xem nguồn và điều khoản sử dụng của Disco Shark rồi tải xuống. ArcadeBand cũng sẽ được tải về cùng. Dùng “Lưu thành” để lưu với tên khác trước khi chỉnh sửa. Đặt tệp cần chia sẻ và các tệp liên kết trong cùng một thư mục. Kiểm tra quyền phân phối cho cả nhạc cụ và lời bài hát, rồi ghi rõ nguồn và điều khoản sử dụng. “Tạo thư mục chia sẻ…” chỉ tạo bản sao trên máy, không tải lên.

<a name="ai"></a>

### Dùng AI sáng tác bản nhạc và câu nhạc

Trên máy tính, mở `AI → Cài đặt và kết nối…`. Ứng dụng chỉ tích hợp sẵn chức năng kết nối. Bạn vẫn có thể thu âm, chỉnh sửa và phát nhạc mà không cần mô hình hay công cụ bên ngoài.

[ACE Music](https://acemusic.ai) V1 Flash — Để sáng tác một bản nhạc không lời mới hoặc chỉnh sửa một bè, hãy cài [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Đọc Điều 5 và Phụ lục A của [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Sau khi đồng ý với các điều khoản và chấp thuận tải xuống, nhấn `Cài đặt Flash cục bộ` rồi nhấn `Bắt đầu hoặc kết nối`.

**Lego** — Để thêm giai điệu hoặc thay một đoạn nhạc, hãy xem điều khoản của [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) và [Mô hình cơ sở](https://huggingface.co/ACE-Music/acestep-v15-base). Chọn thiết bị tính toán và vị trí cài đặt, đồng ý với các điều khoản rồi cài đặt. Bạn cũng có thể chọn thư mục của môi trường sẵn có để kết nối.

Mô hình được tải trực tiếp từ nguồn phát hành chính thức về thiết bị của bạn. Giấy phép MIT của Amigo không áp dụng cho các công cụ bên ngoài và mô hình. [AI · MCP](../../docs/ai-integration.md)

### Lưu và chia sẻ

Dừng phát rồi chọn `Toàn bài` và `Bản phối đầy đủ` trong `Tệp → Xuất âm thanh…`. Lưu dưới dạng MP3, WAV, FLAC hoặc Ogg để người khác có thể nghe mà không cần Amigo.

Trong chế độ Bản nhạc, chọn kênh nhạc cụ để xem trước trang A4. Chọn Vừa chiều rộng rồi nhấn Lưu PDF… để lưu tất cả các trang của bè đã chọn dưới dạng PDF véc-tơ. Bản nhạc hiển thị ở số chỉ nhịp 4/4 với lưới nốt móc kép (1/16).

[Phím](../../docs/playing.md#pc-키보드-연주) · [Sửa nốt](../../docs/playing.md#타임라인-탐색) · [Lời bài hát](../../docs/playing.md#곡-정보와-가사) · [Bộ trộn](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Khi bạn chạm vào piano, trống, guitar bass hoặc sáo, vị trí vừa chạm sẽ sáng lên và tên nốt sẽ hiện phía trên. Khi tạo nhạc cụ mới, hãy vẽ các vùng cảm ứng trên ảnh của bạn. Để chỉnh sửa trong lúc chơi, nhấn giữ biểu tượng bút chì ở góc màn hình.

![C2 hiện ra khi chạm vào trống](../../docs/screenshots/instrument-drums.png)

### Thu tiếng trống bằng điện thoại

1. Kết nối máy tính và điện thoại vào cùng một mạng. Bật `Đầu vào → Cho phép kết nối` trong Musician, rồi chạm vào `Kết nối Musician` trên điện thoại và chọn máy tính. Sau khi kết nối, âm thanh sẽ phát từ máy tính.
2. Chỉ nhấn `Kết nối · OK` trên máy tính khi mã xác nhận trên hai thiết bị trùng nhau.
3. Chọn điện thoại trong `Đầu vào → Vùng · Chỉnh sửa…`. Đặt `Đích` thành kênh Studio Kit rồi nhấn `Áp dụng`.
4. Mở bộ trống trên điện thoại rồi nhấn Thu âm trong chế độ `Biểu diễn` của Musician. Quá trình thu bắt đầu từ tiếng trống đầu tiên.

Trên máy tính, Instrument mở trong trình duyệt mặc định. Nhạc cụ bạn tạo được lưu trong trình duyệt đó.

### [Hòa tấu bằng điện thoại](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#learn-4)

Ngay cả khi PC đã chấp nhận kết nối, quyền điều khiển pad mặc định vẫn tắt. “Tự động · Chọn” sẽ chọn kênh đầu tiên được gán. Có toàn quyền thì bạn còn có thể chuyển cảnh và dùng “Dừng tất cả”.

Kết nối Amigo Instrument và chỉ cho phép điều khiển một kênh. Trên điện thoại, mở “Pad trực tiếp”, chạm vào một ô rồi di chuyển cần gạt. Trên PC, kiểm tra xem có đúng là chỉ kênh đó thay đổi không. Kiểm tra lại bố cục sau khi kết nối lại và cấp lại quyền cho thiết bị mới.

[Nhạc cụ](../../docs/playing.md#터치-악기) · [Đầu vào](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Tải [Parallax Postcard](../../samples/modules/parallax-postcard.amm) rồi mở bằng nút hình thư mục. Các nốt sáng lên khi đi qua đường giữa. Ngoài AMM, bạn còn có thể nghe các tệp MIDI, MOD, XM, S3M và IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Xem video biểu diễn · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Xem video biểu diễn · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Mở danh sách phát trong Amigo Player rồi thêm bản nhạc. Kéo các hàng để sắp xếp thứ tự rồi lưu dưới dạng AML. Nếu danh sách phát dùng đường dẫn tương đối, hãy giữ nguyên cấu trúc thư mục và gửi kèm tệp AMM cùng bộ nhạc cụ AMI đã liên kết. Nếu chế độ phát tự động bỏ qua một bản nhạc, hãy đưa con trỏ lên biểu tượng cảnh báo để xem lý do.

Nhấn + trong danh sách phát để thêm bản nhạc, sau đó bật chế độ lặp lại hoặc phát ngẫu nhiên. Bạn có thể lưu danh sách từ menu. Mở tệp AML sẽ thay thế danh sách hiện tại và bắt đầu phát từ bản đầu tiên.

Trên máy tính, hãy nhấp chuột phải. Trên Android, hãy nhấn giữ nút Mở. → `Lưu danh sách…`

Trên Android, nhạc vẫn phát khi bạn khóa màn hình. Bạn có thể điều khiển phát nhạc từ màn hình khóa. Để thoát, hãy đóng Player trong danh sách ứng dụng gần đây.

## Nghe các bản nhạc mẫu

Mỗi tệp AMM đã có sẵn nhạc cụ. Chỉ cần tải một tệp để nghe bằng Player hoặc chỉnh sửa bằng Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Đàn banjo và trống thép đối đáp trong khúc nhạc Giáng sinh. Lời tiếng Anh và tiếng Hàn hiện cùng lúc.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Dạo một vòng ven biển về đêm theo tiếng bass và synth của bản city pop này.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Kèn clarinet ngân nga trên nền điệu valse của piano. Lời bài hát đổi màu theo từng âm tiết.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Nghe tiếng celesta và tiếng gảy dây trong Kẹp hạt dẻ cùng lời chú giải hiện theo từng đoạn nhạc.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Kèn oboe chơi chủ đề trên nền đàn hạc. Khám phá 25 đường tiếng của cảnh trong màn II.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Tiếng synth đáp lại câu bass đảo phách.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Tiếng organ nhấn phách yếu trên nền pad stereo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Nghe lần lượt 70 nhạc cụ. Tên từng nhạc cụ hiện ở phần lời bài hát.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Ở 0:58, giai điệu chính lướt lên cao.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Ở 1:31, trống kick ngừng, chỉ còn tiếng bass và hợp xướng.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Ghi-ta và chuông luân phiên trong 8 ô nhịp đầu.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Lưu danh sách phát này và ba bản nhạc ngay phía trên vào cùng một thư mục.

[Nguồn và điều kiện sử dụng từng bản nhạc](../../MUSIC.md)

## Nên giữ lại những tệp nào?

| Tệp | Công dụng                 | Những gì cần giữ kèm                                                |
|-----|---------------------------|---------------------------------------------------------------------|
| AMM | Bản nhạc có thể chỉnh sửa | Nếu đã liên kết nhạc cụ bên ngoài, bạn cần giữ tệp AMI tương ứng.   |
| AMI | Bộ nhạc cụ                | Giữ nguyên đường dẫn tương đối giữa bản nhạc và bộ nhạc cụ.         |
| AML | Danh sách phát            | Danh sách chỉ lưu đường dẫn nên bạn cần giữ cả các tệp nhạc.        |
| AMR | Lịch sử chỉnh sửa         | Đặt tệp này cùng thư mục với tệp AMM cùng tên để khôi phục lịch sử. |

> Nếu không cần lịch sử chỉnh sửa, bạn có thể chỉ xóa tệp AMR. Bạn vẫn có thể phát và chỉnh sửa bản nhạc đã lưu trong tệp AMM.

Để gửi một tệp duy nhất có cả nhạc cụ bên ngoài, hãy chọn `Tệp → Lưu bản sao kèm mẫu âm…`.

## Khi cần trợ giúp

- Nếu không nghe thấy âm thanh, hãy nhấp ra ngoài ô nhập văn bản rồi thử chơi lại. Thử áp dụng Mặc định của thiết bị vào Âm thanh → Đầu ra. Kiểm tra theo thứ tự Âm lượng tổng ở trên, Tắt tất cả ở 00 Lệnh bài nhạc, nút Tắt tiếng·Độc tấu của kênh và thiết bị xuất âm thanh của hệ điều hành.
- Mở tệp AMM trong trình quản lý tệp hoặc chọn chia sẻ với Amigo Player. Nếu không thấy ứng dụng trong danh sách, hãy mở bằng nút hình thư mục của Player. Nếu danh sách phát AML hiện cảnh báo, hãy nhấn giữ rồi cho phép truy cập thư mục nhạc qua Liên kết thư mục nhạc…. Nhạc vẫn phát khi bạn đóng màn hình. Bạn có thể tạm dừng hoặc thoát bằng thẻ đa phương tiện trong phần thông báo. Các nút hiển thị có thể khác nhau tùy thiết bị.
- Nếu chỉnh sửa nhầm, hãy nhấn Ctrl+Z để hoàn tác hoặc chọn thời điểm muốn quay lại trong `Chỉnh sửa → Lịch sử`.
- Nếu GitHub chỉ hiện thông tin về tệp nhạc hoặc video, hãy nhấn nút tải xuống.

## Học trong trình duyệt

- [Hướng dẫn sử dụng](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=vi) — Khám phá màn hình chỉnh sửa qua các video biểu diễn.
- [Bài thực hành](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=vi) — Làm theo 8 bước minh họa bằng hình động, từ lúc nhấn phím đàn đến khi lưu bản nhạc.
- [Tìm nhạc cụ](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Tìm âm sắc bạn muốn rồi tải bộ nhạc cụ AMI.

Để xem ngoại tuyến, hãy giải nén [Tệp ZIP chứa toàn bộ kho mã nguồn](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) rồi dùng trình duyệt mở `index.html`, `tutorial.html` và `instruments.html` trong `docs/guide`. Giữ nguyên cấu trúc thư mục để video và bản nhạc thực hành phát được.

[Chính sách quyền riêng tư](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Phát triển và biên dịch](../../README.dev.md)
