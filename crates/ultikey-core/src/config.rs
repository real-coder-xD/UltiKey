// Rust | crates/ultikey-core/src/config.rs | pure Rust | Shared persistent configuration for UltiKey TSF & CLI

use crate::{EngineConfig, InputMethod, ToneStyle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// System-wide readable path (granted ALL APPLICATION PACKAGES read access by install.ps1)
/// so UWP / Edge / Notepad / Win32 apps all read the exact same config with zero daemon.
pub const DEFAULT_CONFIG_PATH: &str = r"C:\ProgramData\UltiKey\config.json";

fn default_true() -> bool {
    true
}

/// Configurable TSF Preserved Key for quick per-app Vietnamese/English toggling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppToggleHotkey {
    WinSpace,
    CtrlShift,
    #[default]
    AltZ,
    CtrlAltZ,
    CtrlShiftZ,
    Disabled,
}

impl AppToggleHotkey {
    pub fn label(self) -> &'static str {
        match self {
            AppToggleHotkey::WinSpace => "Win + Space",
            AppToggleHotkey::CtrlShift => "Ctrl + Shift",
            AppToggleHotkey::AltZ => "Alt + Z",
            AppToggleHotkey::CtrlAltZ => "Ctrl + Alt + Z",
            AppToggleHotkey::CtrlShiftZ => "Ctrl + Shift + Z",
            AppToggleHotkey::Disabled => "Tắt",
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MacroContext<'a> {
    pub clipboard: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub method: InputMethod,
    pub tone_style: ToneStyle,
    pub enabled: bool,
    pub auto_restore_english: bool,
    pub english_dict_override: bool,
    pub smart_app_switch: bool,
    /// Quick Telex consonant shortcuts (`cc->ch`, `gg->gi`, `kk->kh`, `nn->ng`, `qq->qu`, `pp->ph`, `tt->th`).
    #[serde(default)]
    pub quick_telex: bool,
    /// Extended Telex bracket shortcuts (`[` -> `ư`, `]` -> `ơ`, `{` -> `Ư`, `}` -> `Ơ`).
    #[serde(default)]
    pub bracket_shortcuts: bool,
    /// Master switch for macro text expansion.
    #[serde(default = "default_true")]
    pub macros_enabled: bool,
    /// When true, macros also expand on punctuation boundaries (`.`, `,`, `:`, `!`, `?`).
    /// When false, macros expand only on Space / Enter / Tab.
    #[serde(default = "default_true")]
    pub macro_on_punctuation: bool,
    /// When true, macros still expand even when Vietnamese typing is toggled OFF (English `E` mode).
    #[serde(default)]
    pub macros_in_english: bool,
    /// When true, long or multi-line macros are pasted atomically via Clipboard (`Ctrl+V` + restore)
    /// for instant speed instead of slow per-character key injection.
    #[serde(default = "default_true")]
    pub macro_paste_clipboard: bool,
    /// When true, fixes browser omnibox (Chrome/Edge/Firefox) and Excel inline autocomplete
    /// highlight collisions before sending Backspaces during diacritic replacement.
    #[serde(default = "default_true")]
    pub fix_autocomplete: bool,
    /// When true, automatically capitalizes the first letter after `Enter` or `.`, `!`, `?` + space.
    #[serde(default)]
    pub auto_capitalize_sentence: bool,
    /// When true, allows `f`, `j`, `w`, `z` as valid initial consonants in Vietnamese spell-check.
    #[serde(default)]
    pub allow_fjzw_consonants: bool,
    /// When true, automatically bypasses Vietnamese typing whenever the focused window's active
    /// Windows keyboard layout is neither US English (`0x0409`) nor Vietnamese (`0x042A`).
    #[serde(default)]
    pub disable_on_non_us_layout: bool,
    /// When true, displays a brief click-through floating `V / E` badge when toggling language.
    #[serde(default = "default_true")]
    pub show_ve_osd: bool,
    /// When true, registers an elevated Windows Task Scheduler logon entry (`/RL HIGHEST`) so
    /// UltiKey can type Vietnamese inside Administrator windows without UAC prompts.
    #[serde(default)]
    pub run_as_admin: bool,
    /// When true, `UltiKey.exe` registers global hotkeys (`Ctrl+Shift+F6..F9`) for quick clipboard conversion and Telex/VNI toggle.
    #[serde(default = "default_true")]
    pub global_hotkeys: bool,
    /// When true, each application automatically remembers its last Vietnamese/English state toggled via `app_toggle_hotkey`.
    #[serde(default = "default_true")]
    pub remember_app_state: bool,
    /// Configurable TSF preserved key for toggling Vietnamese/English inside the active app.
    #[serde(default)]
    pub app_toggle_hotkey: AppToggleHotkey,
    /// When true, pressing `Esc` during a transformed Vietnamese composition restores the exact raw ASCII keystrokes.
    #[serde(default = "default_true")]
    pub esc_restore_raw: bool,
    /// When true, keeps an active TSF composition (underlined word) while typing a syllable.
    /// When false, commits each keystroke atomically via minimal UTF-16 diff replacement (zero underline).
    #[serde(default = "default_true")]
    pub composition_underline: bool,
    /// Optional GitHub `owner/repo` slug for checking Releases updates in GUI (e.g. `"myuser/UltiKey"`).
    #[serde(default)]
    pub update_repo: String,
    /// User-defined whitelist words that UltiKey will never apply Vietnamese diacritics to
    /// (e.g., project names, handles, brands).
    #[serde(default)]
    pub custom_ignore_words: Vec<String>,
    /// When true, logs verbose debug traces (Activate/Deactivate, edit ops, config reloads) in addition to errors/panics.
    #[serde(default)]
    pub debug_log: bool,
    /// Lowercase executable names where UltiKey defaults to English passthrough automatically.
    pub english_apps: Vec<String>,
    /// Optional per-application input method override (e.g., `"notepad.exe" -> InputMethod::Vni`).
    #[serde(default)]
    pub app_methods: BTreeMap<String, InputMethod>,
    /// Text expansion macros (e.g., `";vn" -> "Việt Nam"`, `";sig" -> "Trân trọng,\n{user}"`).
    pub macros: BTreeMap<String, String>,
}

/// Curated everyday single-line Vietnamese & productivity Macro v2 presets (prefixed with `;` to
/// prevent accidental triggers and guaranteed to work atomically across every Win32/Web/Electron input).
pub const RECOMMENDED_MACROS: &[(&str, &str)] = &[
    (";vn", "Việt Nam"),
    (";tv", "tiếng Việt"),
    (";uk", "UltiKey"),
    (";hn", "Hà Nội"),
    (";hcm", "TP. Hồ Chí Minh"),
    (";chxh", "Cộng hòa xã hội chủ nghĩa Việt Nam"),
    (";dltdhp", "Độc lập - Tự do - Hạnh phúc"),
    (";tks", "Cảm ơn bạn rất nhiều!"),
    (";xinloi", "Xin lỗi vì sự bất tiện này."),
    (";okela", "Đã nhận thông tin, cảm ơn bạn!"),
    (";date", "{date}"),
    (";iso", "{iso_date}"),
    (";time", "{time}"),
    (";now", "{datetime}"),
    (";todo", "- [ ] ({date})"),
];

impl Default for AppConfig {
    fn default() -> Self {
        let mut macros = BTreeMap::new();
        for &(k, v) in RECOMMENDED_MACROS {
            macros.insert(k.to_string(), v.to_string());
        }

        Self {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            enabled: true,
            auto_restore_english: true,
            english_dict_override: true,
            smart_app_switch: true,
            quick_telex: false,
            bracket_shortcuts: false,
            macros_enabled: true,
            macro_on_punctuation: true,
            macros_in_english: false,
            macro_paste_clipboard: true,
            fix_autocomplete: true,
            auto_capitalize_sentence: false,
            allow_fjzw_consonants: false,
            disable_on_non_us_layout: false,
            show_ve_osd: true,
            run_as_admin: false,
            global_hotkeys: true,
            remember_app_state: true,
            app_toggle_hotkey: AppToggleHotkey::AltZ,
            esc_restore_raw: true,
            composition_underline: true,
            update_repo: String::new(),
            custom_ignore_words: Vec::new(),
            debug_log: false,
            english_apps: vec![
                "windowsterminal.exe".to_string(),
                "powershell.exe".to_string(),
                "pwsh.exe".to_string(),
                "cmd.exe".to_string(),
                "code.exe".to_string(),
                "cursor.exe".to_string(),
                "devenv.exe".to_string(),
                "idea64.exe".to_string(),
                "rider64.exe".to_string(),
                "wezterm-gui.exe".to_string(),
                "alacritty.exe".to_string(),
                "mintty.exe".to_string(),
            ],
            app_methods: BTreeMap::new(),
            macros,
        }
    }
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        PathBuf::from(DEFAULT_CONFIG_PATH)
    }

    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
            .unwrap_or_default()
    }

    pub fn load_strict(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str::<AppConfig>(&text).map_err(|e| e.to_string())
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        // Atomic write via sibling temp file + rename so concurrent TSF host processes polling
        // config.json every 100ms never observe a 0-byte truncated file mid-write.
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.json");
        let tmp_path = path.with_file_name(format!(".{file_name}.{pid}.{nanos}.tmp"));
        if fs::write(&tmp_path, &json).is_ok() {
            if fs::rename(&tmp_path, path).is_ok() {
                return Ok(());
            }
            let _ = fs::remove_file(&tmp_path);
        }
        fs::write(path, json)
    }

    pub fn to_engine_config(&self, host_exe_lower: Option<&str>) -> EngineConfig {
        let app_forces_english = self.smart_app_switch
            && host_exe_lower
                .map(|exe| self.english_apps.iter().any(|a| a.eq_ignore_ascii_case(exe)))
                .unwrap_or(false);

        let method = host_exe_lower
            .and_then(|exe| {
                self.app_methods
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(exe))
                    .map(|(_, &m)| m)
            })
            .unwrap_or(self.method);

        EngineConfig {
            method,
            tone_style: self.tone_style,
            auto_restore_english: self.auto_restore_english,
            english_dict_override: self.english_dict_override,
            quick_telex: self.quick_telex,
            bracket_shortcuts: self.bracket_shortcuts,
            allow_fjzw_consonants: self.allow_fjzw_consonants,
            ignore_words: self.custom_ignore_words.clone(),
            enabled: self.enabled && !app_forces_english,
        }
    }

    /// Insert missing curated everyday macros without overwriting user-customized keys.
    /// Returns the number of newly added entries.
    pub fn add_recommended_macros(&mut self) -> usize {
        let mut added = 0usize;
        for &(k, v) in RECOMMENDED_MACROS {
            if !self.macros.contains_key(k) {
                self.macros.insert(k.to_string(), v.to_string());
                added += 1;
            }
        }
        added
    }

    /// Returns true if `ch` is a supported symbol prefix (`;`, `/`, `@`, `#`, `!`, `:`) used by at least one macro.
    pub fn has_macro_prefix(&self, ch: char) -> bool {
        self.macros_enabled
            && matches!(ch, ';' | '/' | '@' | '#' | '!' | ':')
            && self.macros.keys().any(|k| k.starts_with(ch))
    }

    /// Returns true if expanding `word` will produce multi-line output (`\n`).
    pub fn macro_is_multiline(&self, word: &str) -> bool {
        self.find_macro_template(word)
            .map(|(tpl, _)| {
                let expanded = expand_escape_sequences(tpl);
                expanded.contains('\n') || expanded.contains('\r')
            })
            .unwrap_or(false)
    }

    /// Returns true if the macro template for `word` places the caret via `{cursor}`.
    pub fn macro_has_cursor(&self, word: &str) -> bool {
        self.find_macro_template(word)
            .map(|(tpl, _)| tpl.contains("{cursor}"))
            .unwrap_or(false)
    }

    fn find_macro_template(&self, word: &str) -> Option<(&str, CaseMatch)> {
        if !self.macros_enabled || word.is_empty() {
            return None;
        }
        if let Some(exact) = self.macros.get(word) {
            return Some((exact.as_str(), CaseMatch::Exact));
        }
        let lower = word.to_lowercase();
        let found = self
            .macros
            .iter()
            .find(|(k, _)| k.to_lowercase() == lower)
            .map(|(_, v)| v.as_str())?;
        let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
        let mode = if !letters.is_empty() && letters.iter().all(|c| c.is_uppercase()) {
            CaseMatch::AllUpper
        } else if letters.first().map(|c| c.is_uppercase()).unwrap_or(false) {
            CaseMatch::FirstUpper
        } else {
            CaseMatch::Exact
        };
        Some((found, mode))
    }

    /// Returns true if expanding `word` requires reading the system clipboard (`{clip}`).
    pub fn macro_uses_clipboard(&self, word: &str) -> bool {
        self.find_macro_template(word)
            .map(|(tpl, _)| tpl.contains("{clip}"))
            .unwrap_or(false)
    }

    /// Look up macro expansion with smart case preservation (`;VN` -> `VIỆT NAM`, `;Vn` -> `Việt Nam`)
    /// and dynamic template variables (`{date}`, `{iso_date}`, `{time}`, `{time_sec}`, `{datetime}`,
    /// `{year}`, `{month}`, `{day}`, `{user}`, `{clip}`, `\n`, `\t`).
    pub fn expand_macro(&self, word: &str) -> Option<String> {
        self.expand_macro_with_context(word, &MacroContext::default())
    }

    /// Expand a macro with runtime context such as clipboard text (`{clip}`).
    pub fn expand_macro_with_context(&self, word: &str, ctx: &MacroContext<'_>) -> Option<String> {
        let (clean, _) = self.expand_macro_with_cursor(word, ctx)?;
        Some(clean)
    }

    /// Expand a macro with runtime context and extract `(clean_text, left_arrow_steps)` for `{cursor}`
    /// safely BEFORE `{clip}` substitution so literal `"{cursor}"` inside clipboard text is never stripped.
    pub fn expand_macro_with_cursor(
        &self,
        word: &str,
        ctx: &MacroContext<'_>,
    ) -> Option<(String, usize)> {
        const CURSOR_SENTINEL: &str = "\u{FDD0}";
        let (template, matched_case_mode) = self.find_macro_template(word)?;
        let has_cursor = template.contains("{cursor}");
        let tpl_marked = if has_cursor {
            template.replace("{cursor}", CURSOR_SENTINEL)
        } else {
            template.to_string()
        };
        let expanded = expand_macro_templates_with_context(&tpl_marked, ctx);
        let cased = match matched_case_mode {
            CaseMatch::Exact => expanded,
            CaseMatch::AllUpper => {
                // Never mangle pasted URLs/identifiers inside `{clip}` when trigger was uppercase
                if template.contains("{clip}") {
                    expanded
                } else {
                    expanded.to_uppercase()
                }
            }
            CaseMatch::FirstUpper => {
                if template.trim_start().starts_with("{clip}")
                    || template.trim_start().starts_with("{cursor}")
                {
                    expanded
                } else {
                    let mut chars = expanded.chars();
                    match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => expanded,
                    }
                }
            }
        };
        if has_cursor {
            Some(split_marker(&cased, CURSOR_SENTINEL))
        } else {
            Some((cased, 0))
        }
    }

    /// Import UniKey / EVKey macro file text (`key:value` per line, ignoring UniKey header lines).
    /// Supports Macro v2 symbol prefixes including `:key:value` and `#key:value`.
    /// Returns the number of macro entries imported.
    pub fn import_unikey_macro_text(&mut self, content: &str) -> usize {
        let mut count = 0usize;
        for raw_line in content.lines() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty()
                || line.starts_with(";DO NOT DELETE")
                || line.starts_with("//")
                || (line.starts_with('#') && (line.starts_with("# ") || !line.contains(':')))
            {
                continue;
            }
            // If the macro key itself starts with `:` (e.g. `:date:{date}`), split at the next `:`
            // instead of byte 0 so colon-prefixed Macro v2 entries roundtrip cleanly.
            let split_idx = if let Some(rest) = line.strip_prefix(':') {
                rest.find(':').map(|i| i + 1)
            } else {
                line.find(':')
            };
            if let Some(idx) = split_idx {
                let key = line[..idx].trim();
                let val = line[idx + 1..].trim();
                if !key.is_empty() && !val.is_empty() {
                    self.macros.insert(key.to_string(), val.to_string());
                    count += 1;
                }
            }
        }
        count
    }

    /// Export macros to UniKey-compatible `key:value` text (canonicalizing templates before escaping
    /// so repeated Export -> Import -> Export cycles are strictly idempotent without `\\n` explosion).
    pub fn export_unikey_macro_text(&self) -> String {
        let mut out = String::from(";DO NOT DELETE THIS LINE*** version=1 ***\n");
        for (k, v) in &self.macros {
            let canonical = expand_escape_sequences(v);
            let escaped = canonical
                .replace('\\', r"\\")
                .replace('\n', r"\n")
                .replace('\t', r"\t");
            out.push_str(k);
            out.push(':');
            out.push_str(&escaped);
            out.push('\n');
        }
        out
    }
}

fn split_marker(text: &str, marker: &str) -> (String, usize) {
    if let Some(pos) = text.find(marker) {
        let before = &text[..pos];
        let after = text[pos + marker.len()..].replace(marker, "");
        let steps_left = after.chars().count();
        let mut clean = String::with_capacity(before.len() + after.len());
        clean.push_str(before);
        clean.push_str(&after);
        (clean, steps_left)
    } else {
        (text.to_string(), 0)
    }
}

/// Split an expanded macro containing `{cursor}` into `(final_text_without_marker, left_arrow_steps)`.
/// `left_arrow_steps` is the number of Unicode characters after the first `{cursor}` marker so TSF
/// can move the caret right back to `{cursor}` via `VK_LEFT`.
pub fn split_macro_cursor(expanded: &str) -> (String, usize) {
    split_marker(expanded, "{cursor}")
}

/// Render a raw macro template for live preview in GUI/CLI using the real local clock and optional clipboard.
/// Protects `{cursor}` before `{clip}` substitution so literal `"{cursor}"` inside clipboard text stays verbatim.
pub fn preview_macro_template(template: &str, ctx: &MacroContext<'_>) -> String {
    const CURSOR_SENTINEL: &str = "\u{FDD0}";
    if template.contains("{cursor}") {
        let marked = template.replace("{cursor}", CURSOR_SENTINEL);
        expand_macro_templates_with_context(&marked, ctx).replace(CURSOR_SENTINEL, "|")
    } else {
        expand_macro_templates_with_context(template, ctx)
    }
}

#[derive(Clone, Copy)]
enum CaseMatch {
    Exact,
    AllUpper,
    FirstUpper,
}

fn expand_escape_sequences(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    if !normalized.contains('\\') {
        return normalized;
    }
    let mut out = String::with_capacity(normalized.len());
    let mut chars = normalized.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(windows)]
fn local_now_components() -> (i64, u32, u32, u32, u32, u32) {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin::default();
    unsafe {
        GetLocalTime(&mut st);
    }
    if st.year >= 1970 {
        return (
            st.year as i64,
            st.month as u32,
            st.day as u32,
            st.hour as u32,
            st.minute as u32,
            st.second as u32,
        );
    }
    utc_now_components()
}

#[cfg(not(windows))]
fn local_now_components() -> (i64, u32, u32, u32, u32, u32) {
    utc_now_components()
}

fn utc_now_components() -> (i64, u32, u32, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hh = (rem / 3600) as u32;
    let mm = ((rem % 3600) / 60) as u32;
    let ss = (rem % 60) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, hh, mm, ss)
}

fn sanitize_clipboard_snippet(clip: &str) -> String {
    clip.chars()
        .filter(|&c| c != '\0' && c != '\u{FDD0}')
        .take(4096)
        .collect::<String>()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn expand_macro_templates_with_context(template: &str, ctx: &MacroContext<'_>) -> String {
    let unescaped = expand_escape_sequences(template);
    if !unescaped.contains('{') {
        return unescaped;
    }

    let mut result = unescaped;
    if result.contains("{date}")
        || result.contains("{iso_date}")
        || result.contains("{time}")
        || result.contains("{time_sec}")
        || result.contains("{datetime}")
        || result.contains("{year}")
        || result.contains("{month}")
        || result.contains("{day}")
    {
        let (y, m, d, hh, mm, ss) = local_now_components();
        let date_vn = format!("{d:02}/{m:02}/{y:04}");
        let iso_date = format!("{y:04}-{m:02}-{d:02}");
        let time_hm = format!("{hh:02}:{mm:02}");
        let time_hms = format!("{hh:02}:{mm:02}:{ss:02}");
        let datetime_vn = format!("{date_vn} {time_hm}");
        let year_s = format!("{y:04}");
        let month_s = format!("{m:02}");
        let day_s = format!("{d:02}");

        result = result
            .replace("{datetime}", &datetime_vn)
            .replace("{iso_date}", &iso_date)
            .replace("{time_sec}", &time_hms)
            .replace("{date}", &date_vn)
            .replace("{time}", &time_hm)
            .replace("{year}", &year_s)
            .replace("{month}", &month_s)
            .replace("{day}", &day_s);
    }

    if result.contains("{user}") {
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_default();
        result = result.replace("{user}", &user);
    }

    if result.contains("{clip}") {
        let clip = ctx
            .clipboard
            .map(sanitize_clipboard_snippet)
            .unwrap_or_default();
        result = result.replace("{clip}", &clip);
    }

    result
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_case_templates_and_unikey_import() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.expand_macro(";vn").as_deref(), Some("Việt Nam"));
        assert_eq!(cfg.expand_macro(";VN").as_deref(), Some("VIỆT NAM"));
        assert_eq!(cfg.expand_macro(";Tv").as_deref(), Some("Tiếng Việt"));

        cfg.macros.insert(";dt".into(), "Hôm nay {date} lúc {time}".into());
        let dt = cfg.expand_macro(";dt").unwrap();
        assert!(dt.starts_with("Hôm nay ") && dt.contains('/') && dt.contains(':'));

        let uk = ";DO NOT DELETE THIS LINE*** version=1 ***\n\nhn:Hà Nội\nsg:Sài Gòn\n# comment\n";
        assert_eq!(cfg.import_unikey_macro_text(uk), 2);
        assert_eq!(cfg.expand_macro("hn").as_deref(), Some("Hà Nội"));
        assert_eq!(cfg.expand_macro("HN").as_deref(), Some("HÀ NỘI"));
        assert_eq!(cfg.expand_macro("sg").as_deref(), Some("Sài Gòn"));
    }

    #[test]
    fn macro_v2_multiline_clipboard_prefixes_and_toggles() {
        let mut cfg = AppConfig::default();
        cfg.macros
            .insert(";sig".into(), r"Trân trọng,\nNguyễn Văn A\t({year})".into());
        cfg.macros
            .insert("/link".into(), "Link: {clip}".into());

        assert!(cfg.has_macro_prefix(';'));
        assert!(cfg.has_macro_prefix('/'));
        assert!(!cfg.has_macro_prefix('@'));
        assert!(cfg.macro_uses_clipboard("/link"));
        assert!(!cfg.macro_uses_clipboard(";sig"));

        let sig = cfg.expand_macro(";sig").unwrap();
        assert!(sig.contains('\n') && sig.contains('\t'));
        assert!(sig.starts_with("Trân trọng,\nNguyễn Văn A\t("));

        let ctx = MacroContext {
            clipboard: Some("https://Example.com/Path"),
        };
        assert_eq!(
            cfg.expand_macro_with_context("/link", &ctx).as_deref(),
            Some("Link: https://Example.com/Path")
        );
        // Uppercase trigger must not corrupt URL case inside {clip}
        assert_eq!(
            cfg.expand_macro_with_context("/LINK", &ctx).as_deref(),
            Some("Link: https://Example.com/Path")
        );

        // Master switch turns off expansion and prefix interception
        cfg.macros_enabled = false;
        assert_eq!(cfg.expand_macro(";sig"), None);
        assert!(!cfg.has_macro_prefix(';'));

        // Export -> Import -> Export -> Import must be strictly idempotent (no `\\n` double-escaping)
        cfg.macros_enabled = true;
        cfg.macros.insert(";ml".into(), "Dòng 1\nDòng 2".into());
        cfg.macros.insert(";cli_ml".into(), r"A\nB\tC\\path".into());
        let exported1 = cfg.export_unikey_macro_text();
        let mut imported1 = AppConfig::default();
        imported1.macros.clear();
        assert!(imported1.import_unikey_macro_text(&exported1) >= 5);
        assert_eq!(imported1.expand_macro(";ml").as_deref(), Some("Dòng 1\nDòng 2"));
        assert_eq!(imported1.expand_macro(";cli_ml").as_deref(), Some("A\nB\tC\\path"));

        let exported2 = imported1.export_unikey_macro_text();
        assert_eq!(exported1, exported2, "export->import->export drifted!");
        let mut imported2 = AppConfig::default();
        imported2.macros.clear();
        imported2.import_unikey_macro_text(&exported2);
        assert_eq!(imported2.expand_macro(";cli_ml").as_deref(), Some("A\nB\tC\\path"));
    }

    #[test]
    fn all_recommended_macros_expand_cleanly() {
        let mut cfg = AppConfig::default();
        assert_eq!(RECOMMENDED_MACROS.len(), 15);
        assert_eq!(cfg.macros.len(), 15);

        let ctx = MacroContext {
            clipboard: Some("https://ultikey.dev/docs"),
        };

        for &(key, _raw) in RECOMMENDED_MACROS {
            let out = cfg
                .expand_macro_with_context(key, &ctx)
                .unwrap_or_else(|| panic!("macro {key} failed to expand"));
            assert!(!out.is_empty(), "macro {key} expanded to empty string");
            assert!(
                !out.contains('{') && !out.contains('}'),
                "macro {key} left unexpanded template placeholder: {out}"
            );
            assert!(
                !out.contains('\r') && !out.contains('\n'),
                "default macro {key} must be single-line for universal compatibility: {out:?}"
            );
            assert!(!cfg.macro_is_multiline(key));
            assert!(!cfg.macro_uses_clipboard(key));
        }

        // Exact spot checks across all categories
        assert_eq!(cfg.expand_macro(";vn").as_deref(), Some("Việt Nam"));
        assert_eq!(cfg.expand_macro(";VN").as_deref(), Some("VIỆT NAM"));
        assert_eq!(cfg.expand_macro(";hn").as_deref(), Some("Hà Nội"));
        assert_eq!(cfg.expand_macro(";hcm").as_deref(), Some("TP. Hồ Chí Minh"));
        assert_eq!(
            cfg.expand_macro(";chxh").as_deref(),
            Some("Cộng hòa xã hội chủ nghĩa Việt Nam")
        );
        assert_eq!(
            cfg.expand_macro(";dltdhp").as_deref(),
            Some("Độc lập - Tự do - Hạnh phúc")
        );
        assert_eq!(
            cfg.expand_macro(";tks").as_deref(),
            Some("Cảm ơn bạn rất nhiều!")
        );
        assert_eq!(
            cfg.expand_macro(";xinloi").as_deref(),
            Some("Xin lỗi vì sự bất tiện này.")
        );
        assert_eq!(
            cfg.expand_macro(";okela").as_deref(),
            Some("Đã nhận thông tin, cảm ơn bạn!")
        );

        // ;todo must NOT end with trailing space (Space trigger adds the single space)
        let todo = cfg.expand_macro(";todo").unwrap();
        assert!(todo.starts_with("- [ ] (") && todo.ends_with(')'), "got {todo:?}");

        // add_recommended_macros preserves custom overrides and adds only missing keys
        cfg.macros.insert(";vn".into(), "CUSTOM".into());
        cfg.macros.remove(";now");
        assert_eq!(cfg.add_recommended_macros(), 1);
        assert_eq!(cfg.expand_macro(";vn").as_deref(), Some("CUSTOM"));
        assert!(cfg.expand_macro(";now").is_some());
    }

    #[test]
    fn macro_import_export_roundtrips_colon_and_hash_prefixes_and_preserves_clip_url_case() {
        let mut src = AppConfig::default();
        src.macros.clear();
        src.macros.insert(":date".into(), "{date}".into());
        src.macros.insert("#todo".into(), "Đầu việc ưu tiên".into());
        src.macros.insert(";url".into(), "{clip}".into());

        let exported = src.export_unikey_macro_text();
        let mut dst = AppConfig::default();
        dst.macros.clear();
        let with_comment = format!("# This is a comment\n{exported}");
        assert_eq!(dst.import_unikey_macro_text(&with_comment), 3);
        assert_eq!(dst.macros.get(":date").map(String::as_str), Some("{date}"));
        assert_eq!(
            dst.macros.get("#todo").map(String::as_str),
            Some("Đầu việc ưu tiên")
        );

        let ctx = MacroContext {
            clipboard: Some("https://example.com\rline2"),
        };
        assert_eq!(
            dst.expand_macro_with_context(";Url", &ctx).as_deref(),
            Some("https://example.com\nline2")
        );
    }

    #[test]
    fn macro_cursor_split_preserves_unicode_step_count_and_hotkey_variants() {
        let mut cfg = AppConfig::default();
        cfg.macros.insert(";href".into(), "<a href=\"{cursor}\"></a>".into());
        cfg.macros.insert(";vi".into(), "Chào {cursor} Việt".into());

        let exp = cfg.expand_macro_with_cursor(";href", &MacroContext::default()).unwrap();
        assert_eq!(exp, ("<a href=\"\"></a>".to_string(), 6));
        let exp_upper = cfg
            .expand_macro_with_cursor(";HREF", &MacroContext::default())
            .unwrap();
        assert_eq!(exp_upper, ("<A HREF=\"\"></A>".to_string(), 6));
        let exp_vi = cfg.expand_macro_with_cursor(";vi", &MacroContext::default()).unwrap();
        assert_eq!(exp_vi, ("Chào  Việt".to_string(), 5));

        // Literal "{cursor}" inside clipboard `{clip}` must NEVER be stripped or interpreted
        cfg.macros.insert(";paste".into(), "Code: {clip}".into());
        let clip_ctx = MacroContext {
            clipboard: Some("Use {cursor} in UltiKey"),
        };
        assert_eq!(
            cfg.expand_macro_with_cursor(";paste", &clip_ctx),
            Some(("Code: Use {cursor} in UltiKey".to_string(), 0))
        );
        assert_eq!(
            split_macro_cursor("[]({cursor})"),
            ("[]()".to_string(), 1)
        );
        assert_eq!(
            preview_macro_template("[]({cursor})", &MacroContext::default()),
            "[](|)"
        );
        // Preview must not corrupt literal "{cursor}" coming from `{clip}`
        assert_eq!(
            preview_macro_template("Val: {clip} {cursor}", &clip_ctx),
            "Val: Use {cursor} in UltiKey |"
        );
        assert_eq!(AppToggleHotkey::WinSpace.label(), "Win + Space");
        assert_eq!(AppToggleHotkey::CtrlAltZ.label(), "Ctrl + Alt + Z");
        assert_eq!(AppToggleHotkey::CtrlShiftZ.label(), "Ctrl + Shift + Z");
    }

    #[test]
    fn composition_underline_defaults_true_and_roundtrips_false() {
        let mut cfg = AppConfig::default();
        assert!(cfg.composition_underline);

        // Legacy JSON missing `composition_underline` must default to true
        let legacy_json = serde_json::to_string(&cfg)
            .unwrap()
            .replace(",\"composition_underline\":true", "");
        let parsed_legacy: AppConfig = serde_json::from_str(&legacy_json).unwrap();
        assert!(parsed_legacy.composition_underline);

        // Toggling to false round-trips cleanly
        cfg.composition_underline = false;
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert!(!parsed.composition_underline);
    }

    #[test]
    fn upgrade_pack_fields_default_cleanly_on_legacy_json_and_roundtrip() {
        assert_eq!(AppToggleHotkey::CtrlShift.label(), "Ctrl + Shift");
        let hk_json = serde_json::to_string(&AppToggleHotkey::CtrlShift).unwrap();
        let hk_back: AppToggleHotkey = serde_json::from_str(&hk_json).unwrap();
        assert_eq!(hk_back, AppToggleHotkey::CtrlShift);

        // Minimal legacy JSON without any of the 8 new upgrade-pack fields
        let legacy = r#"{
            "method": "Telex",
            "tone_style": "Modern",
            "enabled": true,
            "auto_restore_english": true,
            "english_dict_override": true,
            "smart_app_switch": true,
            "english_apps": ["code.exe"],
            "macros": {";vn": "Việt Nam"}
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy).expect("legacy config must deserialize");
        assert!(cfg.fix_autocomplete);
        assert!(cfg.macro_paste_clipboard);
        assert!(cfg.show_ve_osd);
        assert!(!cfg.macros_in_english);
        assert!(!cfg.auto_capitalize_sentence);
        assert!(!cfg.allow_fjzw_consonants);
        assert!(!cfg.disable_on_non_us_layout);
        assert!(!cfg.run_as_admin);
        assert!(!cfg.to_engine_config(None).allow_fjzw_consonants);

        let mut custom = cfg;
        custom.fix_autocomplete = false;
        custom.macro_paste_clipboard = false;
        custom.show_ve_osd = false;
        custom.macros_in_english = true;
        custom.auto_capitalize_sentence = true;
        custom.allow_fjzw_consonants = true;
        custom.disable_on_non_us_layout = true;
        custom.run_as_admin = true;
        custom.app_toggle_hotkey = AppToggleHotkey::CtrlShift;
        let round: AppConfig = serde_json::from_str(&serde_json::to_string(&custom).unwrap()).unwrap();
        assert!(!round.fix_autocomplete);
        assert!(!round.macro_paste_clipboard);
        assert!(!round.show_ve_osd);
        assert!(round.macros_in_english);
        assert!(round.auto_capitalize_sentence);
        assert!(round.allow_fjzw_consonants);
        assert!(round.disable_on_non_us_layout);
        assert!(round.run_as_admin);
        assert_eq!(round.app_toggle_hotkey, AppToggleHotkey::CtrlShift);
        assert!(round.to_engine_config(None).allow_fjzw_consonants);
    }
}
