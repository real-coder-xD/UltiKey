# Changelog

## v0.2.1 (2026-12-26)

### Kiến trúc độc lập (Standalone Hook Engine)
- Chuyển hoàn toàn sang bộ gõ độc lập tích hợp trong `UltiKey.exe` (`hook_engine.rs`) và gỡ bỏ vĩnh viễn crate `ultikey-tsf` (không cần đăng ký Windows TSF COM DLL, không còn lệ thuộc bộ chuyển ngôn ngữ `ENG/VIE` của Windows).
- Đồng bộ trạng thái V/E tức thì khi đổi cửa sổ bằng chuột hoặc `Alt + Tab` qua `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` có bộ lọc bỏ qua khay hệ thống/overlay.
- Bảo vệ `WH_KEYBOARD_LL` khỏi hết hạn `LowLevelHooksTimeout` bằng `SendMessageTimeoutW(35ms)` và `try_borrow_mut()`, kèm `TrackedModifiers` + cờ kernel `LLKHF_ALTDOWN` và `RegisterHotKey` dự phòng cho tổ hợp nhanh `Ctrl + Alt + S`.

### Tính năng gõ & Tương thích ứng dụng
- Thêm đầy đủ tùy chọn nâng cao trong tab **Tổng quan**: **Sửa gợi ý trình duyệt/Excel** (`fix_autocomplete`), **Tự viết hoa đầu câu** (`auto_capitalize_sentence`), **Cho phép phụ âm `f, j, w, z`** (`allow_fjzw_consonants`, hỗ trợ bỏ dấu Telex đầy đủ `wwas` → `wá`), **Tự tắt khi khác bàn phím US** (`disable_on_non_us_layout`), **Ô nổi `V / E` (OSD)** (`osd.rs`), **Chạy quyền Admin lúc đăng nhập** (Task Scheduler `/RL HIGHEST`).
- Mở rộng phím tắt chuyển `V ↔ E`: `Win + Space`, `Ctrl + Shift`, `Alt + Z`, `Ctrl + Alt + Z`, `Ctrl + Shift + Z` hoặc Tắt (chỉ chặn `Win + Space` khi người dùng thực sự chọn `Win + Space`).
- Tối ưu chế độ đổi tên File Explorer (giữ dấu gạch dưới, phần mở rộng, `@`, ngoặc vuông) và chống kẹt phím `Shift` khi di chuyển con trỏ `{cursor}` hoặc dán macro.
- Bảo vệ dữ liệu Clipboard khi bật **Dán nhanh macro qua Clipboard**: tự động lùi về `SendInput` nếu Clipboard đang chứa ảnh (`CF_DIB`), file (`CF_HDROP`) hoặc định dạng không phải văn bản.

### Chụp màn hình & Giao diện đồng bộ (`#656FAA`)
- Thêm công cụ **Chụp màn hình nhanh (`Ctrl + Alt + S`)** (`snip.rs`) với giao diện kính mờ sáng `#656FAA`, hỗ trợ Vùng chọn / Cửa sổ / Toàn màn hình, sao chép `CF_DIB` vào Clipboard và lưu PNG tùy chọn.
- Cập nhật biểu tượng ứng dụng từ `assets/icon.png` (area-downsampled sắc nét theo DPI), icon khay hệ thống `V` đỏ / `E` xanh tím (`#656FAA`) nền trong suốt, và đồng bộ toàn bộ giao diện Control Panel + **Tray Flyout** theo bảng màu sáng `#656FAA`.
- Bổ sung bộ icon vector cho tiêu đề trang, tiêu đề thẻ, nút hành động; căn thẳng cột danh sách Macro và bảng tiến trình App thông minh (kèm cột **Phân loại** & **Ứng dụng**); đưa thanh cuộn `ScrollArea` sát mép phải cửa sổ.
- Thêm ảnh giới thiệu GitHub (`assets/banner.png`) và mở rộng bộ kiểm thử lên **202 bài test** (gồm `special_cases_100_tests.rs` và `vietnamese_1000_words_audit.rs`).

---

## v0.2.0 (2026-11-30)

### Core Engine (`ultikey-core`)
- Zero-allocation `ParsedParts` stack parser & O(1) `decompose_vowel` lookup (~150 ns/key, >6.5M keys/sec).
- Full **Telex**, **Simple Telex** (keeps standalone `w` and `[`/`]` literal), and **VNI** with free-order diacritics (`dduocjw`, `duoc975`, `truongfw`, `ruoujw`, `benhje`, `khuechse`), `oă`, `uơ`/`ươ` open-vs-closed rule, `ưu`, `oeo` triphthong, Modern & Classic tone placement, and clean `z`/`0` tone clearing on stop codas (`c/ch/p/t`).
- Optional **Quick Telex** (`cc→ch`, `gg→gi`, `kk→kh`, `nn→ng`, `qq→qu`, `pp→ph`, `tt→th`) and **Bracket Shortcuts** (`[`→`ư`, `]`→`ơ`, `{`→`Ư`, `}`→`Ơ`).
- >5,060-word binary-searched zero-allocation English/Dev dictionary + collision-free `-s/-es/-ed/-ing` stemmer + strict stop-coda phonotactics + user custom ignore whitelist + `Esc` raw ASCII restore (`restore_raw`).
- Cross-delimiter Code/URL/Path/Email context shield (`_`, `\`, `/`, `.`, `::`, `@`, `0x`).
- **Auto Per-App V/E Memory** (`app_memory.rs`, `C:\ProgramData\UltiKey\logs\app_states.json`).
- **Macro v2:** symbol prefixes (`;`, `/`, `@`, `#`, `!`, `:`), case-preserving expansion (`;VN` → `VIỆT NAM`, URL-safe `{clip}`), local-time templates (`{date}`, `{iso_date}`, `{time}`, `{time_sec}`, `{datetime}`, `{year}`, `{month}`, `{day}`, `{user}`, `{clip}`, `{cursor}`, `\n`, `\t`), and idempotent UniKey/EVKey `.txt` import/export.
- **Bidirectional Vietnamese Converter:** Unicode **NFD → NFC**, **TCVN3 ↔ Unicode**, **VNI-Windows ↔ Unicode**, **VIQR → Unicode**, **RTF-preserving Unicode converter**, diacritic stripper, Title Case & CapsLock inverter.
- Control Panel Light-theme (`ultikey-gui`), CLI (`ultikey-ctl`), single-file UAC installer (`UltiKeySetup.exe`), and GitHub Releases update checker.
