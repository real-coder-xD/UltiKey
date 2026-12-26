<p align="center">
  <img src="assets/banner.png" alt="UltiKey — Bộ gõ tiếng Việt mã nguồn mở cho Windows" width="100%" />
</p>

<h1 align="center">UltiKey</h1>

<p align="center">
  Bộ gõ tiếng Việt độc lập, gọn nhẹ và hiện đại cho <b>Windows 10 / 11</b>, viết hoàn toàn bằng <b>Rust</b>.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-656FAA.svg" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-656FAA.svg" alt="Platform: Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Built%20with-Rust%202024-orange.svg" alt="Built with Rust 2024" />
  <img src="https://img.shields.io/badge/Tests-202%20Passed-656FAA.svg" alt="Tests: 202 Passed" />
</p>

---

**UltiKey** hoạt động hoàn toàn **độc lập (không phụ thuộc Windows TSF / không cần bật gói ngôn ngữ `ENG/VIE` của Windows)**, gõ mượt trực tiếp trên mọi ứng dụng từ Win32, Notepad, Word, Excel, trình duyệt (Chrome/Edge/Firefox), Electron (VS Code, Discord, Zalo) đến đổi tên file/thư mục trong File Explorer và ứng dụng chạy quyền Administrator.

- **Lõi xử lý tốc độ cao (`ultikey-core`)** — bộ phân tích âm tiết không cấp phát động (`zero-allocation`), đạt tốc độ xử lý **>6,5 triệu phím/giây (~150 ns/phím)**.
- **Độc lập, ổn định & tối ưu độ trễ** — gửi ký tự theo chênh lệch tối thiểu (`minimal diff`) qua `SendInput`, mọi lệnh Win32 truy vấn ngữ cảnh đều có timeout (`SendMessageTimeoutW`) để không bao giờ bị Windows gỡ hook.
- **Tích hợp chụp màn hình nhanh (`Ctrl + Alt + S`)** — giao diện kính mờ sáng đồng bộ chủ đề, chọn vùng / cửa sổ / toàn màn hình và chép thẳng ảnh vào Clipboard hoặc lưu PNG.
- **Đóng gói 1 file duy nhất (`UltiKeySetup.exe`)** — cài đặt & cập nhật nóng không cần khởi động lại máy, tự dọn bản TSF cũ (nếu có) và tích hợp sẵn vào **Windows Settings → Installed Apps**.

---

## Tính năng chính

### 1. Bộ gõ tiếng Việt độc lập & chuẩn xác
- **3 kiểu gõ:** **Telex** đầy đủ, **Simple Telex** (giữ nguyên `w` đứng riêng và `[` `]`, tiện lập trình/song ngữ) và **VNI**.
- **Bỏ dấu tự do & đa quy tắc:** Hỗ trợ gõ dấu ở bất kỳ vị trí nào trong âm tiết (`dduocjw` → `được`, `duoc975` → `được`, `truongfw` → `trường`, `hoacjw` → `hoặc`), tùy chọn bỏ dấu **Kiểu mới** (`hoà`, `thuý`) hoặc **Kiểu cũ** (`hòa`, `thúy`).
- **Tùy chọn mở rộng:**
  - **Quick Telex** (`cc→ch`, `gg→gi`, `kk→kh`, `nn→ng`, `qq→qu`, `pp→ph`, `tt→th`).
  - **Phím tắt ngoặc vuông:** `[` → `ư`, `]` → `ơ`, `{` → `Ư`, `}` → `Ơ`.
  - **Cho phép phụ âm `f, j, w, z`:** Mở kiểm tra chính tả cho âm tiết mở đầu bằng `f/j/w/z` (hỗ trợ gõ Telex đầy đủ như `wwas` → `wá`).
  - **Tự động viết hoa đầu câu:** Tự viết hoa chữ cái đầu sau `.`, `!`, `?` + khoảng trắng hoặc `Enter`.
  - **Sửa gợi ý trình duyệt & Excel:** Khắc phục lỗi mất/nhân đôi ký tự khi thanh địa chỉ Chrome/Edge/Firefox hoặc ô Excel tự bôi đen gợi ý.
  - **Tự tắt khi khác bố cục US:** Tự động nhường phím khi người dùng chuyển sang bàn phím ngôn ngữ khác (Nhật, Hàn, Trung...).
- **Sửa dấu từ đã gõ & bảo vệ đổi tên File Explorer:** Quay lại cuối từ cũ để thêm/đổi/xóa dấu trực tiếp, nhận diện thông minh chế độ đổi tên file/thư mục (`_`, phần mở rộng `.exe`/`.png`, `@`, ngoặc vuông) và hỗ trợ phím **`Esc`** hoàn tác ngay về chuỗi ASCII gốc.

### 2. Gõ song ngữ Anh–Việt & App thông minh
- **Tự khôi phục từ tiếng Anh:** Kết hợp từ điển >5.060 từ tiếng Anh/lập trình, nhận diện hậu tố (`-s`, `-es`, `-ed`, `-ing`) và luật ngữ âm âm tiết khép (`c/ch/p/t`) để giữ nguyên `text`, `test`, `loop`, `password`, `diff`, `error`, `struct`, `usize`...
- **Lá chắn Code / URL / Đường dẫn / Email:** Tự động bảo vệ chuỗi kỹ thuật chứa `_`, `\`, `/`, `.`, `::`, `@`, `0x` mà không ảnh hưởng cặp từ tiếng Việt như `có/không`.
- **Từ điển bỏ qua cá nhân (Whitelist):** Thêm tên riêng, thương hiệu hoặc mã dự án không bao giờ bị biến đổi dấu.
- **App thông minh & Nhớ V/E theo từng ứng dụng:**
  - Chọn nhanh danh sách công cụ lập trình (VS Code, Cursor, Terminal, PowerShell, JetBrains...) và Game (tránh dính `WASD`), hoặc thêm `.exe` tùy chỉnh kèm phân loại rõ ràng.
  - Hỗ trợ gán **kiểu gõ riêng theo từng ứng dụng** (`Telex` / `Simple Telex` / `VNI`).
  - **Auto Per-App V/E Memory:** Tự ghi nhớ trạng thái Việt/Anh của từng ứng dụng khi chuyển cửa sổ bằng `Alt + Tab` hoặc nhấp chuột (`EVENT_SYSTEM_FOREGROUND`), kèm **ô nổi `V / E` (OSD)** click-through gọn nhẹ khi chuyển đổi.
  - **Hỗ trợ ứng dụng Administrator:** Tùy chọn chạy quyền Admin lúc đăng nhập qua Task Scheduler (`/RL HIGHEST`, không hiện hộp thoại UAC).

### 3. Gõ tắt nâng cao (Macro v2)
- **Tiền tố linh hoạt:** Hỗ trợ tiền tố `;`, `/`, `@`, `#`, `!`, `:` hoặc từ thường; kèm sẵn 15 mẫu thông dụng (`;vn`, `;tv`, `;date`, `;iso`, `;time`, `;now`, `;todo`...).
- **Giữ chữ HOA/thường thông minh:** `;vn` → `Việt Nam`, `;Vn` → `Việt Nam`, `;VN` → `VIỆT NAM` (tự bảo vệ chữ hoa/thường URL trong `{clip}`).
- **Biến động theo giờ máy:** `{clip}`, `{cursor}`, `{date}`, `{iso_date}`, `{time}`, `{time_sec}`, `{datetime}`, `{year}`, `{month}`, `{day}`, `{user}`, `\n`, `\t`.
- **An toàn Clipboard & hỗ trợ gõ ở chế độ `E`:** Dán nhanh macro dài/nhiều dòng qua Clipboard (`Ctrl+V` + khôi phục Clipboard cũ, tự chuyển về `SendInput` nếu Clipboard đang chứa ảnh/file để không làm mất dữ liệu), hỗ trợ `{cursor}` an toàn kể cả khi đang giữ `Shift`.
- **Tương thích UniKey / EVKey:** Nhập/xuất trực tiếp file `.txt` (hỗ trợ UTF-8, UTF-8 BOM, UTF-16 LE/BE, Windows-1252).

### 4. Chụp màn hình, Chuyển mã & Giao diện hiện đại
- **Chụp màn hình nhanh (`Ctrl + Alt + S`):**
  - Phủ kính mờ chủ đề sáng `#656FAA`, hỗ trợ **Vùng chọn (`1`)**, **Cửa sổ (`2`)**, **Toàn màn hình (`3`)**, `Space` / `Enter` để chụp và `Esc` để thoát.
  - Tự sao chép thẳng ảnh vào Clipboard (`Ctrl + V` dán ngay vào Zalo, Discord, Word...) hoặc giữ `Shift` / bật **Lưu PNG** để xuất file.
- **Chuyển mã tiếng Việt hai chiều (Clipboard & File `.txt` / `.rtf`):**
  - Tự nhận diện và chuẩn hóa **Unicode tổ hợp (NFD — macOS/PDF) → dựng sẵn (NFC)**, **TCVN3 (ABC / `.VnTime`) ↔ Unicode**, **VNI-Windows ↔ Unicode**, **VIQR → Unicode**.
  - Chuyển đổi trực tiếp file **`.txt` / `.rtf`** sang Unicode (giữ nguyên định dạng RTF và tự đổi font `.Vn*`/`VNI-*` trong `\fonttbl`).
  - Tiện ích xử lý văn bản: bỏ dấu tiếng Việt, đảo HOA/thường (sửa CapsLock), Viết Hoa Đầu Từ, IN HOA, chữ thường.
- **Giao diện Light-theme đồng bộ & Khay hệ thống:**
  - Bảng điều khiển bo góc mượt, thanh cuộn sát mép phải, toàn bộ icon vector sắc nét theo tông chủ đạo `#656FAA`.
  - Icon khay hệ thống **`V` đỏ / `E` xanh tím (`#656FAA`)** nền trong suốt sắc nét trên mọi taskbar Sáng/Tối; nhấp chuột trái để đảo nhanh `V ↔ E`, nhấp chuột phải để mở **Tray Flyout** điều khiển nhanh.
  - **Kiểm tra sức khỏe (Health Doctor)** 4 hạng mục và **Kiểm tra cập nhật** trực tiếp từ GitHub Releases.

---

## Phím tắt mặc định

| Phím tắt | Chức năng |
| --- | --- |
| `Alt + Z` *(tùy chỉnh)* | Bật/tắt `V ↔ E` theo ứng dụng (đổi được sang `Win + Space`, `Ctrl + Shift`, `Ctrl + Alt + Z`, `Ctrl + Shift + Z` hoặc Tắt) |
| `Esc` *(khi từ có dấu)* | Hoàn tác từ đang gõ về đúng chuỗi phím ASCII gốc |
| `Ctrl + Alt + S` | Chụp màn hình nhanh (Vùng chọn / Cửa sổ / Toàn màn hình → Clipboard hoặc lưu PNG) |
| `Ctrl + Shift + F6` | Tự động chuyển mã Clipboard (NFD / TCVN3 / VNI-Windows → Unicode NFC) |
| `Ctrl + Shift + F7` | Bỏ dấu tiếng Việt trên văn bản trong Clipboard |
| `Ctrl + Shift + F8` | Đảo chữ HOA/thường trên Clipboard (sửa lỗi quên tắt CapsLock) |
| `Ctrl + Shift + F9` | Chuyển nhanh kiểu gõ `Telex → Simple Telex → VNI` |

---

## Cài đặt & Cập nhật

### Yêu cầu hệ thống
- Windows 10 hoặc Windows 11 (64-bit).

### Cài đặt bằng `UltiKeySetup.exe` (khuyến nghị)
1. Tải `UltiKeySetup.exe` từ mục **Releases** trên GitHub (hoặc tự build từ mã nguồn).
2. Double-click **`UltiKeySetup.exe`** để cài đặt hoặc nâng cấp vào `C:\Program Files\UltiKey` (tự dừng tiến trình cũ, cập nhật nóng không cần restart, đăng ký Windows **Settings → Installed Apps** và tự mở `UltiKey.exe` dưới quyền user thường).

### Cài đặt / Gỡ cài đặt im lặng (CLI)
```powershell
.\UltiKeySetup.exe /install
.\UltiKeySetup.exe /uninstall
```

> **Lưu ý về chữ ký số:** Bản build mã nguồn mở chưa có chứng thư thương mại (EV Code Signing) nên Windows SmartScreen có thể cảnh báo lần đầu. Bạn có thể đối chiếu SHA-256 trong `UltiKeySetup.exe.sha256` / `SHA256SUMS.txt` hoặc tự biên dịch từ mã nguồn.

---

## Cấu hình qua dòng lệnh (`ultikey-ctl`)

Cấu hình dùng chung lưu tại `C:\ProgramData\UltiKey\config.json`, bộ nhớ V/E theo app và log lưu tại `C:\ProgramData\UltiKey\logs\`.

```powershell
ultikey-ctl status                                                          # Xem cấu hình hiện tại
ultikey-ctl doctor                                                          # Kiểm tra sức khỏe hệ thống (4 hạng mục)
ultikey-ctl method <telex|simple|vni>                                       # Đổi kiểu gõ
ultikey-ctl tone <modern|classic>                                           # Đổi quy tắc bỏ dấu (hoà / hòa)
ultikey-ctl quicktelex <on|off>                                             # Bật/tắt Quick Telex
ultikey-ctl apphotkey <winspace|ctrlshift|altz|ctrlaltz|ctrlshiftz|off>     # Đổi phím tắt bật/tắt V/E
ultikey-ctl esc <on|off>                                                    # Bật/tắt phím Esc hoàn tác từ gốc
ultikey-ctl hotkeys <on|off>                                                # Bật/tắt phím tắt toàn cục (Ctrl+Shift+F6..F9 & Ctrl+Alt+S)
ultikey-ctl toggle                                                          # Bật/tắt bộ gõ mặc định

ultikey-ctl macro list                                                      # Liệt kê bảng gõ tắt
ultikey-ctl macro add <key> <value>                                         # Thêm gõ tắt (hỗ trợ \n, {clip}, {cursor}, {date}...)
ultikey-ctl macro rm <key>                                                  # Xóa gõ tắt
ultikey-ctl macro <on|off>                                                  # Bật/tắt gõ tắt
ultikey-ctl macro punct <on|off>                                            # Bật/tắt bung gõ tắt bằng dấu câu
ultikey-ctl macro test <key>                                                # Thử bung 1 macro
ultikey-ctl macro test-all                                                  # Kiểm tra bung toàn bộ macro

ultikey-ctl app list                                                        # Xem danh sách app tự chuyển tiếng Anh
ultikey-ctl app add <exe>                                                   # Thêm app (vd: Code.exe)
ultikey-ctl app rm <exe>                                                    # Gỡ app
ultikey-ctl app memory <list|clear>                                         # Xem / xóa bộ nhớ V/E đã học theo app

ultikey-ctl debug <on|off>                                                  # Bật/tắt Debug Log chi tiết
ultikey-ctl logs [N]                                                        # Xem N dòng cuối trong ultikey.log
ultikey-ctl open                                                            # Mở config.json bằng Notepad
```

---

## Kiến trúc mã nguồn

```text
UltiKey/
├── assets/
│   ├── banner.png      # Ảnh giới thiệu dự án cho GitHub / README
│   ├── icon.png        # Biểu tượng ứng dụng nguồn (512×512 PNG)
│   └── ultikey.ico     # Icon đa phân giải nhúng vào PE resource của .exe
├── crates/
│   ├── ultikey-core/   # Lõi Telex/SimpleTelex/VNI zero-allocation, phonotactics, từ điển >5.060 từ,
│   │                   # Macro v2, bộ chuyển mã (NFD/TCVN3/VNI/VIQR/RTF), per-app memory, Health Doctor
│   ├── ultikey-gui/    # Control Panel Light-theme (eframe), bộ gõ Hook độc lập (hook_engine),
│   │                   # chụp màn hình Ctrl+Alt+S (snip), OSD nổi V/E (osd), Tray & Flyout, File converter
│   ├── ultikey-ctl/    # CLI cấu hình & chẩn đoán nhanh
│   └── ultikey-setup/  # Trình cài đặt UAC 1 file (UltiKeySetup.exe) nhúng sẵn UltiKey.exe + ultikey-ctl.exe
├── scripts/
│   ├── build-setup.ps1 # Build release x64 và đóng gói UltiKeySetup.exe + SHA-256
│   └── sign-local.ps1  # Ký số Authenticode (PFX hoặc self-signed cục bộ)
├── packaging/winget/   # Manifest mẫu cho Windows Package Manager (winget)
└── .github/workflows/  # CI Windows x64: Clippy, Test, Build & GitHub Release
```

---

## Build từ mã nguồn & Kiểm thử

### Công cụ cần cài
- [Rust (rustup)](https://rustup.rs/) bản stable (`x86_64-pc-windows-msvc`).
- Visual Studio Build Tools (C++ workload + Windows 10/11 SDK có `rc.exe`).

### Kiểm tra Lint & Chạy toàn bộ Test
```powershell
# Kiểm tra Clippy sạch cảnh báo
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path crates/ultikey-setup/Cargo.toml --all-targets -- -D warnings

# Chạy toàn bộ 202 bài test (gồm 100 test trường hợp đặc biệt song ngữ, kiểm thử 1.000 từ tiếng Việt,
# stress/fuzz >1,6 triệu phím, benchmark tốc độ, kiểm tra 144 nguyên âm Unicode và 134 ký tự chuyển mã)
cargo test --workspace
cargo test --manifest-path crates/ultikey-setup/Cargo.toml
```

### Đóng gói `UltiKeySetup.exe`
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-setup.ps1
```
Lệnh trên biên dịch bản release `x64` cho `UltiKey.exe` và `ultikey-ctl.exe`, nhúng vào `crates/ultikey-setup/payload/` và xuất `UltiKeySetup.exe` cùng mã băm `UltiKeySetup.exe.sha256` tại thư mục gốc.

*(Tùy chọn)* Ký số cục bộ bằng chứng thư tự ký hoặc file `.pfx`:
```powershell
.\scripts\sign-local.ps1 -CreateSelfSigned
# hoặc:
.\scripts\sign-local.ps1 -PfxPath C:\path\cert.pfx -PfxPassword <password>
```

---

## Khắc phục sự cố & Gỡ lỗi

1. **Chạy công cụ chẩn đoán tích hợp:**
   ```powershell
   ultikey-ctl doctor
   ```
   Hoặc mở tab **Công cụ & Sao lưu → Kiểm tra sức khỏe hệ thống** trong `UltiKey.exe`.
2. **Bật nhật ký chi tiết khi báo lỗi (Issue):**
   ```powershell
   ultikey-ctl debug on
   # Thực hiện lại thao tác gây lỗi, sau đó trích xuất log:
   ultikey-ctl logs 80
   ```
   Nhật ký xoay vòng tự động (tối đa 1 MB) tại `C:\ProgramData\UltiKey\logs\ultikey.log` (lỗi nghiêm trọng luôn tự ghi kể cả khi tắt Debug Log).
3. **Không gõ được tiếng Việt trong cửa sổ chạy quyền Administrator:**
   Bật tùy chọn **Chạy quyền Admin khi khởi động** trong tab **Tổng quan** (hoặc chạy `UltiKey.exe` với quyền Administrator).

---

## Quyền riêng tư & An toàn

- **100% ngoại tuyến (Offline):** Bộ gõ không mở kết nối mạng và không gửi dữ liệu gõ phím ra ngoài.
- **Không lưu nội dung gõ phím:** Ngay cả khi bật Debug Log, nhật ký chỉ ghi sự kiện cấu hình, vòng đời ứng dụng và thông báo lỗi — không ghi nội dung văn bản người dùng gõ.
- **Kết nối mạng duy nhất (tùy chọn):** Chỉ gửi yêu cầu HTTPS tới `api.github.com` khi người dùng chủ động bấm **Kiểm tra cập nhật** trong `UltiKey.exe`.

---

## Đóng góp & Giấy phép

Mọi báo lỗi (Bug Report), đề xuất tính năng (Feature Request) và Pull Request đều được hoan nghênh. Khi báo lỗi gõ phím, vui lòng đính kèm:
- Tên ứng dụng đang gõ (ví dụ: Chrome, Word, Zalo, VS Code...)
- Kiểu gõ đang bật (`Telex` / `Simple Telex` / `VNI`) và chuỗi phím đã nhấn
- Kết quả thực tế so với kết quả mong muốn (kèm đầu ra `ultikey-ctl doctor`)

Dự án được phát hành theo giấy phép [MIT](LICENSE).
