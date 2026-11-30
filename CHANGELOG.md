# Changelog

## v0.2.0 (2026-11-30)

### Core Engine (`ultikey-core`)
- Zero-allocation `ParsedParts` stack parser & O(1) `decompose_vowel` lookup (~150 ns/key, >6.5M keys/sec).
- Full **Telex**, **Simple Telex** (keeps standalone `w` and `[`/`]` literal), and **VNI** with free-order diacritics (`dduocjw`, `duoc975`, `truongfw`, `ruoujw`, `benhje`, `khuechse`), `oă`, `uơ`/`ươ` open-vs-closed rule, `ưu`, `oeo` triphthong, Modern & Classic tone placement, and clean `z`/`0` tone clearing on stop codas (`c/ch/p/t`).
- Optional **Quick Telex** (`cc→ch`, `gg→gi`, `kk→kh`, `nn→ng`, `qq→qu`, `pp→ph`, `tt→th`) and **Bracket Shortcuts** (`[`→`ư`, `]`→`ơ`, `{`→`Ư`, `}`→`Ơ`).
- >5,060-word binary-searched zero-allocation English/Dev dictionary + collision-free `-s/-es/-ed/-ing` stemmer + strict stop-coda phonotactics + user custom ignore whitelist + `Esc` raw ASCII restore (`restore_raw`).
- Cross-delimiter Code/URL/Path/Email context shield (`_`, `\`, `/`, `.`, `::`, `@`, `0x`).
- **Auto Per-App V/E Memory** (`app_memory.rs`, `C:\ProgramData\UltiKey\logs\app_states.json` shared across Win32, Electron, Admin, and AppContainer/UWP hosts).
- **Macro v2:** symbol prefixes (`;`, `/`, `@`, `#`, `!`, `:`), case-preserving expansion (`;VN` → `VIỆT NAM`, URL-safe `{clip}`), local-time templates (`{date}`, `{iso_date}`, `{time}`, `{time_sec}`, `{datetime}`, `{year}`, `{month}`, `{day}`, `{user}`, `{clip}`, `{cursor}`, `\n`, `\t`), and idempotent UniKey/EVKey `ukmacro.txt` import/export.
- **Bidirectional Vietnamese Converter:** Unicode **NFD → NFC** (any combining order), **TCVN3 ↔ Unicode**, **VNI-Windows ↔ Unicode**, **VIQR → Unicode**, **RTF-preserving Unicode converter** (`\fonttbl` legacy font replacement, `\ucN` group tracking, CP1252 `0x80..=0x9F`), diacritic stripper, Title Case & CapsLock inverter.
- 6-point live Windows TSF Health Doctor (`ultikey-ctl doctor` & GUI).

### Windows TSF (`ultikey-tsf`)
- Pure zero-daemon COM TSF server with Dual-Arch **x64 + x86 WoW64** registration and native **`VIE`** `Win + Space` indicator.
- Pure US-QWERTY key decoding shielding `KBDVNTC.DLL` remapped keys (`0..9`, `-`, `=`, `[`, `]`).
- Atomic punctuation/Enter/Tab commit, native TSF Surrounding Text committed-word re-editing (with code/URL/path/digit connector guard), `Esc` raw restore, `{cursor}` caret placement (`SendInput` Shift-safe `VK_LEFT`), and multi-line `Shift+Enter` macro dispatch.
- Configurable per-app V/E toggle hotkey (`Alt+Z`, `Ctrl+Alt+Z`, `Ctrl+Shift+Z`, Disabled) via `ITfKeystrokeMgr::PreserveKey` + direct `TestKeyDown`/`KeyDown` fallback with 200 ms debounce and async live V/E tray notification.

### Control Panel GUI & Installer (`ultikey-gui`, `ultikey-setup`)
- Modern Light-theme Control Panel with custom frameless pure-white title bar, 100% vector icons, classic red **`V`** / blue **`E`** System Tray icon synced 1-to-1 with Windows **`VIE` / `ENG`**, and Global Hotkeys (`Ctrl+Shift+F6..F9`).
- Silent zero-flash tray language switching: auto-configures Windows `HKCU\Keyboard Layout\Toggle` (`Left Alt + Shift` scan-code chord, preserving existing `"1"`/`"2"` preference via `SendMessageTimeoutW`), cloaks `Shell_InputSwitchTopLevelWindow` during synthetic switches, and restores original window state automatically.
- Direct 1-click toggle UX on tray icon (left, right, and rapid double-click toggle `V ↔ E` without opening menus; relaunching `UltiKey.exe` brings Settings to foreground via `AllowSetForegroundWindow`).
- Bidirectional `Alt+Z` (`Ctrl+Alt+Z` / `Ctrl+Shift+Z`) toggle synced with Windows `VIE ↔ ENG` in both directions via a self-healing `WH_KEYBOARD_LL` hook in `UltiKey.exe`.
- Native Windows `GetOpenFileNameW`/`GetSaveFileNameW` dialogs for JSON backup/import, UniKey macro import/export (UTF-8 / UTF-8 BOM / UTF-16 LE/BE / CP1252), and direct `.txt`/`.rtf` file conversion.
- Zero-dependency WinHTTP GitHub Releases update checker with path-segment validation.
- Single-file UAC `UltiKeySetup.exe` with locked-DLL hot-swap, unelevated `UltiKey.exe` launch on `winsta0\default` via Explorer token (`CreateProcessWithTokenW`), Windows Settings Installed Apps (ARP) registration, Explorer icon cache flush (`SHChangeNotify`), SHA-256 output, Authenticode signer script, and Triple-Arch GitHub Actions CI (`x64` + `x86` + `ARM64`).
