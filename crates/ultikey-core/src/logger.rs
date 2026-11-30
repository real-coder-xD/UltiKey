// Rust | crates/ultikey-core/src/logger.rs | pure Rust | Lightweight rotating file logger & panic capture

use std::any::Any;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_LOG_PATH: &str = r"C:\ProgramData\UltiKey\logs\ultikey.log";
const MAX_LOG_BYTES: u64 = 1024 * 1024; // 1 MB rotation cap

static LOG_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

impl LogLevel {
    fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN ",
            LogLevel::Info => "INFO ",
            LogLevel::Debug => "DEBUG",
        }
    }
}

pub fn default_log_path() -> PathBuf {
    PathBuf::from(DEFAULT_LOG_PATH)
}

fn fallback_temp_log_path() -> PathBuf {
    std::env::temp_dir().join("ultikey_fallback.log")
}

/// Pure-Rust UTC ISO-8601 timestamp (`YYYY-MM-DD HH:MM:SS.mmmZ`) with zero external crates.
fn format_timestamp_utc() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();

    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!(
        "{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}.{millis:03}Z"
    )
}

fn rotate_if_needed(path: &Path) {
    if let Ok(meta) = fs::metadata(path)
        && meta.len() >= MAX_LOG_BYTES
    {
        let mut backup = path.as_os_str().to_os_string();
        backup.push(".1");
        let backup_path = PathBuf::from(backup);
        let _ = fs::remove_file(&backup_path);
        let _ = fs::rename(path, &backup_path);
    }
}

fn try_append_line(path: &Path, line: &str) -> bool {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    rotate_if_needed(path);
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(mut f) => f.write_all(line.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

/// Append a formatted log entry to `C:\ProgramData\UltiKey\logs\ultikey.log`
/// (automatically falls back to `%TEMP%\ultikey_fallback.log` if sandboxed write fails).
pub fn log_line(level: LogLevel, component: &str, host: Option<&str>, msg: &str) {
    let ts = format_timestamp_utc();
    let pid = std::process::id();
    let host_tag = host.unwrap_or("-");
    let line = format!(
        "[{ts}] [{}] [{component} pid={pid} host={host_tag}] {msg}\r\n",
        level.as_str()
    );

    let _guard = LOG_LOCK.lock();
    let primary = default_log_path();
    if !try_append_line(&primary, &line) {
        let fallback = fallback_temp_log_path();
        let _ = try_append_line(&fallback, &line);
    }
}

/// Format an arbitrary `catch_unwind` panic payload into a readable string.
pub fn extract_panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}

/// Install a global panic hook that records panics (message + file:line) into `ultikey.log`.
pub fn install_panic_hook(component: &'static str) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let msg = extract_panic_message(info.payload());
        log_line(
            LogLevel::Error,
            component,
            None,
            &format!("PANIC at {loc}: {msg}"),
        );
        prev(info);
    }));
}

/// Read the last `max_lines` lines from `ultikey.log` for CLI/diagnostics display.
pub fn read_tail_lines(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    if lines.len() <= max_lines {
        lines
    } else {
        lines[lines.len() - max_lines..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_format_is_valid() {
        let ts = format_timestamp_utc();
        assert_eq!(ts.len(), 24);
        assert!(ts.ends_with('Z'));
        assert_eq!(&ts[4..5], "-");
        assert_eq!(&ts[7..8], "-");
    }
}
