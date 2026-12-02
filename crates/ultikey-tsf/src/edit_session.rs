// Rust | crates/ultikey-tsf/src/edit_session.rs | Minimal zero-overhead TSF ITfEditSession

use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::UI::TextServices::{
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfComposition, ITfCompositionSink, ITfContext,
    ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection, ITfRange,
    TF_AE_NONE, TF_ANCHOR_END, TF_DEFAULT_SELECTION, TF_IAS_QUERYONLY, TF_SELECTION,
    TF_SELECTIONSTYLE,
};
use windows_core::{BOOL, Interface, Result, implement};

pub struct CompositionSlot {
    pub composition: Option<ITfComposition>,
    /// Tracks text already committed directly in no-underline mode for minimal UTF-16 diff edits.
    pub direct_text: String,
}

impl CompositionSlot {
    pub fn new() -> Self {
        Self {
            composition: None,
            direct_text: String::new(),
        }
    }

    pub fn clear(&mut self) {
        self.composition = None;
        self.direct_text.clear();
    }
}

pub enum EditOp {
    UpdateComposition {
        text: String,
        underline: bool,
        stale: Rc<RefCell<bool>>,
    },
    CommitAndEnd {
        final_text: String,
    },
    EndCompositionOnly,
    InsertDirect {
        text: String,
    },
    CancelComposition,
    ReadSurroundingWord {
        out: Rc<RefCell<Option<String>>>,
    },
    ReplacePrevAndStartComposition {
        replace_utf16_len: i32,
        text: String,
        underline: bool,
        applied: Rc<RefCell<bool>>,
    },
}

#[implement(ITfEditSession)]
pub struct UltiKeyEditSession {
    context: ITfContext,
    sink: ITfCompositionSink,
    slot: Rc<RefCell<CompositionSlot>>,
    op: EditOp,
}

impl UltiKeyEditSession {
    pub fn create(
        context: ITfContext,
        sink: ITfCompositionSink,
        slot: Rc<RefCell<CompositionSlot>>,
        op: EditOp,
    ) -> ITfEditSession {
        Self {
            context,
            sink,
            slot,
            op,
        }
        .into()
    }
}

impl ITfEditSession_Impl for UltiKeyEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        match &self.op {
            EditOp::UpdateComposition {
                text,
                underline,
                stale,
            } => self.do_update_composition(ec, text, *underline, stale),
            EditOp::CommitAndEnd { final_text } => self.do_commit_and_end(ec, final_text),
            EditOp::EndCompositionOnly => self.do_end_composition_only(ec),
            EditOp::InsertDirect { text } => self.do_insert_direct(ec, text),
            EditOp::CancelComposition => self.do_cancel_composition(ec),
            EditOp::ReadSurroundingWord { out } => self.do_read_surrounding_word(ec, out),
            EditOp::ReplacePrevAndStartComposition {
                replace_utf16_len,
                text,
                underline,
                applied,
            } => self.do_replace_prev_and_start(ec, *replace_utf16_len, text, *underline, applied),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionClearState {
    /// Selection was non-empty and has been explicitly deleted + collapsed.
    ClearedNonEmpty,
    /// Selection was queried and confirmed already empty (safe to use `TF_IAS_QUERYONLY`).
    AlreadyEmpty,
    /// Host did not return a readable selection (fall back to zero-flag `InsertTextAtSelection`).
    Unknown,
}

impl UltiKeyEditSession_Impl {
    fn clear_non_empty_selection(&self, ec: u32) -> SelectionClearState {
        let mut sels = [TF_SELECTION {
            range: std::mem::ManuallyDrop::new(None),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: BOOL(0),
            },
        }];
        let mut fetched = 0u32;
        let res = unsafe {
            self.context
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sels, &mut fetched)
        };
        let range_opt = unsafe { std::mem::ManuallyDrop::take(&mut sels[0].range) };
        if res.is_err() || fetched == 0 {
            return SelectionClearState::Unknown;
        }
        let Some(sel_range) = range_opt else {
            return SelectionClearState::Unknown;
        };
        let Ok(empty_flag) = (unsafe { sel_range.IsEmpty(ec) }) else {
            return SelectionClearState::Unknown;
        };
        if empty_flag.as_bool() {
            return SelectionClearState::AlreadyEmpty;
        }
        unsafe {
            let _ = sel_range.SetText(ec, 0, &[]);
        }
        let _ = self.set_caret_at_range_end(ec, &sel_range);
        SelectionClearState::ClearedNonEmpty
    }

    fn ensure_composition(&self, ec: u32) -> Result<ITfComposition> {
        if let Some(comp) = self.slot.borrow().composition.clone() {
            return Ok(comp);
        }

        // Delete any active selection (e.g. F2 rename, Ctrl+A, mouse highlight) before opening
        // a composition. When selection is already empty (normal typing), keep `TF_IAS_QUERYONLY`
        // so Chrome/Word/Excel/Notion never receive a spurious empty document mutation per word.
        let sel_state = self.clear_non_empty_selection(ec);

        let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
        let range = unsafe {
            match sel_state {
                SelectionClearState::AlreadyEmpty => {
                    insert_at_sel.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?
                }
                SelectionClearState::ClearedNonEmpty | SelectionClearState::Unknown => {
                    insert_at_sel
                        .InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &[])
                        .or_else(|_| {
                            insert_at_sel.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])
                        })?
                }
            }
        };
        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let comp = unsafe { ctx_comp.StartComposition(ec, &range, &self.sink)? };

        self.slot.borrow_mut().composition = Some(comp.clone());
        Ok(comp)
    }

    fn set_caret_at_range_end(&self, ec: u32, range: &ITfRange) -> Result<()> {
        let caret_range = unsafe { range.Clone()? };
        unsafe {
            caret_range.Collapse(ec, TF_ANCHOR_END)?;
            let mut sels = [TF_SELECTION {
                range: std::mem::ManuallyDrop::new(Some(caret_range)),
                style: TF_SELECTIONSTYLE {
                    ase: TF_AE_NONE,
                    fInterimChar: BOOL(0),
                },
            }];
            let res = self.context.SetSelection(ec, &sels);
            std::mem::ManuallyDrop::drop(&mut sels[0].range);
            res
        }
    }

    /// Verify that the text immediately preceding the collapsed caret still matches `expected`
    /// in no-underline mode (detects mid-word mouse clicks within the same control so we never
    /// overwrite unrelated text at a relocated cursor).
    fn verify_direct_caret_matches(&self, ec: u32, expected: &str) -> bool {
        if expected.is_empty() {
            return true;
        }
        let expected_u16: Vec<u16> = expected.encode_utf16().collect();
        let Ok(Some(caret)) = self.get_collapsed_caret_range(ec) else {
            return false;
        };
        let Ok(probe) = (unsafe { caret.Clone() }) else {
            return true;
        };
        let want_shift = -(expected_u16.len() as i32);
        let mut shifted = 0i32;
        if unsafe { probe.ShiftStart(ec, want_shift, &mut shifted, std::ptr::null()) }.is_err()
            || shifted != want_shift
        {
            return false;
        }
        let mut buf = vec![0u16; expected_u16.len() + 2];
        let mut got = 0u32;
        if unsafe { probe.GetText(ec, 0, &mut buf, &mut got) }.is_ok() {
            return &buf[..got as usize] == expected_u16.as_slice();
        }
        true
    }

    /// Atomically replace `delete_utf16_len` UTF-16 code units before the caret with `insert_u16`
    /// and leave NO open `ITfComposition` (zero underline in Chrome, Electron, Word, Notepad, Explorer).
    fn do_replace_suffix_atomic(
        &self,
        ec: u32,
        delete_utf16_len: i32,
        insert_u16: &[u16],
        clear_sel_before_insert: bool,
    ) -> Result<bool> {
        if delete_utf16_len <= 0 {
            if insert_u16.is_empty() {
                return Ok(true);
            }
            if clear_sel_before_insert {
                self.clear_non_empty_selection(ec);
            }
            let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
            let range = unsafe {
                insert_at_sel.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), insert_u16)?
            };
            self.set_caret_at_range_end(ec, &range)?;
            return Ok(true);
        }

        let Some(caret) = self.get_collapsed_caret_range(ec)? else {
            return Ok(false);
        };
        let word_range = unsafe { caret.Clone()? };
        let mut shifted = 0i32;
        unsafe {
            word_range.ShiftStart(ec, -delete_utf16_len, &mut shifted, std::ptr::null())?;
        }
        if shifted != -delete_utf16_len {
            return Ok(false);
        }

        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let comp = unsafe { ctx_comp.StartComposition(ec, &word_range, &self.sink)? };
        let apply_res = (|| -> Result<()> {
            let comp_range = unsafe { comp.GetRange()? };
            unsafe {
                comp_range.SetText(ec, 0, insert_u16)?;
            }
            self.set_caret_at_range_end(ec, &comp_range)
        })();
        let end_res = unsafe { comp.EndComposition(ec) };
        apply_res?;
        end_res?;
        Ok(true)
    }

    fn do_update_composition(
        &self,
        ec: u32,
        text: &str,
        underline: bool,
        stale: &Rc<RefCell<bool>>,
    ) -> Result<()> {
        let has_open_comp = self.slot.borrow().composition.is_some();
        if underline || has_open_comp {
            self.slot.borrow_mut().direct_text.clear();
            let comp = self.ensure_composition(ec)?;
            let range = unsafe { comp.GetRange()? };
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                range.SetText(ec, 0, &wide)?;
            }
            return self.set_caret_at_range_end(ec, &range);
        }

        let prev = self.slot.borrow().direct_text.clone();
        if !prev.is_empty() && !self.verify_direct_caret_matches(ec, &prev) {
            self.slot.borrow_mut().direct_text.clear();
            *stale.borrow_mut() = true;
            return Ok(());
        }
        let (del_len, ins_u16) = compute_utf16_diff(&prev, text);
        let ok = self.do_replace_suffix_atomic(ec, del_len, &ins_u16, prev.is_empty())?;
        if ok {
            self.slot.borrow_mut().direct_text = text.to_string();
        } else {
            self.slot.borrow_mut().direct_text.clear();
            *stale.borrow_mut() = true;
        }
        Ok(())
    }

    fn do_commit_and_end(&self, ec: u32, final_text: &str) -> Result<()> {
        let (comp_opt, prev_direct) = {
            let mut slot = self.slot.borrow_mut();
            (slot.composition.take(), std::mem::take(&mut slot.direct_text))
        };
        if let Some(comp) = comp_opt {
            let apply_res = (|| -> Result<()> {
                let range = unsafe { comp.GetRange()? };
                let wide: Vec<u16> = final_text.encode_utf16().collect();
                unsafe {
                    range.SetText(ec, 0, &wide)?;
                }
                self.set_caret_at_range_end(ec, &range)
            })();
            // Always end the composition even if SetText/SetSelection failed so no orphaned
            // open composition ever lingers in the host document.
            let end_res = unsafe { comp.EndComposition(ec) };
            apply_res?;
            end_res?;
        } else if !prev_direct.is_empty() {
            let (del_len, ins_u16) = compute_utf16_diff(&prev_direct, final_text);
            if del_len == 0 && ins_u16.is_empty() {
                return Ok(());
            }
            if del_len > 0 && !self.verify_direct_caret_matches(ec, &prev_direct) {
                return Ok(());
            }
            let _ = self.do_replace_suffix_atomic(ec, del_len, &ins_u16, false)?;
        } else if !final_text.is_empty() {
            // Fallback if host cleared/dropped the composition handle so Space/punctuation & text are never lost.
            self.do_insert_direct(ec, final_text)?;
        }
        Ok(())
    }

    /// Close an open composition handle without altering its already-committed text range.
    fn do_end_composition_only(&self, ec: u32) -> Result<()> {
        let comp_opt = {
            let mut slot = self.slot.borrow_mut();
            slot.direct_text.clear();
            slot.composition.take()
        };
        if let Some(comp) = comp_opt {
            unsafe {
                comp.EndComposition(ec)?;
            }
        }
        Ok(())
    }

    fn do_insert_direct(&self, ec: u32, text: &str) -> Result<()> {
        let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let range = unsafe {
            insert_at_sel.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &wide)?
        };
        self.set_caret_at_range_end(ec, &range)
    }

    fn do_cancel_composition(&self, ec: u32) -> Result<()> {
        let (comp_opt, prev_direct) = {
            let mut slot = self.slot.borrow_mut();
            (slot.composition.take(), std::mem::take(&mut slot.direct_text))
        };
        if let Some(comp) = comp_opt {
            if let Ok(range) = unsafe { comp.GetRange() } {
                unsafe {
                    let _ = range.SetText(ec, 0, &[]);
                }
            }
            unsafe {
                let _ = comp.EndComposition(ec);
            }
        } else if !prev_direct.is_empty() && self.verify_direct_caret_matches(ec, &prev_direct) {
            let del_len = prev_direct.encode_utf16().count() as i32;
            let _ = self.do_replace_suffix_atomic(ec, del_len, &[], false);
        }
        Ok(())
    }

    fn get_collapsed_caret_range(&self, ec: u32) -> Result<Option<ITfRange>> {
        let mut sels = [TF_SELECTION {
            range: std::mem::ManuallyDrop::new(None),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: BOOL(0),
            },
        }];
        let mut fetched = 0u32;
        let res = unsafe {
            self.context
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sels, &mut fetched)
        };
        let range_opt = unsafe { std::mem::ManuallyDrop::take(&mut sels[0].range) };
        if res.is_err() || fetched == 0 {
            return Ok(None);
        }
        let Some(range) = range_opt else {
            return Ok(None);
        };
        let empty = unsafe { range.IsEmpty(ec).unwrap_or(BOOL(0)).as_bool() };
        if !empty {
            return Ok(None);
        }
        Ok(Some(range))
    }

    fn do_read_surrounding_word(&self, ec: u32, out: &Rc<RefCell<Option<String>>>) -> Result<()> {
        let Some(caret) = self.get_collapsed_caret_range(ec)? else {
            return Ok(());
        };
        let probe = unsafe { caret.Clone()? };
        let mut shifted = 0i32;
        if unsafe { probe.ShiftStart(ec, -10, &mut shifted, std::ptr::null()) }.is_err()
            || shifted >= 0
        {
            return Ok(());
        }
        let mut buf = [0u16; 16];
        let mut got = 0u32;
        if unsafe { probe.GetText(ec, 0, &mut buf, &mut got) }.is_err() || got == 0 {
            return Ok(());
        }
        let s = String::from_utf16_lossy(&buf[..got as usize]);
        if let Some(word) = extract_rehydratable_word(&s) {
            *out.borrow_mut() = Some(word);
        }
        Ok(())
    }

    fn do_replace_prev_and_start(
        &self,
        ec: u32,
        replace_utf16_len: i32,
        text: &str,
        underline: bool,
        applied: &Rc<RefCell<bool>>,
    ) -> Result<()> {
        if replace_utf16_len <= 0 {
            return Ok(());
        }
        let Some(caret) = self.get_collapsed_caret_range(ec)? else {
            return Ok(());
        };
        let word_range = unsafe { caret.Clone()? };
        let mut shifted = 0i32;
        unsafe {
            word_range.ShiftStart(ec, -replace_utf16_len, &mut shifted, std::ptr::null())?;
        }
        if shifted != -replace_utf16_len {
            return Ok(());
        }
        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let comp = unsafe { ctx_comp.StartComposition(ec, &word_range, &self.sink)? };

        let apply_res = (|| -> Result<()> {
            let comp_range = unsafe { comp.GetRange()? };
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                comp_range.SetText(ec, 0, &wide)?;
            }
            self.set_caret_at_range_end(ec, &comp_range)
        })();

        if let Err(e) = apply_res {
            unsafe {
                let _ = comp.EndComposition(ec);
            }
            return Err(e);
        }

        if underline {
            let mut slot = self.slot.borrow_mut();
            slot.composition = Some(comp);
            slot.direct_text.clear();
        } else {
            unsafe {
                comp.EndComposition(ec)?;
            }
            let mut slot = self.slot.borrow_mut();
            slot.composition = None;
            slot.direct_text = text.to_string();
        }
        *applied.borrow_mut() = true;
        Ok(())
    }
}

/// Compute minimal UTF-16 suffix replacement `(delete_utf16_len, insert_utf16)` to transform
/// `prev` into `next` without touching unchanged leading characters.
pub(crate) fn compute_utf16_diff(prev: &str, next: &str) -> (i32, Vec<u16>) {
    let prev_u16: Vec<u16> = prev.encode_utf16().collect();
    let next_u16: Vec<u16> = next.encode_utf16().collect();
    let common = prev_u16
        .iter()
        .zip(next_u16.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let delete_len = (prev_u16.len() - common) as i32;
    (delete_len, next_u16[common..].to_vec())
}

/// Extract a trailing alphabetic Vietnamese word right before the caret for re-hydration,
/// rejecting tokens attached to code/identifier/URL/path/email/numeric connectors
/// (`foo_ban`, `file.doc`, `https://site/ban`, `user@ban`, `std::con`, `v2ban`).
pub(crate) fn extract_rehydratable_word(surrounding: &str) -> Option<String> {
    let chars: Vec<char> = surrounding.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut start = chars.len();
    while start > 0 && chars[start - 1].is_alphabetic() {
        start -= 1;
    }
    if start == chars.len() {
        return None;
    }
    if start > 0 {
        let prev = chars[start - 1];
        if prev.is_ascii_digit() || matches!(prev, '_' | '.' | '/' | '\\' | '@' | ':') {
            return None;
        }
    }
    Some(chars[start..].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_rehydratable_word_guards_code_url_path_and_digit_connectors() {
        assert_eq!(extract_rehydratable_word("hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("xin hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("(hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("—mà").as_deref(), Some("mà"));

        // Must NEVER re-hydrate identifiers, paths, URLs, emails, or digit-attached tokens
        for blocked in [
            "foo_ban",
            "file.doc",
            "https://site/ban",
            r"C:\Users\ban",
            "user@ban",
            "std::con",
            "v2ban",
            "hoa ",
            "",
        ] {
            assert_eq!(
                extract_rehydratable_word(blocked),
                None,
                "unexpectedly allowed re-hydration on {blocked:?}"
            );
        }
    }

    #[test]
    fn compute_utf16_diff_minimizes_edits_for_no_underline_typing() {
        let u16s = |s: &str| s.encode_utf16().collect::<Vec<u16>>();

        // Pure append: zero deletions, inserts only the new trailing character
        assert_eq!(compute_utf16_diff("", "t"), (0, u16s("t")));
        assert_eq!(compute_utf16_diff("tiê", "tiên"), (0, u16s("n")));
        assert_eq!(compute_utf16_diff("tiếng", "tiếng "), (0, u16s(" ")));

        // Identical commit (Enter/Tab/blur): pure no-op
        assert_eq!(compute_utf16_diff("tiếng", "tiếng"), (0, vec![]));

        // Diacritic replacement: replaces only the changed suffix (`êng` -> `ếng`), keeps `ti` untouched
        assert_eq!(compute_utf16_diff("tiêng", "tiếng"), (3, u16s("ếng")));

        // Backspace: deletes only the last character
        assert_eq!(compute_utf16_diff("tiếng", "tiến"), (1, vec![]));

        // English auto-restore on commit (`têlêx` -> `telex `)
        assert_eq!(compute_utf16_diff("têlêx", "telex "), (4, u16s("elex ")));

        // Non-BMP emoji/surrogate pair (2 UTF-16 code units) handled accurately
        assert_eq!(compute_utf16_diff("a😀", "a🎉"), (2, u16s("🎉")));
    }
}
