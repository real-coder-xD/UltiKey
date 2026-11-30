// Rust | crates/ultikey-gui/src/file_dialog.rs | Native Windows GetOpenFileNameW / GetSaveFileNameW dialogs

use std::path::{Path, PathBuf};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_core::{PCWSTR, PWSTR};

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn build_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
    if pairs.is_empty() {
        // Win32 OPENFILENAMEW requires double-NUL termination even for an empty filter list.
        return vec![0, 0];
    }
    let mut buf = Vec::new();
    for &(label, pattern) in pairs {
        buf.extend(label.encode_utf16());
        buf.push(0);
        buf.extend(pattern.encode_utf16());
        buf.push(0);
    }
    buf.push(0);
    buf
}

pub fn pick_open_file(
    title: &str,
    initial_dir: Option<&Path>,
    filters: &[(&str, &str)],
) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 4096];
    let filter_w = build_filter(filters);
    let title_w = to_wide_null(title);
    let dir_w = initial_dir
        .filter(|d| d.is_dir())
        .map(|d| to_wide_null(&d.to_string_lossy()));

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: if filters.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(filter_w.as_ptr())
        },
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrInitialDir: dir_w
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null()),
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
}

pub fn pick_save_file(
    title: &str,
    default_name: &str,
    default_ext: &str,
    initial_dir: Option<&Path>,
    filters: &[(&str, &str)],
) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 4096];
    let init_w: Vec<u16> = default_name.encode_utf16().collect();
    let copy_len = init_w.len().min(file_buf.len() - 1);
    file_buf[..copy_len].copy_from_slice(&init_w[..copy_len]);

    let filter_w = build_filter(filters);
    let title_w = to_wide_null(title);
    let ext_w = to_wide_null(default_ext);
    let dir_w = initial_dir
        .filter(|d| d.is_dir())
        .map(|d| to_wide_null(&d.to_string_lossy()));

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: if filters.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(filter_w.as_ptr())
        },
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrInitialDir: dir_w
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null()),
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        lpstrDefExt: PCWSTR(ext_w.as_ptr()),
        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_filter_empty_is_double_nul_terminated() {
        assert_eq!(build_filter(&[]), vec![0, 0]);
    }

    #[test]
    fn build_filter_formats_pairs_with_double_nul_end() {
        let f = build_filter(&[("Text", "*.txt"), ("All", "*.*")]);
        let expected: Vec<u16> = "Text\0*.txt\0All\0*.*\0\0".encode_utf16().collect();
        assert_eq!(f, expected);
    }
}
