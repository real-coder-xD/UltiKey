// Rust | crates/ultikey-core/src/app_memory.rs | pure Rust | Persistent Auto Per-App V/E language memory

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Stored inside `C:\ProgramData\UltiKey\logs\` which has `*S-1-15-2-1:(M)` (ALL APPLICATION PACKAGES)
/// and `*S-1-5-32-545:(M)` (Users) permissions so Win32, Electron, Admin, and AppContainer/UWP hosts
/// can all read and persist their per-app V/E state without any background daemon.
pub const DEFAULT_APP_STATES_PATH: &str = r"C:\ProgramData\UltiKey\logs\app_states.json";

pub fn default_app_states_path() -> PathBuf {
    PathBuf::from(DEFAULT_APP_STATES_PATH)
}

fn normalize_exe_key(exe: &str) -> Option<String> {
    let trimmed = exe.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn load_app_states(path: &Path) -> BTreeMap<String, bool> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, bool>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_app_states(path: &Path, states: &BTreeMap<String, bool>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(states)?;
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app_states.json");
    let tmp = path.with_file_name(format!(".{file_name}.{pid}.{nanos}.tmp"));
    if fs::write(&tmp, &json).is_ok() {
        if fs::rename(&tmp, path).is_ok() {
            return Ok(());
        }
        let _ = fs::remove_file(&tmp);
    }
    fs::write(path, json)
}

pub fn get_app_state(path: &Path, exe: &str) -> Option<bool> {
    let key = normalize_exe_key(exe)?;
    load_app_states(path).get(&key).copied()
}

pub fn set_app_state(path: &Path, exe: &str, vietnamese: bool) -> io::Result<()> {
    let Some(key) = normalize_exe_key(exe) else {
        return Ok(());
    };
    let mut map = load_app_states(path);
    map.insert(key, vietnamese);
    save_app_states(path, &map)
}

pub fn remove_app_state(path: &Path, exe: &str) -> io::Result<()> {
    let Some(key) = normalize_exe_key(exe) else {
        return Ok(());
    };
    let mut map = load_app_states(path);
    if map.remove(&key).is_some() {
        save_app_states(path, &map)?;
    }
    Ok(())
}

pub fn clear_app_states(path: &Path) -> io::Result<()> {
    save_app_states(path, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_memory_roundtrip_case_insensitive_and_clear() {
        let p = std::env::temp_dir().join(format!(
            "ultikey_app_mem_test_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&p);

        assert_eq!(get_app_state(&p, "code.exe"), None);
        set_app_state(&p, "Code.EXE", true).expect("set code.exe");
        set_app_state(&p, "Zalo.exe", false).expect("set zalo.exe");
        assert_eq!(get_app_state(&p, "code.exe"), Some(true));
        assert_eq!(get_app_state(&p, "ZALO.EXE"), Some(false));

        remove_app_state(&p, "CODE.EXE").expect("remove code.exe");
        assert_eq!(get_app_state(&p, "code.exe"), None);
        assert_eq!(get_app_state(&p, "zalo.exe"), Some(false));

        clear_app_states(&p).expect("clear all");
        assert!(load_app_states(&p).is_empty());

        let _ = fs::remove_file(&p);
    }
}
