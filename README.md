# UltiKey

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64%20%2B%20x86)-0078D6.svg)](#cài-đặt--cập-nhật)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%202024-orange.svg)](#build-từ-mã-nguồn)

**UltiKey** là bộ gõ tiếng Việt mã nguồn mở thuần **Windows Text Services Framework (TSF)**, viết bằng **Rust**.

- **Phần gõ tiếng Việt (`ultikey_tsf.dll`) thuần Windows IME (không dùng `WH_KEYBOARD_LL`)** — chạy trực tiếp qua Windows Text Services Framework (TSF); chỉ tiến trình khay hệ thống tùy chọn (`UltiKey.exe`) mới cài hook nhẹ cho phím tắt bật/tắt `Alt + Z`.
- **Kiến trúc Zero-Daemon** — phần gõ tiếng Việt (`ultikey_tsf.dll`) hoạt động độc lập trong từng tiến trình ứng dụng, không cần tiến trình nền để gõ; `UltiKey.exe` là bảng điều khiển / biểu tượng khay hệ thống tùy chọn.
- **Song kiến trúc (Dual-Arch)** — hỗ trợ đồng thời ứng dụng **64-bit (`x64`)** và **32-bit WoW64 (`x86`)**, tương thích cả UWP/AppContainer (Edge, Notepad mới, Start Menu) lẫn ứng dụng chạy quyền Administrator.
- **Hiệu năng lõi cao** — bộ phân tích âm tiết không cấp phát động (`zero-allocation`), đạt tốc độ xử lý **>6,5 triệu phím/giây (~150 ns/phím)**.

---

## Mục lục

- [Tính năng chính](#tính-năng-chính)
- [Phím tắt mặc định](#phím-tắt-mặc-định)
- [Cài đặt & Cập nhật](#cài-đặt--cập-nhật)
- [Cấu hình qua dòng lệnh (`ultikey-ctl`)](#cấu-hình-qua-dòng-lệnh-ultikey-ctl)
- [Kiến trúc mã nguồn](#kiến-trúc-mã-nguồn)
- [Build từ mã nguồn & Kiểm thử](#build-từ-mã-nguồn--kiểm-thử)
- [Khắc phục sự cố & Gỡ lỗi](#khắc-phục-sự-cố--gỡ-lỗi)
- [Quyền riêng tư & An toàn](#quyền-riêng-tư--an-toàn)
- [Đóng góp & Giấy phép](#đóng-góp--giấy-phép)

---

## Tính năng chính

### 1. Bộ gõ tiếng Việt thuần Windows TSF
- **3 kiểu gõ:** **Telex** đầy đủ, **Simple Telex** (không biến `w` đứng riêng thành `ư` và bỏ phím `[` `]`, tiện cho lập trình/song ngữ) và **VNI**.
- **Bỏ dấu tự do & đa quy tắc:** Hỗ trợ gõ dấu ở bất kỳ vị trí nào trong âm tiết (`dduocjw` → `được`, `duoc975` → `được`, `truongfw` → `trường`, `hoacjw` → `hoặc`), tùy chọn bỏ dấu **Kiểu mới** (`hoà`, `thuý`) hoặc **Kiểu cũ** (`hòa`, `thúy`).
- **Tùy chọn mở rộng:** **Quick Telex** (`cc→ch`, `gg→gi`, `kk→kh`, `nn→ng`, `qq→qu`, `pp→ph`, `tt→th`), phím tắt `[` → `ư`, `]` → `ơ`, `{` → `Ư`, `}` → `Ơ`.
- **Sửa dấu từ đã gõ (TSF Surrounding Text):** Xóa khoảng trắng hoặc đưa con trỏ về cuối từ cũ để thêm/đổi/xóa dấu trực tiếp (`hoa` + `f` → `hoà`, `mà` + `s` → `má`, `mát` + `z` → `mat`), có lá chắn tránh sửa nhầm biến/URL/đường dẫn (`foo_ban`, `file.doc`, `std::con`).
- **Hoàn tác nhanh bằng `Esc`:** Nhấn `Esc` khi từ đang gõ có dấu tiếng Việt để trả ngay về chuỗi ASCII gốc (`việt` → `vieetj`); tự động nhường phím `Esc` khi từ không có dấu.
- **Lá chắn `KBDVNTC.DLL`:** Chặn lỗi bố cục bàn phím tiếng Việt cũ của Windows làm hàng phím số `0–9`, `-`, `=`, `[`, `]` biến thành `ăâêô`.

### 2. Gõ song ngữ Anh–Việt & Quản lý theo ứng dụng
- **Tự khôi phục từ tiếng Anh:** Kết hợp từ điển >5.060 từ tiếng Anh/lập trình, bộ nhận diện hậu tố (`-s`, `-es`, `-ed`, `-ing`) và luật ngữ âm âm tiết khép (`c/ch/p/t`) để giữ nguyên `text`, `test`, `loop`, `password`, `diff`, `error`, `struct`, `usize`...
- **Lá chắn Code / URL / Đường dẫn / Email:** Tự động giữ nguyên chuỗi kỹ thuật chứa `_`, `\`, `/`, `.`, `::`, `@`, `0x` (`MAX_BUFFER_SIZE`, `0xDEAD_BEEF`, `foo_bar`, `test.gif`, `/usr/bin/env`, `std::var`, `user@domain.com`) mà không ảnh hưởng cặp từ tiếng Việt như `có/không`.
- **Từ điển bỏ qua cá nhân (Whitelist):** Cho phép thêm tên riêng, thương hiệu hoặc mã dự án không bao giờ bị bỏ dấu.
- **App thông minh & Tự nhớ V/E theo từng ứng dụng:**
  - Danh sách ứng dụng tự chuyển sang tiếng Anh (IDE, Terminal, Game tránh dính phím `WASD`) và chọn **kiểu gõ riêng theo từng `.exe`**.
  - **Auto Per-App V/E Memory:** Nhấn phím tắt theo app (mặc định `Alt + Z`, đổi được sang `Ctrl + Alt + Z`, `Ctrl + Shift + Z` hoặc tắt) để chuyển Việt/Anh riêng cho ứng dụng hiện tại; tự động ghi nhớ khi `Alt + Tab` hoặc mở lại.

### 3. Gõ tắt nâng cao (Macro v2)
- **Tiền tố linh hoạt:** Hỗ trợ tiền tố `;`, `/`, `@`, `#`, `!`, `:` hoặc từ thường; đi kèm 15 mẫu thông dụng có sẵn (`;vn`, `;tv`, `;date`, `;iso`, `;time`, `;now`, `;todo`...).
- **Giữ chữ HOA/thường thông minh:** `;vn` → `Việt Nam`, `;Vn` → `Việt Nam`, `;VN` → `VIỆT NAM` (tự bảo vệ chữ hoa/thường URL bên trong `{clip}`).
- **Biến động (theo múi giờ Windows thật):** `{clip}`, `{cursor}`, `{date}`, `{iso_date}`, `{time}`, `{time_sec}`, `{datetime}`, `{year}`, `{month}`, `{day}`, `{user}`, `\n`, `\t`.
- **Đặt con trỏ `{cursor}` & Macro nhiều dòng:** Hỗ trợ đặt con trỏ tự động vào giữa snippet (`[]({cursor})`, `<a href="{cursor}"></a>`) và xuống dòng bằng `Shift + Enter` tương thích trình duyệt/chat (Zalo, Discord, Slack, Chrome, Word, Notepad).
- **Tương thích UniKey / EVKey:** Nhập/xuất trực tiếp file gõ tắt `.txt` (hỗ trợ UTF-8, UTF-8 BOM, UTF-16 LE/BE, ANSI Windows-1252).

### 4. Bộ công cụ chuyển mã, Khay hệ thống & Chẩn đoán
- **Chuyển mã hai chiều (Clipboard & File `.txt` / `.rtf`):**
  - Tự động nhận diện và chuẩn hóa **Unicode tổ hợp (NFD — macOS/PDF) → dựng sẵn (NFC)**, **TCVN3 (ABC / `.VnTime`) ↔ Unicode**, **VNI-Windows ↔ Unicode**, **VIQR → Unicode**.
  - Chuyển đổi trực tiếp file **`.txt` / `.rtf`** sang Unicode (tự giữ nguyên định dạng RTF, xử lý `\ucN`, mã CP1252 `0x80..0x9F` và tự đổi tên font `.Vn*`/`VNI-*` trong `\fonttbl` sang `Times New Roman`/`Arial`/`Courier New`).
  - Tiện ích xử lý văn bản: bỏ dấu tiếng Việt, sửa lỗi CapsLock (đảo HOA/thường), Viết Hoa Đầu Từ, IN HOA, chữ thường.
- **Giao diện hiện đại & Khay hệ thống trực quan:**
  - Icon khay hệ thống **V đỏ / E xanh** đồng bộ 1-1 với trạng thái `VIE` / `ENG` của Windows; nhấp chuột trái hoặc phải để chuyển nhanh `V ↔ E` êm không chớp bảng chuyển ngôn ngữ của Windows. Chạy lại `UltiKey.exe` từ Start Menu / Desktop khi cần mở bảng điều khiển.
  - **TSF Doctor** kiểm tra sức khỏe 6 hạng mục (DLL x64, DLL x86 WoW64, COM CLSID x64/x86, cấu hình, nhật ký lỗi) và nút **Kiểm tra cập nhật** từ GitHub Releases.

---

## Phím tắt mặc định

| Phím tắt | Chức năng |
| --- | --- |
| `Win + Space` | Chuyển đổi ngôn ngữ Windows nguyên sinh (`ENG` ↔ `VIE — UltiKey`) |
| `Alt + Z` *(tùy chỉnh)* | Bật/tắt `V ↔ E` hai chiều đồng bộ trực tiếp với `VIE ↔ ENG` của Windows (đổi được sang `Ctrl+Alt+Z`, `Ctrl+Shift+Z` hoặc Tắt) |
| `Esc` *(khi từ có dấu)* | Hoàn tác từ đang gõ về đúng chuỗi phím ASCII gốc |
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
2. Double-click **`UltiKeySetup.exe`** để cài đặt hoặc nâng cấp (hỗ trợ thay thế nóng DLL đang được ứng dụng giữ mà không cần khởi động lại máy, tự đăng ký cả nhánh 64-bit & 32-bit WoW64, tích hợp Windows **Settings → Installed Apps** và tự mở `UltiKey.exe` dưới quyền user thường).
3. Nhấn **`Win + Space`** để chọn **`VIE — UltiKey (Telex/VNI)`**.

### Cài đặt / Gỡ cài đặt im lặng (CLI)
```powershell
.\UltiKeySetup.exe /install
.\UltiKeySetup.exe /uninstall
```

> **Lưu ý về chữ ký số:** Bản build tự biên dịch chưa có chứng thư thương mại (EV Code Signing) nên Windows SmartScreen có thể hiển thị cảnh báo lần đầu. Bạn có thể kiểm tra mã băm SHA-256 trong `SHA256SUMS.txt` / `UltiKeySetup.exe.sha256` hoặc tự build từ mã nguồn.

---

## Cấu hình qua dòng lệnh (`ultikey-ctl`)

File cấu hình dùng chung nằm tại `C:\ProgramData\UltiKey\config.json`, bộ nhớ V/E theo app và log nằm tại `C:\ProgramData\UltiKey\logs\`.

```powershell
ultikey-ctl status                                   # Xem cấu hình hiện tại
ultikey-ctl doctor                                   # Kiểm tra sức khỏe hệ thống TSF (6 hạng mục)
ultikey-ctl method <telex|simple|vni>                # Đổi kiểu gõ
ultikey-ctl tone <modern|classic>                    # Đổi quy tắc bỏ dấu (hoà / hòa)
ultikey-ctl quicktelex <on|off>                      # Bật/tắt Quick Telex
ultikey-ctl apphotkey <altz|ctrlaltz|ctrlshiftz|off> # Đổi phím tắt V/E theo App
ultikey-ctl esc <on|off>                             # Bật/tắt phím Esc hoàn tác từ gốc
ultikey-ctl hotkeys <on|off>                         # Bật/tắt phím tắt toàn cục Ctrl+Shift+F6..F9
ultikey-ctl toggle                                   # Bật/tắt bộ gõ mặc định

ultikey-ctl macro list                               # Liệt kê bảng gõ tắt
ultikey-ctl macro add <key> <value>                  # Thêm gõ tắt (hỗ trợ \n, {clip}, {cursor}, {date}...)
ultikey-ctl macro rm <key>                           # Xóa gõ tắt
ultikey-ctl macro <on|off>                           # Bật/tắt gõ tắt
ultikey-ctl macro punct <on|off>                     # Bật/tắt bung gõ tắt bằng dấu câu
ultikey-ctl macro test <key>                         # Thử bung 1 macro
ultikey-ctl macro test-all                           # Kiểm tra bung toàn bộ macro

ultikey-ctl app list                                 # Xem danh sách app tự chuyển tiếng Anh
ultikey-ctl app add <exe>                            # Thêm app (vd: Code.exe)
ultikey-ctl app rm <exe>                             # Gỡ app
ultikey-ctl app memory <list|clear>                  # Xem / xóa bộ nhớ V/E đã học theo app

ultikey-ctl debug <on|off>                           # Bật/tắt Debug Log chi tiết
ultikey-ctl logs [N]                                 # Xem N dòng cuối trong ultikey.log
ultikey-ctl open                                     # Mở config.json bằng Notepad
```

---

## Kiến trúc mã nguồn

```text
UltiKey/
├── crates/
│   ├── ultikey-core/   # Lõi Telex/SimpleTelex/VNI zero-allocation, phonotactics, từ điển >5.060 từ,
│   │                   # Macro v2, bộ chuyển mã (NFD/TCVN3/VNI/VIQR/RTF), per-app memory, TSF doctor
│   ├── ultikey-tsf/    # COM DLL thuần Windows TSF (x64 + x86 WoW64), Surrounding Text re-edit,
│   │                   # Preserved Key theo app, KBDVNTC shield, Esc restore, {cursor} SendInput
│   ├── ultikey-gui/    # Control Panel Light-theme (eframe), Tray icon V/E động, Windows 11 Flyout,
│   │                   # Global hotkeys, File converter, GitHub Releases update checker
│   ├── ultikey-ctl/    # CLI cấu hình & chẩn đoán không cần daemon
│   └── ultikey-setup/  # Trình cài đặt UAC 1 file (UltiKeySetup.exe) nhúng sẵn x64 + x86 + ARP Uninstall
├── scripts/
│   ├── build-setup.ps1 # Build release x64 + x86 và đóng gói UltiKeySetup.exe + SHA-256
│   ├── install.ps1     # Script cài nhanh cho nhà phát triển
│   ├── uninstall.ps1   # Script gỡ đăng ký TSF COM DLL (x64 + x86)
│   └── sign-local.ps1  # Ký số Authenticode (PFX hoặc self-signed cục bộ)
├── packaging/winget/   # Manifest mẫu cho Windows Package Manager (winget)
└── .github/workflows/  # CI Triple-Arch (x64 + x86 + ARM64): Clippy, Test, Build & Release
```

---

## Build từ mã nguồn & Kiểm thử

### Công cụ cần cài
- [Rust (rustup)](https://rustup.rs/) bản stable với 2 target Windows MSVC:
  ```powershell
  rustup target add x86_64-pc-windows-msvc i686-pc-windows-msvc
  ```
- Visual Studio Build Tools (C++ workload + Windows 10/11 SDK có `rc.exe`).

### Kiểm tra Lint & Chạy toàn bộ Test
```powershell
# Kiểm tra Clippy sạch cảnh báo cho x64, x86 WoW64 và ultikey-setup
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p ultikey-tsf --target i686-pc-windows-msvc -- -D warnings
cargo clippy --manifest-path crates/ultikey-setup/Cargo.toml --all-targets -- -D warnings

# Chạy toàn bộ 79 bài test x64 (gồm stress/fuzz >1,6 triệu phím, benchmark tốc độ,
# kiểm tra 144 nguyên âm Unicode và 134 ký tự chuyển mã TCVN3/VNI/VIQR/NFD) + 8 test x86 TSF
cargo test --release --workspace -- --nocapture
```

### Đóng gói `UltiKeySetup.exe`
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-setup.ps1
```
Lệnh trên sẽ biên dịch các bản release `x64` + `x86 WoW64`, nhúng vào `crates/ultikey-setup/payload/` và xuất `UltiKeySetup.exe` cùng mã băm `UltiKeySetup.exe.sha256` tại thư mục gốc.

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
   Hoặc mở tab **Công cụ & Sao lưu → Kiểm tra sức khỏe Windows TSF** trong `UltiKey.exe`.
2. **Bật nhật ký chi tiết khi báo lỗi (Issue):**
   ```powershell
   ultikey-ctl debug on
   # Thực hiện lại thao tác gây lỗi, sau đó trích xuất log:
   ultikey-ctl logs 80
   ```
   Nhật ký xoay vòng tự động (tối đa 1 MB) tại `C:\ProgramData\UltiKey\logs\ultikey.log` (lỗi nghiêm trọng/crash luôn tự ghi kể cả khi tắt Debug Log).
3. **Ứng dụng cũ chưa nhận bản DLL mới sau khi cập nhật:**
   Đóng và mở lại ứng dụng đó (hoặc đăng xuất/đăng nhập lại Windows) để Windows nạp `ultikey_tsf.dll` mới thay cho bản `.old.*.dll` đang được giữ trong RAM.

---

## Quyền riêng tư & An toàn

- **100% ngoại tuyến (Offline):** Bộ gõ (`ultikey_tsf.dll`) không mở kết nối mạng và không gửi dữ liệu gõ phím ra ngoài.
- **Không lưu nội dung gõ phím:** Ngay cả khi bật Debug Log, nhật ký chỉ ghi sự kiện vòng đời TSF, tải cấu hình và thông báo lỗi — không ghi chuỗi văn bản người dùng gõ.
- **Kết nối mạng duy nhất (tùy chọn):** Chỉ thực hiện yêu cầu HTTPS tới `api.github.com` khi người dùng chủ động bấm nút **Kiểm tra cập nhật** trong giao diện `UltiKey.exe`.

---

## Đóng góp & Giấy phép

Mọi báo lỗi (Bug Report), đề xuất tính năng (Feature Request) và Pull Request đều được hoan nghênh. Khi báo lỗi gõ phím, vui lòng đính kèm:
- Tên ứng dụng đang gõ (ví dụ: Chrome, Word, Zalo, VS Code...)
- Kiểu gõ đang bật (`Telex` / `Simple Telex` / `VNI`) và chuỗi phím đã nhấn
- Kết quả thực tế so với kết quả mong muốn (kèm đầu ra `ultikey-ctl doctor` nếu liên quan TSF)

Dự án được phát hành theo giấy phép [MIT](LICENSE).
