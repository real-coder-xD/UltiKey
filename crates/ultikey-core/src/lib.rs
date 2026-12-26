// Rust | crates/ultikey-core/src/lib.rs | pure Rust | UltiKey Telex/VNI typing engine

pub mod app_memory;
pub mod config;
pub mod converter;
pub mod diagnostics;
pub mod english_dict;
pub mod logger;
pub mod phonotactics;
pub mod tables;

use english_dict::is_english_override;
use phonotactics::{
    is_plausible_vietnamese_with_opts, is_valid_coda, is_valid_initial_with_opts,
};
use serde::{Deserialize, Serialize};
use tables::{BaseVowel, Tone, decompose_vowel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputMethod {
    Telex,
    /// Telex without standalone `w` -> `ư` or `[` / `]` vowel shortcuts (ideal for coding/bilingual typing).
    SimpleTelex,
    Vni,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToneStyle {
    /// Modern orthography (kiểu mới): hoà, hoè, thuý
    Modern,
    /// Classic orthography (kiểu cũ): hòa, hòe, thúy
    Classic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub method: InputMethod,
    pub tone_style: ToneStyle,
    pub auto_restore_english: bool,
    pub english_dict_override: bool,
    #[serde(default)]
    pub quick_telex: bool,
    #[serde(default)]
    pub bracket_shortcuts: bool,
    #[serde(default)]
    pub allow_fjzw_consonants: bool,
    #[serde(default)]
    pub ignore_words: Vec<String>,
    pub enabled: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            auto_restore_english: true,
            english_dict_override: true,
            quick_telex: false,
            bracket_shortcuts: false,
            allow_fjzw_consonants: false,
            ignore_words: Vec::new(),
            enabled: true,
        }
    }
}

/// Zero-allocation stack representation of a parsed syllable `(initial, vowel_indices, coda)`.
struct ParsedParts {
    initial_buf: [u8; 16],
    initial_len: usize,
    initial_chars: usize,
    vowel_indices: [usize; 12],
    vowel_len: usize,
    coda_buf: [u8; 16],
    coda_len: usize,
    coda_chars: usize,
}

impl ParsedParts {
    #[inline]
    fn new() -> Self {
        Self {
            initial_buf: [0; 16],
            initial_len: 0,
            initial_chars: 0,
            vowel_indices: [0; 12],
            vowel_len: 0,
            coda_buf: [0; 16],
            coda_len: 0,
            coda_chars: 0,
        }
    }

    #[inline]
    fn push_initial_str(&mut self, s: &str) {
        let b = s.as_bytes();
        if self.initial_len + b.len() <= self.initial_buf.len() {
            self.initial_buf[self.initial_len..self.initial_len + b.len()].copy_from_slice(b);
            self.initial_len += b.len();
            self.initial_chars += s.chars().count();
        }
    }

    #[inline]
    fn push_initial_char(&mut self, c: char) {
        let mut tmp = [0u8; 4];
        let s = c.encode_utf8(&mut tmp);
        self.push_initial_str(s);
    }

    #[inline]
    fn push_vowel(&mut self, idx: usize) {
        if self.vowel_len < self.vowel_indices.len() {
            self.vowel_indices[self.vowel_len] = idx;
            self.vowel_len += 1;
        }
    }

    #[inline]
    fn push_coda_char(&mut self, c: char) {
        let mut tmp = [0u8; 4];
        let s = c.encode_utf8(&mut tmp);
        let b = s.as_bytes();
        if self.coda_len + b.len() <= self.coda_buf.len() {
            self.coda_buf[self.coda_len..self.coda_len + b.len()].copy_from_slice(b);
            self.coda_len += b.len();
            self.coda_chars += 1;
        }
    }

    #[inline]
    fn initial(&self) -> &str {
        std::str::from_utf8(&self.initial_buf[..self.initial_len]).unwrap_or("")
    }

    #[inline]
    fn vowels(&self) -> &[usize] {
        &self.vowel_indices[..self.vowel_len]
    }

    #[inline]
    fn coda(&self) -> &str {
        std::str::from_utf8(&self.coda_buf[..self.coda_len]).unwrap_or("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CharCell {
    ch: char,
    upper: bool,
}

/// Result of feeding a key into the syllable engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyOutcome {
    /// Current rendered string for the active composition word.
    pub text: String,
    /// True if the syllable has active Vietnamese transformations.
    pub transformed: bool,
}

#[derive(Debug, Clone)]
pub struct TypingEngine {
    pub config: EngineConfig,
    /// Exact sequence of ASCII keys pressed in the current word (used for English auto-restore).
    raw: Vec<char>,
    /// Current logical cells (consonants + base vowels, without tone applied yet).
    cells: Vec<CharCell>,
    /// Active tone of the current syllable.
    tone: Tone,
    /// True when the word auto-restored to raw ASCII (`self.raw`).
    restored_raw: bool,
    /// True when user explicitly double-tapped a trigger key to undo a mark/tone
    /// (keeps undone `cells` without re-triggering transforms or duplicating the undo key).
    undo_locked: bool,
    /// Records `(undone_key_lower, raw_len_at_undo, cells_len_at_undo)` when `undo_locked` is entered
    /// so natural multi-syllable English words with double `ss`/`ff`/`rr`/`dd` followed by a vowel/`l`
    /// (`messenger`, `buffering`, `bosses`, `baffled`, `daddy`) restore cleanly without dropping a letter,
    /// while backspacing across the undo boundary cleanly unlocks Telex and re-syncs `raw`.
    undo_trigger: Option<(char, usize, usize)>,
    /// Tracks whether `ư` in the current syllable came from standalone Telex `w` (so `ww` -> `w`).
    standalone_w_idx: Option<usize>,
    /// True when user explicitly removed tone via Telex `z` or VNI `0` (allows checked-coda words
    /// with vowel diacritics like `việt`+`z` -> `viêt`, `được`+`z` -> `đươc` to commit cleanly).
    tone_explicitly_cleared: bool,
    /// Tracks whether any Vietnamese transformation (tone, circumflex, breve, horn, đ) happened.
    has_mark: bool,
    /// Active inside non-whitespace code/URL/path/email tokens (`foo_bar_baz`, `0xDEAD_BEEF`,
    /// `/usr/bin/env`, `test.gif`, `admin@bar.com`, `std::var`) until whitespace or sentence break.
    code_passthrough: bool,
    /// True right after `.` attached to a word with no space (triggers passthrough on lowercase letter).
    after_dot_no_space: bool,
    /// True right after `digit + '.'` (e.g. `01.tài liệu`, `1.2.kế hoạch`): allows Vietnamese typing
    /// while still protecting Vietnamese-colliding extensions (`1.rar`, `01.gif`, `2.exe`, `1.tar`).
    after_digit_dot: bool,
    /// True while the current word immediately followed `digit + '.'`.
    word_after_digit_dot: bool,
    /// True right after `:` attached to a word with no space (triggers passthrough on `:`, `/`, `\`, or lowercase).
    after_colon_no_space: bool,
    /// True right after an ASCII digit in Telex mode (triggers passthrough on adjacent letter like `0xDEAD`).
    after_digit_no_space: bool,
    /// True when typing inside a Windows folder/file rename box (`SHELLDLL_DefView` / Desktop / Nav Pane):
    /// treats `_` as a normal word separator (`_Tài liệu`, `01_Báo_cáo`, `Thư_mục_mới`) and allows
    /// digit+Uppercase folder prefixes (`2026Báo`, `01Dự`) while preserving English auto-restore.
    filename_mode: bool,
}

impl TypingEngine {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            raw: Vec::with_capacity(32),
            cells: Vec::with_capacity(32),
            tone: Tone::None,
            restored_raw: false,
            undo_locked: false,
            undo_trigger: None,
            standalone_w_idx: None,
            tone_explicitly_cleared: false,
            has_mark: false,
            code_passthrough: false,
            after_dot_no_space: false,
            after_digit_dot: false,
            word_after_digit_dot: false,
            after_colon_no_space: false,
            after_digit_no_space: false,
            filename_mode: false,
        }
    }

    pub fn set_filename_mode(&mut self, enabled: bool) {
        self.filename_mode = enabled;
    }

    pub fn is_filename_mode(&self) -> bool {
        self.filename_mode
    }

    /// Clear current syllable buffer (preserves cross-delimiter token context like `foo_bar`).
    pub fn reset(&mut self) {
        self.raw.clear();
        self.cells.clear();
        self.tone = Tone::None;
        self.restored_raw = false;
        self.undo_locked = false;
        self.undo_trigger = None;
        self.standalone_w_idx = None;
        self.tone_explicitly_cleared = false;
        self.has_mark = false;
        self.word_after_digit_dot = false;
    }

    /// Clear both current syllable buffer AND cross-delimiter code/URL/path token context
    /// (called on focus change, Deactivate, Alt+Z, or new sentence).
    pub fn reset_all(&mut self) {
        self.reset();
        self.code_passthrough = false;
        self.after_dot_no_space = false;
        self.after_digit_dot = false;
        self.after_colon_no_space = false;
        self.after_digit_no_space = false;
    }

    /// Lock the current word after an explicit double-tap undo (e.g. `texx` -> `tex`, `ass` -> `as`,
    /// `ddd` -> `dd`, `aaa` -> `aa`, `ww` -> `w`) so the undone `cells` stay exact while preserving
    /// `self.raw` intact so double-letter English words (`password`, `diff`, `pass`, `error`, `array`)
    /// can still be restored cleanly on commit.
    fn finish_undo(&mut self) {
        self.undo_locked = true;
        self.restored_raw = false;
        self.standalone_w_idx = None;
        self.undo_trigger = self
            .raw
            .last()
            .map(|c| (c.to_ascii_lowercase(), self.raw.len(), self.cells.len()));
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    pub fn is_code_passthrough(&self) -> bool {
        self.code_passthrough
    }

    /// True when the engine is currently inside or immediately attached to a code/URL/path/digit
    /// token (`code_passthrough`, `foo.`, `https:`, `std:`, `8080`). Non-`;` macro prefixes (`/`, `:`)
    /// must stay disabled here so URLs and scoped identifiers are never hijacked.
    pub fn is_in_code_context(&self) -> bool {
        self.code_passthrough
            || self.after_dot_no_space
            || self.after_colon_no_space
            || self.after_digit_no_space
    }

    /// When auto-restore reverted a short word containing Vietnamese marks (e.g. `ddc` -> `đc`,
    /// `ddk` -> `đk`), returns the pre-restore rendered cells so UniKey consonantal macros like
    /// `đc -> được` can still match on commit.
    pub fn unrestored_cells_text(&self) -> Option<String> {
        if self.restored_raw && !self.code_passthrough && !self.cells.is_empty() && self.cells.len() <= 7 {
            let s = self.render_cells();
            if s != self.raw_string() {
                return Some(s);
            }
        }
        None
    }

    pub fn raw_string(&self) -> String {
        self.raw.iter().collect()
    }

    /// Render the current composition word.
    pub fn current_text(&self) -> String {
        if self.restored_raw || self.code_passthrough || !self.config.enabled {
            return self.raw.iter().collect();
        }
        self.render_cells()
    }

    /// True if the active composition currently differs from the raw ASCII keystrokes
    /// (i.e. Vietnamese diacritics or `đ` have been applied and `Esc` can meaningfully restore it).
    pub fn has_transformation(&self) -> bool {
        if self.raw.is_empty() || self.restored_raw || self.code_passthrough || !self.config.enabled
        {
            return false;
        }
        self.render_cells() != self.raw_string()
    }

    /// Explicitly restore the active composition back to its exact raw ASCII keystrokes
    /// (triggered by `Esc` in TSF when the user wants to undo Vietnamese transforms on a word).
    pub fn restore_raw(&mut self) -> Option<String> {
        if !self.has_transformation() {
            return None;
        }
        self.restored_raw = true;
        Some(self.raw_string())
    }

    /// Handle Backspace inside the current composition word.
    pub fn backspace(&mut self) -> KeyOutcome {
        if self.raw.is_empty() {
            return KeyOutcome {
                text: String::new(),
                transformed: false,
            };
        }
        if self.undo_locked {
            self.cells.pop();
            if self.cells.is_empty() {
                self.reset();
                return KeyOutcome {
                    text: String::new(),
                    transformed: false,
                };
            }
            // If user backspaced to or past the undo point, unlock Telex and resync `raw` from
            // `cells` so deleted chars can never resurrect on commit and Vietnamese typing resumes.
            let crossed_undo = self
                .undo_trigger
                .is_none_or(|(_, _, undo_cells_len)| self.cells.len() < undo_cells_len);
            if crossed_undo {
                self.undo_locked = false;
                self.undo_trigger = None;
                let parts = self.parse_parts();
                if parts.vowels().is_empty() {
                    self.tone = Tone::None;
                }
                self.has_mark = self.tone != Tone::None || self.has_structural_cell_mark();
                self.rebuild_raw_from_cells();
            } else {
                self.raw.pop();
            }
            return KeyOutcome {
                text: self.current_text(),
                transformed: self.has_mark && !self.undo_locked,
            };
        }
        if self.restored_raw || self.code_passthrough || !self.config.enabled {
            self.raw.pop();
            self.cells.pop();
            if self.raw.is_empty() {
                self.reset();
            }
            return KeyOutcome {
                text: self.current_text(),
                transformed: false,
            };
        }

        // Compute current tone target BEFORE popping so deleting the tone-bearing vowel
        // clears the tone cleanly (e.g. `hoặc` + << -> `ho`, not `họ`).
        let popped_idx = self.cells.len() - 1;
        let prev_tone_target = if self.tone != Tone::None {
            let prev = self.parse_parts();
            self.tone_target_index(prev.vowels(), prev.coda())
        } else {
            None
        };

        // Remove the last rendered character and rebuild raw approximation cleanly.
        self.cells.pop();
        if self.standalone_w_idx.is_some_and(|idx| idx >= self.cells.len()) {
            self.standalone_w_idx = None;
        }
        if self.cells.is_empty() {
            self.reset();
            return KeyOutcome {
                text: String::new(),
                transformed: false,
            };
        }

        // Clear tone if the deleted character was the tone-bearing vowel or no vowels remain.
        let parts = self.parse_parts();
        if prev_tone_target == Some(popped_idx) || parts.vowels().is_empty() {
            self.tone = Tone::None;
        }
        self.has_mark = self.tone != Tone::None
            || self.cells.iter().any(|c| {
                c.ch == 'đ'
                    || c.ch == 'Đ'
                    || decompose_vowel(c.ch).map(|(b, _, _)| b.has_diacritic()).unwrap_or(false)
            });
        self.rebuild_raw_from_cells();

        KeyOutcome {
            text: self.current_text(),
            transformed: self.has_mark,
        }
    }

    /// Reconstruct `self.raw` from the remaining `self.cells` + `self.tone` after a Backspace
    /// so deleted characters never resurrect if a subsequent key triggers `auto_restore_english`.
    fn rebuild_raw_from_cells(&mut self) {
        self.raw.clear();
        let is_vni = self.config.method == InputMethod::Vni;
        for (idx, cell) in self.cells.iter().enumerate() {
            if cell.ch == 'đ' || cell.ch == 'Đ' {
                self.raw.push(if cell.upper { 'D' } else { 'd' });
                self.raw.push(if is_vni { '9' } else if cell.upper { 'D' } else { 'd' });
            } else if let Some((base, _, upper)) = decompose_vowel(cell.ch) {
                if !is_vni && self.standalone_w_idx == Some(idx) && base == BaseVowel::UHorn {
                    self.raw.push(if upper { 'W' } else { 'w' });
                    continue;
                }
                let plain = base.plain_ascii();
                self.raw.push(if upper { plain.to_ascii_uppercase() } else { plain });
                let push_case = |raw: &mut Vec<char>, lc: char, up: bool| {
                    raw.push(if up { lc.to_ascii_uppercase() } else { lc });
                };
                match base {
                    BaseVowel::ABreve => {
                        if is_vni {
                            self.raw.push('8');
                        } else {
                            push_case(&mut self.raw, 'w', upper);
                        }
                    }
                    BaseVowel::ACirc => {
                        if is_vni {
                            self.raw.push('6');
                        } else {
                            push_case(&mut self.raw, 'a', upper);
                        }
                    }
                    BaseVowel::ECirc => {
                        if is_vni {
                            self.raw.push('6');
                        } else {
                            push_case(&mut self.raw, 'e', upper);
                        }
                    }
                    BaseVowel::OCirc => {
                        if is_vni {
                            self.raw.push('6');
                        } else {
                            push_case(&mut self.raw, 'o', upper);
                        }
                    }
                    BaseVowel::OHorn | BaseVowel::UHorn => {
                        if is_vni {
                            self.raw.push('7');
                        } else {
                            push_case(&mut self.raw, 'w', upper);
                        }
                    }
                    _ => {}
                }
            } else {
                self.raw.push(cell.ch);
            }
        }
        if self.tone != Tone::None {
            let all_upper = !self.cells.is_empty() && self.cells.iter().all(|c| c.upper);
            let tone_key = if is_vni {
                match self.tone {
                    Tone::Acute => '1',
                    Tone::Grave => '2',
                    Tone::Hook => '3',
                    Tone::Tilde => '4',
                    Tone::DotBelow => '5',
                    Tone::None => unreachable!(),
                }
            } else {
                let lc = match self.tone {
                    Tone::Acute => 's',
                    Tone::Grave => 'f',
                    Tone::Hook => 'r',
                    Tone::Tilde => 'x',
                    Tone::DotBelow => 'j',
                    Tone::None => unreachable!(),
                };
                if all_upper {
                    lc.to_ascii_uppercase()
                } else {
                    lc
                }
            };
            self.raw.push(tone_key);
        }
    }

    #[inline]
    fn is_custom_ignored(&self, raw_word: &str) -> bool {
        !self.config.ignore_words.is_empty()
            && self
                .config
                .ignore_words
                .iter()
                .any(|w| w.eq_ignore_ascii_case(raw_word))
    }

    /// Finalize the current word (e.g., on Space/Enter/punctuation) and clear internal state.
    /// Applies custom whitelist + English dictionary override + strict phonotactic auto-restore.
    pub fn commit(&mut self) -> String {
        if self.raw.is_empty() {
            return String::new();
        }
        if !self.restored_raw && self.config.enabled {
            let raw_str: String = self.raw.iter().collect();
            if self.is_custom_ignored(&raw_str) {
                self.restored_raw = true;
            } else if self.undo_locked {
                // If user typed a real double-letter English word (`password`, `diff`, `pass`,
                // `error`, `array`, `sorry`, `message`, `off`) where double-tap undo dropped one
                // letter from `cells`, restore the full `raw` keystrokes — while keeping explicit
                // Telex undos (`texxt` -> `text`, `russt` -> `rust`, `ass` -> `as`, `ww` -> `w`).
                let still_has_vi_mark = self.tone != Tone::None
                    || self.cells.iter().any(|c| {
                        c.ch == 'đ'
                            || c.ch == 'Đ'
                            || decompose_vowel(c.ch)
                                .map(|(b, _, _)| b.has_diacritic())
                                .unwrap_or(false)
                    });
                if still_has_vi_mark
                    && self.config.auto_restore_english
                    && !self.validate_syllable(true)
                {
                    // Earlier Vietnamese mark (`đ`, `ô`, `ê`, `ư`) left inside an invalid hybrid word
                    // after a later double-tap undo (`dduff`, `mooff`, `teeff`, `waff`, `swiff`).
                    self.restored_raw = true;
                } else if self.config.english_dict_override {
                    let cells_str = self.render_cells();
                    if is_english_override(&raw_str) && !is_english_override(&cells_str) {
                        self.restored_raw = true;
                    } else if self.config.auto_restore_english
                        && !is_english_override(&cells_str)
                        && let Some((undone_k, undo_pos, _)) = self.undo_trigger
                        && matches!(undone_k, 's' | 'f' | 'r' | 'd')
                        && let Some(&next_ch) = self.raw.get(undo_pos)
                    {
                        // Natural English double consonant (`ss`, `ff`, `rr`, `dd` — NOT triple
                        // `ddd`!) followed by a vowel or `l` (`messenger`, `buffering`, `buffered`,
                        // `bosses`, `baffled`, `daddy`, `mossy`, `sassy`, `offering`, `carrying`).
                        let is_triple = undo_pos >= 3
                            && self.raw[undo_pos - 1].eq_ignore_ascii_case(&undone_k)
                            && self.raw[undo_pos - 2].eq_ignore_ascii_case(&undone_k)
                            && self.raw[undo_pos - 3].eq_ignore_ascii_case(&undone_k);
                        let next_lc = next_ch.to_ascii_lowercase();
                        if !is_triple && matches!(next_lc, 'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'l')
                        {
                            self.restored_raw = true;
                        }
                    }
                }
            } else if self.has_mark {
                // In Quick Telex, bare `gg` with no following vowel/tone is an English acronym, not Vietnamese `gi`.
                let bare_quick_gg = self.config.quick_telex
                    && self.tone == Tone::None
                    && self.raw.len() == 2
                    && self.raw[0].eq_ignore_ascii_case(&'g')
                    && self.raw[1].eq_ignore_ascii_case(&'g');
                let hit_digit_dot_ext = self.word_after_digit_dot
                    && self.config.auto_restore_english
                    && matches!(
                        raw_str.to_ascii_lowercase().as_str(),
                        "rar" | "tar" | "gif" | "exe" | "bar" | "jar" | "war" | "raw" | "iso"
                    );
                let hit_english_dict =
                    self.config.english_dict_override && is_english_override(&raw_str);
                let invalid_vi = self.config.auto_restore_english
                    && !self.validate_syllable(!self.tone_explicitly_cleared);
                if bare_quick_gg || hit_digit_dot_ext || hit_english_dict || invalid_vi {
                    self.restored_raw = true;
                }
            }
        }
        let result = self.current_text();
        self.reset();
        result
    }

    /// Attempt to re-hydrate an already-committed Vietnamese word immediately before the caret
    /// (read via TSF surrounding text) and apply `ch` to it (e.g., cursor after `hoa` + `f` -> `hoà`,
    /// `duoc` + `w` -> `dươc`, `mà` + `s` -> `má`, `mà` + `z` -> `ma`).
    ///
    /// Returns `Some(outcome)` ONLY when `prev_word` is a plausible non-English Vietnamese syllable
    /// AND `ch` genuinely transforms it; otherwise resets internal state and returns `None` so
    /// normal typing proceeds untouched.
    pub fn hydrate_and_push(&mut self, prev_word: &str, ch: char) -> Option<KeyOutcome> {
        if !self.config.enabled
            || self.code_passthrough
            || self.after_dot_no_space
            || self.after_colon_no_space
            || self.after_digit_no_space
            || prev_word.is_empty()
            || !ch.is_ascii_alphanumeric()
        {
            return None;
        }
        let char_count = prev_word.chars().count();
        if char_count > 7 {
            return None;
        }
        if self.is_custom_ignored(prev_word) {
            return None;
        }
        // Check `prev_word + ch` against the English override dictionary (not bare `prev_word`)
        // so English plurals (`tests`, `songs`, `loops`, `windows`) never get Vietnamese marks,
        // while everyday Vietnamese syllables whose bare ASCII appears in English (`sang`+`s` -> `sáng`,
        // `tan`+`f` -> `tàn`, `ten`+`e` -> `tên`, `van`+`w` -> `văn`, `rut`+`s` -> `rút`) re-edit cleanly.
        let mut combined_candidate = String::with_capacity(prev_word.len() + 1);
        combined_candidate.push_str(prev_word);
        combined_candidate.push(ch);
        if (self.config.english_dict_override && is_english_override(&combined_candidate))
            || self.is_custom_ignored(&combined_candidate)
        {
            return None;
        }

        let mut cells = Vec::with_capacity(char_count + 1);
        let mut tone = Tone::None;
        let mut has_mark = false;

        for c in prev_word.chars() {
            if c == 'đ' || c == 'Đ' {
                cells.push(CharCell {
                    ch: c,
                    upper: c == 'Đ',
                });
                has_mark = true;
            } else if let Some((base, t, upper)) = decompose_vowel(c) {
                if t != Tone::None {
                    if tone != Tone::None {
                        return None;
                    }
                    tone = t;
                    has_mark = true;
                }
                if base.has_diacritic() {
                    has_mark = true;
                }
                cells.push(CharCell {
                    ch: base.compose(Tone::None, upper),
                    upper,
                });
            } else if c.is_ascii_alphabetic() {
                cells.push(CharCell {
                    ch: c,
                    upper: c.is_uppercase(),
                });
            } else {
                return None;
            }
        }

        self.reset();
        self.cells = cells;
        self.tone = tone;
        self.has_mark = has_mark;
        self.rebuild_raw_from_cells();

        if !self.validate_syllable(false) {
            self.reset();
            return None;
        }

        let outcome = self.push_char(ch);
        let mut unchanged = String::with_capacity(prev_word.len() + 1);
        unchanged.push_str(prev_word);
        unchanged.push(ch);

        if self.restored_raw || outcome.text == unchanged {
            self.reset();
            return None;
        }

        Some(outcome)
    }

    /// Finalize the current word on a boundary character (` `, `\n`, `_`, `.`, `/`, `\`, `:`, `@`,
    /// digits, punctuation) and update smart code/URL/path/email passthrough context.
    /// - `_`, `\`, `@`: force raw ASCII for the preceding token (`MAX_` -> `MAX`, `user@` -> `user`)
    ///   and keep passthrough active until whitespace (`foo_bar_baz`, `0xDEAD_BEEF`, `C:\Users\var`).
    /// - `.`: commits normally; if immediately followed by a lowercase letter (`test.gif`, `foo.bar`),
    ///   switches to passthrough (while `Xin chào. Hôm nay` and `Xin chào.Tôi` stay Vietnamese).
    /// - `:`: commits normally; `::`, `:/`, `:\`, or `:lowercase` enters passthrough (`std::var`, `https://`).
    /// - `/`: enters passthrough for paths/URLs (`/usr/bin`, `https://foo/bar`) while keeping
    ///   Vietnamese slash pairs (`có/không`, `đúng/sai`) unaffected.
    /// - Digits (in Telex mode): sets digit-attached context so `0xDEAD_BEEF`, `100ms` stay raw.
    /// - Whitespace & sentence punctuation: clears all passthrough flags.
    pub fn commit_with_boundary(&mut self, boundary: char) -> String {
        let was_empty = self.raw.is_empty();
        let had_vi_mark = self.has_mark && !self.restored_raw && !self.code_passthrough;

        match boundary {
            '_' => {
                if self.filename_mode {
                    // Folder/file naming: `_` is a normal word separator (`_Tài liệu`,
                    // `01_Báo_cáo`, `Thư_mục_mới`) while English words still auto-restore.
                    let result = self.commit();
                    self.code_passthrough = false;
                    self.after_dot_no_space = false;
                    self.after_digit_dot = false;
                    self.after_colon_no_space = false;
                    self.after_digit_no_space = false;
                    result
                } else {
                    if !was_empty && self.config.auto_restore_english {
                        self.restored_raw = true;
                    }
                    let result = self.commit();
                    self.code_passthrough = true;
                    self.after_dot_no_space = false;
                    self.after_digit_dot = false;
                    self.after_colon_no_space = false;
                    self.after_digit_no_space = false;
                    result
                }
            }
            '\\' => {
                if !was_empty && self.config.auto_restore_english {
                    self.restored_raw = true;
                }
                let result = self.commit();
                self.code_passthrough = true;
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_colon_no_space = false;
                self.after_digit_no_space = false;
                result
            }
            '@' => {
                // Leading `@` (folder pin prefix `@Tài liệu`, `@Dự án`, or mention `@hùng`) is
                // never an email address; only `local@domain` enables email passthrough.
                let is_leading = was_empty && !self.code_passthrough && !self.after_digit_no_space;
                if !is_leading && !was_empty && self.config.auto_restore_english {
                    self.restored_raw = true;
                }
                let result = self.commit();
                if !is_leading {
                    self.code_passthrough = true;
                }
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_colon_no_space = false;
                self.after_digit_no_space = false;
                result
            }
            '/' => {
                let enter_pass = was_empty
                    || self.code_passthrough
                    || self.after_colon_no_space
                    || (!had_vi_mark && self.config.auto_restore_english);
                let result = self.commit();
                if enter_pass {
                    self.code_passthrough = true;
                }
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_colon_no_space = false;
                self.after_digit_no_space = false;
                result
            }
            '.' => {
                let preceded_by_digit = self.after_digit_no_space && !self.code_passthrough;
                let result = self.commit();
                if preceded_by_digit {
                    // Numbered prefix (`01.tài liệu`, `1.2.kế hoạch`): allow Vietnamese while still
                    // protecting colliding file extensions (`1.rar`, `01.gif`, `2.exe`) on commit.
                    self.after_digit_dot = true;
                    self.after_dot_no_space = false;
                } else {
                    // Dot-extension / dotfile / wildcard passthrough (`file.gif`, `.gitignore`, `*.rar`).
                    self.after_dot_no_space = true;
                    self.after_digit_dot = false;
                }
                self.after_colon_no_space = false;
                self.after_digit_no_space = false;
                result
            }
            ':' => {
                let was_colon = self.after_colon_no_space;
                let result = self.commit();
                if was_colon {
                    self.code_passthrough = true;
                    self.after_colon_no_space = false;
                } else {
                    self.after_colon_no_space = !was_empty || self.code_passthrough;
                }
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_digit_no_space = false;
                result
            }
            c if c.is_ascii_digit()
                && matches!(self.config.method, InputMethod::Telex | InputMethod::SimpleTelex) =>
            {
                let result = self.commit();
                self.after_digit_no_space = true;
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_colon_no_space = false;
                result
            }
            _ => {
                let result = self.commit();
                self.code_passthrough = false;
                self.after_dot_no_space = false;
                self.after_digit_dot = false;
                self.after_colon_no_space = false;
                self.after_digit_no_space = false;
                result
            }
        }
    }

    /// Feed a single printable ASCII character into the engine.
    pub fn push_char(&mut self, ch: char) -> KeyOutcome {
        if self.raw.is_empty() && self.config.auto_restore_english {
            if self.after_digit_dot {
                self.after_digit_dot = false;
                if ch.is_ascii_lowercase() {
                    self.word_after_digit_dot = true;
                }
            }
            if self.after_dot_no_space {
                self.after_dot_no_space = false;
                if ch.is_ascii_lowercase() {
                    self.code_passthrough = true;
                }
            }
            if self.after_colon_no_space {
                self.after_colon_no_space = false;
                if ch.is_ascii_lowercase() {
                    self.code_passthrough = true;
                }
            }
            if self.after_digit_no_space {
                self.after_digit_no_space = false;
                // In folder/file rename mode, allow digit+Uppercase (`2026Báo`, `01Dự`) while
                // keeping digit+lowercase technical tokens (`0xDEAD`, `100ms`, `4k`, `v2test`) raw.
                if (self.filename_mode && ch.is_ascii_lowercase())
                    || (!self.filename_mode && ch.is_ascii_alphabetic())
                {
                    self.code_passthrough = true;
                }
            }
        }

        self.raw.push(ch);

        if !self.config.enabled || self.restored_raw || self.code_passthrough {
            return KeyOutcome {
                text: self.raw.iter().collect(),
                transformed: false,
            };
        }

        if self.undo_locked {
            self.cells.push(CharCell {
                ch,
                upper: ch.is_uppercase(),
            });
            return KeyOutcome {
                text: self.render_cells(),
                transformed: false,
            };
        }

        // Words longer than 8 letters are never single Vietnamese syllables (max is "nghiêng" = 7).
        if self.cells.len() >= 8 {
            self.restored_raw = true;
            return KeyOutcome {
                text: self.raw.iter().collect(),
                transformed: false,
            };
        }

        let applied = match self.config.method {
            InputMethod::Telex => self.try_apply_telex(ch, true),
            InputMethod::SimpleTelex => self.try_apply_telex(ch, false),
            InputMethod::Vni => self.try_apply_vni(ch),
        };

        if !applied {
            self.cells.push(CharCell {
                ch,
                upper: ch.is_uppercase(),
            });
            // Re-check automatic `uơ` -> `ươ` when vowel/coda grows (e.g. `thuow` -> `thươ`, `nuoc` + `w` -> `nước`)
            self.normalize_u_o_horn();
        }

        // Immediate auto-restore if phonotactics are blatantly violated after a mark was applied.
        if !self.undo_locked
            && self.config.auto_restore_english
            && self.has_mark
            && !self.validate_syllable(false)
        {
            self.restored_raw = true;
            return KeyOutcome {
                text: self.raw.iter().collect(),
                transformed: false,
            };
        }

        KeyOutcome {
            text: self.current_text(),
            transformed: self.has_mark && !self.restored_raw && !self.undo_locked,
        }
    }

    #[inline]
    fn has_structural_cell_mark(&self) -> bool {
        self.cells.iter().any(|c| {
            c.ch == 'đ'
                || c.ch == 'Đ'
                || decompose_vowel(c.ch)
                    .map(|(b, _, _)| b.has_diacritic())
                    .unwrap_or(false)
        })
    }

    fn try_apply_telex(&mut self, ch: char, allow_standalone_w: bool) -> bool {
        let lower = ch.to_ascii_lowercase();

        // 1. Tone keys: s, f, r, x, j, z
        let target_tone = match lower {
            's' => Some(Tone::Acute),
            'f' => Some(Tone::Grave),
            'r' => Some(Tone::Hook),
            'x' => Some(Tone::Tilde),
            'j' => Some(Tone::DotBelow),
            'z' => Some(Tone::None),
            _ => None,
        };

        if let Some(tone) = target_tone {
            let parts = self.parse_parts();
            if !parts.vowels().is_empty() {
                if tone == Tone::None {
                    if self.tone != Tone::None {
                        self.tone = Tone::None;
                        self.tone_explicitly_cleared = true;
                        return true;
                    }
                    return false;
                }
                if self.tone == tone {
                    // Double-tap same tone key -> undo tone and append literal char (e.g. `ass` -> `as`, `texx` -> `tex`)
                    self.tone = Tone::None;
                    self.tone_explicitly_cleared = false;
                    self.cells.push(CharCell {
                        ch,
                        upper: ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
                self.tone = tone;
                self.tone_explicitly_cleared = false;
                self.has_mark = true;
                return true;
            }
            return false;
        }

        // 2. `dd` -> `đ` (only at initial position)
        if lower == 'd' {
            if let Some(first) = self.cells.first_mut() {
                if first.ch.eq_ignore_ascii_case(&'d') {
                    first.ch = if first.upper { 'Đ' } else { 'đ' };
                    self.has_mark = true;
                    return true;
                } else if first.ch == 'đ' || first.ch == 'Đ' {
                    // Undo `đ` -> `d` + literal `d` (`ddd` -> `dd`)
                    first.ch = if first.upper { 'D' } else { 'd' };
                    self.cells.push(CharCell {
                        ch,
                        upper: ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
            }
            return false;
        }

        // 2b. Optional Quick Telex initial consonant shortcuts:
        // `cc->ch`, `gg->gi`, `kk->kh`, `nn->ng`, `qq->qu`, `pp->ph`, `tt->th` (with triple-tap undo).
        if self.config.quick_telex {
            let quick_second = match lower {
                'c' => Some('h'),
                'g' => Some('i'),
                'k' => Some('h'),
                'n' => Some('g'),
                'q' => Some('u'),
                'p' => Some('h'),
                't' => Some('h'),
                _ => None,
            };
            if let Some(second) = quick_second {
                if self.cells.len() == 1 && self.cells[0].ch.to_ascii_lowercase() == lower {
                    let upper = ch.is_uppercase();
                    self.cells.push(CharCell {
                        ch: if upper { second.to_ascii_uppercase() } else { second },
                        upper,
                    });
                    self.has_mark = true;
                    return true;
                }
                if self.cells.len() == 2
                    && self.raw.len() == 3
                    && self.raw[0].to_ascii_lowercase() == lower
                    && self.raw[1].to_ascii_lowercase() == lower
                    && self.cells[0].ch.to_ascii_lowercase() == lower
                    && self.cells[1].ch.to_ascii_lowercase() == second
                {
                    // Triple-tap undo (`ccc` -> `cc`, `ttt` -> `tt`)
                    self.cells[1] = CharCell {
                        ch,
                        upper: ch.is_uppercase(),
                    };
                    self.finish_undo();
                    return true;
                }
            }
        }

        // 3. Circumflex keys: aa -> â, ee -> ê, oo -> ô
        if matches!(lower, 'a' | 'e' | 'o') {
            if self.apply_circumflex(lower, ch) {
                return true;
            }
            return false;
        }

        // 4. Horn / breve key: `w` -> ă, ơ, ư (plus standalone `ư` in full Telex; disabled in SimpleTelex)
        if lower == 'w' {
            return self.apply_horn_or_breve(ch, allow_standalone_w);
        }

        // 5. Optional Extended Telex bracket shortcuts (`[` -> `ư`, `]` -> `ơ`, `{` -> `Ư`, `}` -> `Ơ`)
        if allow_standalone_w && self.config.bracket_shortcuts {
            let bracket_vowel = match ch {
                '[' => Some((BaseVowel::UHorn, false)),
                '{' => Some((BaseVowel::UHorn, true)),
                ']' => Some((BaseVowel::OHorn, false)),
                '}' => Some((BaseVowel::OHorn, true)),
                _ => None,
            };
            if let Some((bv, upper)) = bracket_vowel {
                if let Some(last) = self.cells.last_mut()
                    && let Some((prev_bv, _, _)) = decompose_vowel(last.ch)
                    && prev_bv == bv
                    && self.raw.len() >= 2
                    && self.raw[self.raw.len() - 2] == ch
                {
                    // Double-tap `[[` -> `[`, `]]` -> `]`
                    last.ch = ch;
                    last.upper = false;
                    self.finish_undo();
                    return true;
                }
                self.cells.push(CharCell {
                    ch: bv.compose(Tone::None, upper),
                    upper,
                });
                self.has_mark = true;
                self.normalize_u_o_horn();
                return true;
            }
        }

        false
    }

    fn try_apply_vni(&mut self, ch: char) -> bool {
        match ch {
            '1' => self.apply_vni_tone(Tone::Acute, ch),
            '2' => self.apply_vni_tone(Tone::Grave, ch),
            '3' => self.apply_vni_tone(Tone::Hook, ch),
            '4' => self.apply_vni_tone(Tone::Tilde, ch),
            '5' => self.apply_vni_tone(Tone::DotBelow, ch),
            '0' => {
                if self.tone != Tone::None {
                    self.tone = Tone::None;
                    self.tone_explicitly_cleared = true;
                    true
                } else {
                    false
                }
            }
            '6' => {
                // Circumflex on a, e, o
                self.apply_circumflex('a', ch)
                    || self.apply_circumflex('e', ch)
                    || self.apply_circumflex('o', ch)
            }
            '7' => {
                // Horn on u, o
                self.apply_horn_only(ch)
            }
            '8' => {
                // Breve on a
                self.apply_breve_only(ch)
            }
            '9' => {
                if let Some(first) = self.cells.first_mut() {
                    if first.ch.eq_ignore_ascii_case(&'d') {
                        first.ch = if first.upper { 'Đ' } else { 'đ' };
                        self.has_mark = true;
                        return true;
                    } else if first.ch == 'đ' || first.ch == 'Đ' {
                        first.ch = if first.upper { 'D' } else { 'd' };
                        self.cells.push(CharCell { ch, upper: false });
                        self.finish_undo();
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn apply_vni_tone(&mut self, tone: Tone, ch: char) -> bool {
        let parts = self.parse_parts();
        if parts.vowels().is_empty() {
            return false;
        }
        if self.tone == tone {
            self.tone = Tone::None;
            self.tone_explicitly_cleared = false;
            self.cells.push(CharCell { ch, upper: false });
            self.finish_undo();
            return true;
        }
        self.tone = tone;
        self.tone_explicitly_cleared = false;
        self.has_mark = true;
        true
    }

    fn apply_circumflex(&mut self, target_ascii: char, raw_ch: char) -> bool {
        let parts = self.parse_parts();
        let vowel_indices = parts.vowels();
        let coda = parts.coda();
        let (plain_base, circ_base) = match target_ascii {
            'a' => (BaseVowel::A, BaseVowel::ACirc),
            'e' => (BaseVowel::E, BaseVowel::ECirc),
            'o' => (BaseVowel::O, BaseVowel::OCirc),
            _ => return false,
        };

        // Vietnamese triphthongs `oeo`/`oao` (`ngoèo`, `khoẻo`, `ngoào`, `ngoao`): when the nucleus
        // is `oe` or `oa` with no coda, pressing `o` appends literal `o` rather than turning `o`
        // into invalid `ôe`/`ôa`.
        if target_ascii == 'o' && coda.is_empty() && vowel_indices.len() == 2 {
            let b0 = decompose_vowel(self.cells[vowel_indices[0]].ch).map(|x| x.0);
            let b1 = decompose_vowel(self.cells[vowel_indices[1]].ch).map(|x| x.0);
            if b0 == Some(BaseVowel::O) && matches!(b1, Some(BaseVowel::E | BaseVowel::A)) {
                return false;
            }
        }

        // Find matching vowel in the nucleus (prefer rightmost)
        for (vpos, &idx) in vowel_indices.iter().enumerate().rev() {
            if let Some((base, _, upper)) = decompose_vowel(self.cells[idx].ch) {
                if base == plain_base
                    || (target_ascii == 'a' && base == BaseVowel::ABreve)
                    || (target_ascii == 'o' && base == BaseVowel::OHorn)
                {
                    // Live correction `ươ` -> `uô` (e.g. `thuowno` / `thuo7n6` -> `thuôn`):
                    // when changing `ơ` to `ô`, un-horn the preceding `ư` back to `u`.
                    if target_ascii == 'o'
                        && base == BaseVowel::OHorn
                        && vpos > 0
                    {
                        let prev_idx = vowel_indices[vpos - 1];
                        if let Some((BaseVowel::UHorn, _, prev_upper)) =
                            decompose_vowel(self.cells[prev_idx].ch)
                        {
                            self.cells[prev_idx].ch = BaseVowel::U.compose(Tone::None, prev_upper);
                        }
                    }
                    self.cells[idx].ch = circ_base.compose(Tone::None, upper);
                    self.has_mark = true;
                    return true;
                } else if base == circ_base {
                    // Undo circumflex and append literal key (`aaa` -> `aa`, `eee` -> `ee`, `ooo` -> `oo`)
                    self.cells[idx].ch = plain_base.compose(Tone::None, upper);
                    self.cells.push(CharCell {
                        ch: raw_ch,
                        upper: raw_ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
            }
        }
        false
    }

    fn apply_breve_only(&mut self, raw_ch: char) -> bool {
        let parts = self.parse_parts();
        let vowel_indices = parts.vowels();
        for &idx in vowel_indices.iter().rev() {
            if let Some((base, _, upper)) = decompose_vowel(self.cells[idx].ch) {
                if matches!(base, BaseVowel::A | BaseVowel::ACirc) {
                    self.cells[idx].ch = BaseVowel::ABreve.compose(Tone::None, upper);
                    self.has_mark = true;
                    return true;
                } else if base == BaseVowel::ABreve {
                    self.cells[idx].ch = BaseVowel::A.compose(Tone::None, upper);
                    self.cells.push(CharCell {
                        ch: raw_ch,
                        upper: raw_ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
            }
        }
        false
    }

    fn apply_horn_only(&mut self, raw_ch: char) -> bool {
        let parts = self.parse_parts();
        let vowel_indices = parts.vowels();
        let coda = parts.coda();
        // Special `uo` -> `ươ` pair when closed by coda, 3rd vowel, or `ư` is already horned.
        // On a bare 2-vowel open syllable (`huow` -> `huơ`, `thuowr` -> `thuở`), only horn `o` -> `uơ`;
        // `normalize_u_o_horn()` will upgrade `uơ` -> `ươ` automatically if a coda or 3rd vowel follows.
        if vowel_indices.len() >= 2 {
            let needs_both_horns = !coda.is_empty() || vowel_indices.len() >= 3;
            for win in vowel_indices.windows(2) {
                let (i0, i1) = (win[0], win[1]);
                let b0 = decompose_vowel(self.cells[i0].ch).map(|x| x.0);
                let b1 = decompose_vowel(self.cells[i1].ch).map(|x| x.0);
                if matches!(b0, Some(BaseVowel::U | BaseVowel::UHorn))
                    && matches!(b1, Some(BaseVowel::O | BaseVowel::OCirc))
                {
                    let u0 = self.cells[i0].upper;
                    let u1 = self.cells[i1].upper;
                    if needs_both_horns || b0 == Some(BaseVowel::UHorn) {
                        self.cells[i0].ch = BaseVowel::UHorn.compose(Tone::None, u0);
                    }
                    self.cells[i1].ch = BaseVowel::OHorn.compose(Tone::None, u1);
                    self.has_mark = true;
                    return true;
                }
                if b0 == Some(BaseVowel::UHorn) && b1 == Some(BaseVowel::OHorn) {
                    let u0 = self.cells[i0].upper;
                    let u1 = self.cells[i1].upper;
                    self.cells[i0].ch = BaseVowel::U.compose(Tone::None, u0);
                    self.cells[i1].ch = BaseVowel::O.compose(Tone::None, u1);
                    self.cells.push(CharCell {
                        ch: raw_ch,
                        upper: raw_ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
                // Vietnamese `ưu` diphthong (`cứu`, `lưu`, `lựu`, `mưu`, `hữu`, `sửu`, `tựu`):
                // horn MUST land on the FIRST `u` (never `uư`), and second tap undoes the first `ư`.
                if b0 == Some(BaseVowel::U) && b1 == Some(BaseVowel::U) {
                    let u0 = self.cells[i0].upper;
                    self.cells[i0].ch = BaseVowel::UHorn.compose(Tone::None, u0);
                    self.has_mark = true;
                    return true;
                }
                if b0 == Some(BaseVowel::UHorn) && b1 == Some(BaseVowel::U) {
                    let u0 = self.cells[i0].upper;
                    self.cells[i0].ch = BaseVowel::U.compose(Tone::None, u0);
                    self.cells.push(CharCell {
                        ch: raw_ch,
                        upper: raw_ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
            }
        }

        for &idx in vowel_indices.iter().rev() {
            if let Some((base, _, upper)) = decompose_vowel(self.cells[idx].ch) {
                match base {
                    BaseVowel::O | BaseVowel::OCirc => {
                        self.cells[idx].ch = BaseVowel::OHorn.compose(Tone::None, upper);
                        self.has_mark = true;
                        return true;
                    }
                    BaseVowel::U => {
                        self.cells[idx].ch = BaseVowel::UHorn.compose(Tone::None, upper);
                        self.has_mark = true;
                        return true;
                    }
                    BaseVowel::OHorn => {
                        self.cells[idx].ch = BaseVowel::O.compose(Tone::None, upper);
                        self.cells.push(CharCell {
                            ch: raw_ch,
                            upper: raw_ch.is_uppercase(),
                        });
                        self.finish_undo();
                        return true;
                    }
                    BaseVowel::UHorn => {
                        if self.standalone_w_idx == Some(idx) && raw_ch.eq_ignore_ascii_case(&'w') {
                            // Undo standalone `w` -> `ư` back to literal `w` (`ww` -> `w`).
                            // When `allow_fjzw_consonants` is ON and `ww` is at word start, keep
                            // editing unlocked so Telex users can type `wwas` -> `wá`, `wwaf` -> `wà`.
                            self.cells[idx].ch = if upper { 'W' } else { 'w' };
                            self.standalone_w_idx = None;
                            if self.config.allow_fjzw_consonants && idx == 0 && self.cells.len() == 1
                            {
                                self.has_mark = false;
                            } else {
                                self.finish_undo();
                            }
                            return true;
                        }
                        self.cells[idx].ch = BaseVowel::U.compose(Tone::None, upper);
                        self.cells.push(CharCell {
                            ch: raw_ch,
                            upper: raw_ch.is_uppercase(),
                        });
                        self.finish_undo();
                        return true;
                    }
                    _ => {}
                }
            }
        }
        false
    }

    fn apply_horn_or_breve(&mut self, raw_ch: char, allow_standalone_u_horn: bool) -> bool {
        // Vietnamese `oa` + `w` -> `oă` (e.g., `hoawcj` -> `hoặc`, `xoawns` -> `xoắn`, `thoawts` -> `thoắt`).
        // Must take precedence over horning `o` because `ơa` does not exist in Vietnamese.
        let parts = self.parse_parts();
        let vowel_indices = parts.vowels();
        if vowel_indices.len() >= 2 {
            for win in vowel_indices.windows(2) {
                let (i0, i1) = (win[0], win[1]);
                let b0 = decompose_vowel(self.cells[i0].ch).map(|x| x.0);
                let b1 = decompose_vowel(self.cells[i1].ch).map(|x| x.0);
                if b0 == Some(BaseVowel::O) && matches!(b1, Some(BaseVowel::A | BaseVowel::ACirc)) {
                    let upper = self.cells[i1].upper;
                    self.cells[i1].ch = BaseVowel::ABreve.compose(Tone::None, upper);
                    self.has_mark = true;
                    return true;
                }
                if b0 == Some(BaseVowel::O) && b1 == Some(BaseVowel::ABreve) {
                    let upper = self.cells[i1].upper;
                    self.cells[i1].ch = BaseVowel::A.compose(Tone::None, upper);
                    self.cells.push(CharCell {
                        ch: raw_ch,
                        upper: raw_ch.is_uppercase(),
                    });
                    self.finish_undo();
                    return true;
                }
            }
        }
        if self.apply_horn_only(raw_ch) {
            return true;
        }
        if self.apply_breve_only(raw_ch) {
            return true;
        }
        // Telex standalone `w` -> `ư` (e.g., `w` -> `ư`, `tw` -> `tư`, `nhw` -> `như`,
        // `giw` -> `giư` -> `giữ`/`giữa`/`giường`).
        // Exclude `qu` because `quư` does not exist in Vietnamese (`quw` stays `quw`).
        if allow_standalone_u_horn {
            let parts = self.parse_parts();
            let is_bare_gi = self.cells.len() == 2
                && self.cells[0].ch.eq_ignore_ascii_case(&'g')
                && self.cells[1].ch.eq_ignore_ascii_case(&'i')
                && self.tone == Tone::None;
            if is_bare_gi
                || (parts.vowels().is_empty()
                    && parts.coda().is_empty()
                    && parts.initial() != "qu"
                    && is_valid_initial_with_opts(parts.initial(), self.config.allow_fjzw_consonants))
            {
                let upper = raw_ch.is_uppercase();
                let idx = self.cells.len();
                self.cells.push(CharCell {
                    ch: BaseVowel::UHorn.compose(Tone::None, upper),
                    upper,
                });
                self.standalone_w_idx = Some(idx);
                self.has_mark = true;
                return true;
            }
        }
        false
    }

    /// Normalize `uơ` / `ưo` -> `ươ` automatically when coda or a 3rd vowel follows
    /// (e.g. `n`, `ư`, `o`, `c` -> `nươc`; `th`, `u`, `ơ`, `n` -> `thươn`; `ng`, `u`, `ơ`, `i` -> `ngươi`).
    fn normalize_u_o_horn(&mut self) {
        let parts = self.parse_parts();
        let vowel_indices = parts.vowels();
        let coda = parts.coda();
        if vowel_indices.len() >= 2 && (!coda.is_empty() || vowel_indices.len() == 3) {
            let i0 = vowel_indices[0];
            let i1 = vowel_indices[1];
            let b0 = decompose_vowel(self.cells[i0].ch).map(|x| x.0);
            let b1 = decompose_vowel(self.cells[i1].ch).map(|x| x.0);
            if b0 == Some(BaseVowel::UHorn) && b1 == Some(BaseVowel::O) {
                let u1 = self.cells[i1].upper;
                self.cells[i1].ch = BaseVowel::OHorn.compose(Tone::None, u1);
            } else if b0 == Some(BaseVowel::U) && b1 == Some(BaseVowel::OHorn) {
                let u0 = self.cells[i0].upper;
                self.cells[i0].ch = BaseVowel::UHorn.compose(Tone::None, u0);
            }
        }
    }

    /// Zero-allocation split of `cells` into stack-stored `(initial, vowel_indices, coda)`.
    fn parse_parts(&self) -> ParsedParts {
        let mut parts = ParsedParts::new();

        let n = self.cells.len();
        let mut i = 0;

        // Special initials: `qu` (when followed by another vowel) and `gi` (when followed by another vowel)
        if n >= 2 {
            let c0 = self.cells[0].ch.to_ascii_lowercase();
            let c1 = self.cells[1].ch.to_ascii_lowercase();
            if c0 == 'q' && c1 == 'u' {
                parts.push_initial_str("qu");
                i = 2;
            } else if c0 == 'g' && c1 == 'i' {
                let next_is_vowel = n >= 3 && decompose_vowel(self.cells[2].ch).is_some();
                if next_is_vowel {
                    parts.push_initial_str("gi");
                    i = 2;
                } else {
                    parts.push_initial_char('g');
                    i = 1;
                }
            }
        }

        // Remaining initial consonants
        while i < n && decompose_vowel(self.cells[i].ch).is_none() {
            if self.cells[i].ch == 'đ' || self.cells[i].ch == 'Đ' {
                parts.push_initial_char('đ');
            } else {
                parts.push_initial_char(self.cells[i].ch.to_ascii_lowercase());
            }
            i += 1;
        }

        // Vowel nucleus
        while i < n && decompose_vowel(self.cells[i].ch).is_some() {
            parts.push_vowel(i);
            i += 1;
        }

        // Coda
        while i < n {
            parts.push_coda_char(self.cells[i].ch.to_ascii_lowercase());
            i += 1;
        }

        parts
    }

    fn validate_syllable(&self, is_final: bool) -> bool {
        let parts = self.parse_parts();
        let initial = parts.initial();
        let vowel_indices = parts.vowels();
        let coda = parts.coda();
        if !is_valid_initial_with_opts(initial, self.config.allow_fjzw_consonants)
            || !is_valid_coda(coda)
        {
            return false;
        }
        // Any remaining non-coda trailing characters after a second vowel block -> invalid
        let expected_len = parts.initial_chars + vowel_indices.len() + parts.coda_chars;
        if expected_len != self.cells.len() {
            return false;
        }
        let mut bases = [BaseVowel::A; 12];
        let mut base_len = 0usize;
        for &idx in vowel_indices {
            if let Some((b, _, _)) = decompose_vowel(self.cells[idx].ch) {
                bases[base_len] = b;
                base_len += 1;
            }
        }
        let active_vi_mark = self.tone != Tone::None || self.has_structural_cell_mark();
        is_plausible_vietnamese_with_opts(
            initial,
            &bases[..base_len],
            coda,
            self.tone,
            active_vi_mark,
            is_final,
            self.config.allow_fjzw_consonants,
        )
    }

    /// Determine which index in `self.cells` receives `self.tone`.
    fn tone_target_index(&self, vowel_indices: &[usize], coda: &str) -> Option<usize> {
        if vowel_indices.is_empty() {
            return None;
        }
        if vowel_indices.len() == 1 {
            return Some(vowel_indices[0]);
        }

        let mut bases = [BaseVowel::A; 12];
        let mut base_len = 0usize;
        for &idx in vowel_indices {
            if let Some((b, _, _)) = decompose_vowel(self.cells[idx].ch) {
                bases[base_len] = b;
                base_len += 1;
            }
        }
        let bases = &bases[..base_len];

        // Priority 1: `ê` or `ơ` always carries the tone (e.g., `tiếng`, `nước`, `tươi`, `thuyền`, `thuở`)
        for (pos, &b) in bases.iter().enumerate() {
            if matches!(b, BaseVowel::ECirc | BaseVowel::OHorn) {
                return Some(vowel_indices[pos]);
            }
        }
        // Priority 1b: `ă`, `â`, or `ô` carries the tone over plain glides (e.g., `hoặ`, `muố`, `tuấ`, `cầu`, `tôi`)
        for (pos, &b) in bases.iter().enumerate() {
            if matches!(b, BaseVowel::ABreve | BaseVowel::ACirc | BaseVowel::OCirc) {
                return Some(vowel_indices[pos]);
            }
        }

        // Priority 2: 3-vowel triphthongs -> middle vowel
        if vowel_indices.len() >= 3 {
            return Some(vowel_indices[1]);
        }

        // Priority 3: 2 vowels with coda -> 2nd vowel (toán, hoàng, khuất, tuyến)
        if !coda.is_empty() {
            return Some(vowel_indices[1]);
        }

        // Priority 4: 2 vowels, open syllable
        let is_oa_oe_uy = matches!(
            (bases[0], bases[1]),
            (BaseVowel::O, BaseVowel::A)
                | (BaseVowel::O, BaseVowel::E)
                | (BaseVowel::U, BaseVowel::Y)
        );
        if is_oa_oe_uy {
            match self.config.tone_style {
                ToneStyle::Modern => Some(vowel_indices[1]),
                ToneStyle::Classic => Some(vowel_indices[0]),
            }
        } else {
            Some(vowel_indices[0])
        }
    }

    fn render_cells(&self) -> String {
        let parts = self.parse_parts();
        let target = if self.tone != Tone::None {
            self.tone_target_index(parts.vowels(), parts.coda())
        } else {
            None
        };

        let mut out = String::with_capacity(self.cells.len() * 2);
        for (idx, cell) in self.cells.iter().enumerate() {
            if Some(idx) == target
                && let Some((base, _, upper)) = decompose_vowel(cell.ch)
            {
                out.push(base.compose(self.tone, upper));
                continue;
            }
            out.push(cell.ch);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_word(engine: &mut TypingEngine, input: &str) -> String {
        engine.reset();
        for ch in input.chars() {
            engine.push_char(ch);
        }
        engine.commit()
    }

    #[test]
    fn telex_basic_vietnamese() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        assert_eq!(type_word(&mut eng, "tieengs"), "tiếng");
        assert_eq!(type_word(&mut eng, "Vieetj"), "Việt");
        assert_eq!(type_word(&mut eng, "dduwowcj"), "được");
        assert_eq!(type_word(&mut eng, "dduowcj"), "được");
        assert_eq!(type_word(&mut eng, "nuowcs"), "nước");
        assert_eq!(type_word(&mut eng, "hoaf"), "hoà");
        assert_eq!(type_word(&mut eng, "thuys"), "thuý");
        assert_eq!(type_word(&mut eng, "giar"), "giả");
        assert_eq!(type_word(&mut eng, "gif"), "gì");
        assert_eq!(type_word(&mut eng, "quas"), "quá");
        assert_eq!(type_word(&mut eng, "nguwowif"), "người");
        assert_eq!(type_word(&mut eng, "truwowngf"), "trường");
        assert_eq!(type_word(&mut eng, "nhw"), "như");
    }

    #[test]
    fn telex_classic_tone_style() {
        let mut eng = TypingEngine::new(EngineConfig {
            tone_style: ToneStyle::Classic,
            ..Default::default()
        });
        assert_eq!(type_word(&mut eng, "hoaf"), "hòa");
        assert_eq!(type_word(&mut eng, "thuys"), "thúy");
    }

    #[test]
    fn telex_auto_restore_english() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        assert_eq!(type_word(&mut eng, "world"), "world");
        assert_eq!(type_word(&mut eng, "software"), "software");
        assert_eq!(type_word(&mut eng, "system"), "system");
        assert_eq!(type_word(&mut eng, "windows"), "windows");
        assert_eq!(type_word(&mut eng, "telex"), "telex");
        assert_eq!(type_word(&mut eng, "struct"), "struct");
        assert_eq!(type_word(&mut eng, "async"), "async");
        assert_eq!(type_word(&mut eng, "function"), "function");
        assert_eq!(type_word(&mut eng, "test"), "test");
        assert_eq!(type_word(&mut eng, "loop"), "loop");
        assert_eq!(type_word(&mut eng, "root"), "root");
        assert_eq!(type_word(&mut eng, "post"), "post");
        assert_eq!(type_word(&mut eng, "box"), "box");
        assert_eq!(type_word(&mut eng, "keep"), "keep");
        assert_eq!(type_word(&mut eng, "text"), "text");
        assert_eq!(type_word(&mut eng, "next"), "next");
        assert_eq!(type_word(&mut eng, "left"), "left");
        assert_eq!(type_word(&mut eng, "soft"), "soft");
        assert_eq!(type_word(&mut eng, "sort"), "sort");
        assert_eq!(type_word(&mut eng, "port"), "port");
    }

    #[test]
    fn telex_double_tap_undo_never_duplicates_key() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        assert_eq!(type_word(&mut eng, "texxt"), "text");
        assert_eq!(type_word(&mut eng, "ass"), "as");
        assert_eq!(type_word(&mut eng, "ddd"), "dd");
        assert_eq!(type_word(&mut eng, "aaa"), "aa");
        assert_eq!(type_word(&mut eng, "eee"), "ee");
        assert_eq!(type_word(&mut eng, "ooo"), "oo");
        assert_eq!(type_word(&mut eng, "ww"), "w");
        assert_eq!(type_word(&mut eng, "uww"), "uw");
        assert_eq!(type_word(&mut eng, "aww"), "aw");
        assert_eq!(type_word(&mut eng, "oww"), "ow");
        assert_eq!(type_word(&mut eng, "russt"), "rust");
    }

    #[test]
    fn telex_live_restore_on_stop_coda_before_space() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        for ch in "text".chars() {
            eng.push_char(ch);
        }
        // Immediately restored to "text" while typing (without needing Space!)
        assert_eq!(eng.current_text(), "text");

        eng.reset();
        for ch in "next".chars() {
            eng.push_char(ch);
        }
        assert_eq!(eng.current_text(), "next");
    }

    #[test]
    fn vni_basic_vietnamese() {
        let mut eng = TypingEngine::new(EngineConfig {
            method: InputMethod::Vni,
            ..Default::default()
        });
        assert_eq!(type_word(&mut eng, "tie6ng1"), "tiếng");
        assert_eq!(type_word(&mut eng, "d9uo7c5"), "được");
        assert_eq!(type_word(&mut eng, "Vie6t5"), "Việt");
        assert_eq!(type_word(&mut eng, "a8n"), "ăn");
    }

    #[test]
    fn regression_audit_fixes_core_engine_and_config() {
        // 1. Free-order Telex & end-of-word VNI `ưu` + undo
        let mut telex = TypingEngine::new(EngineConfig::default());
        for (inp, exp) in [
            ("cuuws", "cứu"), ("cuusw", "cứu"), ("luuw", "lưu"), ("luuwj", "lựu"),
            ("muuw", "mưu"), ("huuwx", "hữu"), ("suuwr", "sửu"), ("cuuwr", "cửu"),
            ("tuuwj", "tựu"), ("truuwf", "trừu"), ("cuwuw", "cuuw"),
        ] {
            assert_eq!(type_word(&mut telex, inp), exp, "Telex ưu failed on {inp}");
        }
        let mut vni = TypingEngine::new(EngineConfig {
            method: InputMethod::Vni,
            ..Default::default()
        });
        for (inp, exp) in [
            ("cuu71", "cứu"), ("cuu17", "cứu"), ("luu7", "lưu"), ("luu75", "lựu"),
            ("muu7", "mưu"), ("huu74", "hữu"), ("suu73", "sửu"), ("cu7u7", "cuu7"),
        ] {
            assert_eq!(type_word(&mut vni, inp), exp, "VNI ưu failed on {inp}");
        }

        // 2. Missing transitional clusters (`eu`, `ieu`, `yeu`, `uu`) free-order tone before diacritic
        for (inp, exp) in [
            ("neuse", "nếu"), ("leufe", "lều"), ("pheuxe", "phễu"), ("deufed", "đều"),
            ("nhieufe", "nhiều"), ("chieufe", "chiều"), ("lieuje", "liệu"),
            ("hieuse", "hiếu"), ("yeuse", "yếu"), ("gieuxe", "giễu"),
        ] {
            assert_eq!(type_word(&mut telex, inp), exp, "Telex transitional failed on {inp}");
        }
        for (inp, exp) in [
            ("neu16", "nếu"), ("leu26", "lều"), ("deu269", "đều"),
            ("nhieu26", "nhiều"), ("chieu26", "chiều"), ("hieu16", "hiếu"), ("yeu16", "yếu"),
        ] {
            assert_eq!(type_word(&mut vni, inp), exp, "VNI transitional failed on {inp}");
        }

        // 3. Backspace raw sync & standalone_w_idx reset
        let type_bs = |eng: &mut TypingEngine, seq: &str| {
            eng.reset();
            for ch in seq.chars() {
                if ch == '<' {
                    eng.backspace();
                } else {
                    eng.push_char(ch);
                }
            }
            eng.commit()
        };
        assert_eq!(type_bs(&mut telex, "tw<uww"), "tuw");
        assert_eq!(type_bs(&mut telex, "hoas<tf"), "hotf");
        assert!(!type_bs(&mut telex, "tieengs<k").contains('g'));
        assert!(!type_bs(&mut telex, "dduwowcj<<ak").contains('o'));

        // 4. Hybrid undo_locked words auto-restore instead of keeping stray Vietnamese marks
        for w in ["dduff", "mooff", "teeff", "waff", "swiff"] {
            assert_eq!(type_word(&mut telex, w), w, "Hybrid undo_locked failed on {w}");
        }

        // 5. Short vowels ă/â without coda & open-only `ưa` + coda restore cleanly
        for w in ["baa", "haa", "maw", "caw", "paw", "taw", "baws", "caaf", "swang", "twan"] {
            assert_eq!(type_word(&mut telex, w), w, "Phonotactics failed on {w}");
        }
        assert_eq!(type_word(&mut telex, "aw"), "ă");
        assert_eq!(type_word(&mut telex, "aa"), "â");

        // 6. Core everyday Vietnamese words no longer hijacked by english_dict
        for (inp, exp) in [
            ("sex", "sẽ"), ("vex", "vẽ"), ("queen", "quên"), ("sow", "sơ"),
            ("sown", "sơn"), ("tow", "tơ"), ("vow", "vơ"), ("lawn", "lăn"),
            ("too", "tô"), ("tee", "tê"), ("tree", "trê"), ("beer", "bể"),
            ("roof", "rồ"), ("noon", "nôn"), ("seen", "sên"), ("chaos", "cháo"),
            ("chair", "chải"), ("hair", "hải"), ("sir", "sỉ"),
        ] {
            assert_eq!(type_word(&mut telex, inp), exp, "Vietnamese word hijacked: {inp}");
        }

        // 7. Quick Telex bare `gg` and `tty` stay English while `ggaf` -> `già` works
        let mut qt = TypingEngine::new(EngineConfig {
            quick_telex: true,
            ..Default::default()
        });
        assert_eq!(type_word(&mut qt, "gg"), "gg");
        assert_eq!(type_word(&mut qt, "GG"), "GG");
        assert_eq!(type_word(&mut qt, "tty"), "tty");
        assert_eq!(type_word(&mut qt, "ggaf"), "già");

        // 8. Unicode case-insensitive macro expansion
        let mut cfg = config::AppConfig::default();
        cfg.macros.insert("đc".into(), "được".into());
        assert_eq!(cfg.expand_macro("đc").as_deref(), Some("được"));
        assert_eq!(cfg.expand_macro("Đc").as_deref(), Some("Được"));
        assert_eq!(cfg.expand_macro("ĐC").as_deref(), Some("ĐƯỢC"));

        // 9. Telex `z` & VNI `0` tone removal on stop-coda words must NOT revert to raw (`matsz`/`cat10`),
        //    while English/Rust tokens like `usize` still auto-restore cleanly.
        for (inp, exp) in [
            ("matsz", "mat"),
            ("hocjz", "hoc"),
            ("cachsz", "cach"),
            ("tepsz", "tep"),
            ("hoasz", "hoa"),
            ("usize", "usize"),
        ] {
            assert_eq!(type_word(&mut telex, inp), exp, "Telex z tone-clear failed on {inp}");
        }
        for (inp, exp) in [("cat10", "cat"), ("hoc50", "hoc"), ("hoa10", "hoa")] {
            assert_eq!(type_word(&mut vni, inp), exp, "VNI 0 tone-clear failed on {inp}");
        }
    }

    #[test]
    fn hydrate_and_push_preserves_ascii_raw_for_undo_and_restore() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        let out = eng.hydrate_and_push("mà", 's').expect("must transform mà+s");
        assert_eq!(out.text, "má");
        assert!(
            eng.raw_string().is_ascii(),
            "hydrated raw buffer leaked non-ASCII: {:?}",
            eng.raw_string()
        );
        let undo = eng.push_char('s');
        assert_eq!(undo.text, "mas");
        assert!(eng.raw_string().is_ascii());

        eng.reset_all();
        assert_eq!(eng.hydrate_and_push("cô", 'f').unwrap().text, "cồ");
        assert_eq!(eng.push_char('n').text, "cồn");
        assert_eq!(eng.commit(), "cồn");
    }

    #[test]
    fn esc_restore_raw_only_triggers_on_transformed_words() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        for ch in "vieetj".chars() {
            eng.push_char(ch);
        }
        assert_eq!(eng.current_text(), "việt");
        assert!(eng.has_transformation());
        assert_eq!(eng.restore_raw().as_deref(), Some("vieetj"));
        assert_eq!(eng.current_text(), "vieetj");
        assert!(!eng.has_transformation());

        // Plain ASCII word without Vietnamese marks must NOT claim transformation (so Esc passes through)
        eng.reset_all();
        for ch in "hello".chars() {
            eng.push_char(ch);
        }
        assert!(!eng.has_transformation());
        assert_eq!(eng.restore_raw(), None);
    }

    #[test]
    fn hydrate_and_push_re_edits_vietnamese_words_overlapping_english_dict_while_guarding_plurals() {
        let mut eng = TypingEngine::new(EngineConfig::default());
        for (prev, ch, expected) in [
            ("sang", 's', "sáng"),
            ("song", 's', "sóng"),
            ("tan", 'f', "tàn"),
            ("ten", 'e', "tên"),
            ("van", 'w', "văn"),
            ("rut", 's', "rút"),
            ("rung", 'f', "rùng"),
            ("the", 'e', "thê"),
        ] {
            eng.reset_all();
            assert_eq!(
                eng.hydrate_and_push(prev, ch).map(|o| o.text).as_deref(),
                Some(expected),
                "failed to re-edit {prev}+{ch} -> {expected}"
            );
        }

        // English plurals in english_dict must NOT be corrupted by re-hydration
        for (prev, ch) in [("test", 's'), ("loop", 's'), ("window", 's'), ("post", 's')] {
            eng.reset_all();
            assert_eq!(
                eng.hydrate_and_push(prev, ch),
                None,
                "english plural {prev}+{ch} was wrongly re-hydrated"
            );
        }
    }

    #[test]
    fn simple_telex_keeps_standalone_w_and_brackets_literal_while_converting_vietnamese() {
        let mut st = TypingEngine::new(EngineConfig {
            method: InputMethod::SimpleTelex,
            bracket_shortcuts: true,
            ..Default::default()
        });
        assert_eq!(type_word(&mut st, "w"), "w");
        assert_eq!(type_word(&mut st, "win"), "win");
        assert_eq!(type_word(&mut st, "web"), "web");
        assert_eq!(type_word(&mut st, "www"), "www");
        assert_eq!(type_word(&mut st, "[a]"), "[a]");
        // Full Vietnamese diacritics with vowel+w / double vowels / dd still work cleanly
        assert_eq!(type_word(&mut st, "tieengs"), "tiếng");
        assert_eq!(type_word(&mut st, "vieetj"), "việt");
        assert_eq!(type_word(&mut st, "dduocjw"), "được");
        assert_eq!(type_word(&mut st, "nawngs"), "nắng");
        assert_eq!(type_word(&mut st, "nhuw"), "như");
    }

    #[test]
    fn explorer_address_bar_paths_filenames_and_search_wildcards() {
        let mut eng = TypingEngine::new(EngineConfig {
            method: InputMethod::SimpleTelex,
            ..Default::default()
        });

        let type_sentence = |e: &mut TypingEngine, seq: &str| -> String {
            e.reset_all();
            let mut out = String::new();
            for ch in seq.chars() {
                let is_word = ch.is_ascii_alphabetic();
                if is_word {
                    e.push_char(ch);
                } else {
                    out.push_str(&e.commit_with_boundary(ch));
                    out.push(ch);
                }
            }
            out.push_str(&e.commit());
            out
        };

        // 1. Windows Explorer Address Bar local, UNC, env-var & shell URI paths
        for path in [
            r"C:\Users\Admin\Documents\world",
            r"C:\Program Files\UltiKey",
            r"D:\UltiKey\crates\ultikey-tsf\src\text_service.rs",
            r"\\192.168.1.10\share\backup_2026",
            r"C:\Windows\System32\drivers",
            r"%APPDATA%\UltiKey",
            "shell:startup",
            "shell:desktop",
        ] {
            assert_eq!(
                type_sentence(&mut eng, path),
                path,
                "Explorer path was corrupted: {path}"
            );
        }

        // 2. Explorer Search wildcards, dotfiles & filenames with extensions stay intact
        for query in [
            "*.docx",
            "*.pdf",
            "*.exe",
            "*.tar",
            "*.rar",
            "*.iso",
            "*.css",
            ".gitignore",
            ".env",
            "report_2026.xlsx",
            "anh_01.png",
        ] {
            assert_eq!(
                type_sentence(&mut eng, query),
                query,
                "Explorer filename/search query was corrupted: {query}"
            );
        }

        // 3. Prose after period with space or uppercase still stays Vietnamese
        assert_eq!(
            type_sentence(&mut eng, "Xin chaof. Hoom nay"),
            "Xin chào. Hôm nay"
        );
        assert_eq!(
            type_sentence(&mut eng, "Xin chaof.Tooi"),
            "Xin chào.Tôi"
        );

        // 4. Vietnamese folder/file names with spaces, uppercase, digits, and parentheses
        assert_eq!(
            type_sentence(&mut eng, "Thuw mujc mowis (1)"),
            "Thư mục mới (1)"
        );
        assert_eq!(
            type_sentence(&mut eng, "Baos caos 2026"),
            "Báo cáo 2026"
        );
        assert_eq!(
            type_sentence(&mut eng, "Duwj Ans - Nhaps"),
            "Dự Án - Nháp"
        );
        assert_eq!(type_sentence(&mut eng, "Zalo Alo"), "Zalo Alo");

        // 5. Universal numbered dot prefixes & leading `@` (works everywhere without breaking extensions/emails)
        assert_eq!(type_sentence(&mut eng, "01.taif lieeuj"), "01.tài liệu");
        assert_eq!(type_sentence(&mut eng, "1.baos caos"), "1.báo cáo");
        assert_eq!(type_sentence(&mut eng, "1.2.kees hoachj"), "1.2.kế hoạch");
        assert_eq!(
            type_sentence(&mut eng, "2026.12.toongr keets"),
            "2026.12.tổng kết"
        );
        assert_eq!(type_sentence(&mut eng, "@Taif lieeuj"), "@Tài liệu");
        assert_eq!(type_sentence(&mut eng, "@nhaps"), "@nháp");
        // Colliding extensions after digits & emails still stay exact ASCII
        for raw in ["1.rar", "01.gif", "2.exe", "1.tar", "admin@bar.com"] {
            assert_eq!(type_sentence(&mut eng, raw), raw, "corrupted {raw}");
        }

        // 6. Shell folder/file rename mode (`filename_mode = true`): underscore prefixes/separators
        //    and digit+Uppercase prefixes work natively while English folder names still auto-restore
        eng.set_filename_mode(true);
        for (inp, exp) in [
            ("_Taif lieeuj", "_Tài liệu"),
            ("__Duwj ans", "__Dự án"),
            ("01_Baos caos", "01_Báo cáo"),
            ("01_taif_lieeuj", "01_tài_liệu"),
            ("Thuw_mujc_mowis", "Thư_mục_mới"),
            ("Baos_caos_2026", "Báo_cáo_2026"),
            ("2026Baos", "2026Báo"),
            ("01Duwj", "01Dự"),
            ("01.baos caos", "01.báo cáo"),
            ("my_project", "my_project"),
            ("test_folder", "test_folder"),
            ("new_folder", "new_folder"),
            ("report_2026.xlsx", "report_2026.xlsx"),
            ("anh_01.png", "anh_01.png"),
            ("0xDEAD", "0xDEAD"),
            ("100ms", "100ms"),
            ("4k", "4k"),
        ] {
            assert_eq!(
                type_sentence(&mut eng, inp),
                exp,
                "filename_mode failed on {inp}"
            );
        }
        eng.set_filename_mode(false);
    }

    #[test]
    fn allow_fjzw_consonants_toggle_controls_spellcheck_initials() {
        let mut strict = TypingEngine::new(EngineConfig {
            method: InputMethod::Telex,
            allow_fjzw_consonants: false,
            ..Default::default()
        });
        assert_eq!(type_word(&mut strict, "fas"), "fas");
        assert_eq!(type_word(&mut strict, "jowf"), "jowf");
        assert_eq!(type_word(&mut strict, "zoos"), "zoos");
        // Default strict mode: `ww` undo locks the word so `wwas` stays `was`
        assert_eq!(type_word(&mut strict, "wwas"), "was");

        let mut lax = TypingEngine::new(EngineConfig {
            method: InputMethod::Telex,
            allow_fjzw_consonants: true,
            ..Default::default()
        });
        assert_eq!(type_word(&mut lax, "fas"), "fá");
        assert_eq!(type_word(&mut lax, "jowf"), "jờ");
        assert_eq!(type_word(&mut lax, "zoos"), "zố");
        assert_eq!(type_word(&mut lax, "zootj"), "zột");
        // Full Telex `ww` initial unlock: `wwas` -> `wá`, `wwaf` -> `wà`, `WWAS` -> `WÁ`,
        // while English `was` stays protected by dict and `uwas` -> `ứa` works cleanly.
        assert_eq!(type_word(&mut lax, "wwas"), "wá");
        assert_eq!(type_word(&mut lax, "wwaf"), "wà");
        assert_eq!(type_word(&mut lax, "WWAS"), "WÁ");
        assert_eq!(type_word(&mut lax, "was"), "was");
        assert_eq!(type_word(&mut lax, "uwas"), "ứa");

        // VNI mode with f, j, w, z initials
        let mut vni_lax = TypingEngine::new(EngineConfig {
            method: InputMethod::Vni,
            allow_fjzw_consonants: true,
            ..Default::default()
        });
        assert_eq!(type_word(&mut vni_lax, "fa1"), "fá");
        assert_eq!(type_word(&mut vni_lax, "ja2"), "jà");
        assert_eq!(type_word(&mut vni_lax, "wa1"), "wá");
        assert_eq!(type_word(&mut vni_lax, "zo6"), "zô");
    }
}
