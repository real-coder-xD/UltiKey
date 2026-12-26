// Rust | crates/ultikey-core/src/diagnostics.rs | pure Rust | Live Windows TSF health & integrity doctor

use crate::config::{AppConfig, DEFAULT_CONFIG_PATH};
use crate::logger::{default_log_path, read_tail_lines};
use std::fs;
use std::path::Path;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;

pub const CLSID_STR: &str = "{B9E47A10-6C21-4F3A-9D82-1A4E55F80C01}";
pub const INSTALL_DIR: &str = r"C:\Program Files\UltiKey";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct HealthCheck {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[cfg(windows)]
fn query_reg_default(key: &str) -> Option<String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("reg.exe")
        .args(["query", key, "/ve"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if let Some(idx) = line.find("REG_SZ") {
            let val = line[idx + 6..].trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn query_reg_default(_key: &str) -> Option<String> {
    None
}

/// Run a live health audit of the standalone UltiKey installation, config, legacy TSF cleanup, and logs.
pub fn run_tsf_doctor() -> Vec<HealthCheck> {
    let mut checks = Vec::with_capacity(4);
    let install_dir = Path::new(INSTALL_DIR);

    // 1. Standalone UltiKey.exe binary
    let gui_exe = install_dir.join("UltiKey.exe");
    if let Ok(meta) = fs::metadata(&gui_exe) {
        if meta.len() > 100_000 {
            checks.push(HealthCheck {
                name: "Ứng dụng UltiKey.exe".into(),
                status: CheckStatus::Ok,
                detail: format!("Sẵn sàng ({} KB · Hook độc lập)", meta.len() / 1024),
            });
        } else {
            checks.push(HealthCheck {
                name: "Ứng dụng UltiKey.exe".into(),
                status: CheckStatus::Error,
                detail: "File UltiKey.exe quá nhỏ / bị hỏng".into(),
            });
        }
    } else {
        checks.push(HealthCheck {
            name: "Ứng dụng UltiKey.exe".into(),
            status: CheckStatus::Warn,
            detail: format!("Đang chạy bản portable (chưa cài tại {})", gui_exe.display()),
        });
    }

    // 2. Verify legacy Windows TSF COM profile (`ENG/VIE` Win+Space) is cleanly removed
    let clsid_x64 = format!(r"HKLM\SOFTWARE\Classes\CLSID\{CLSID_STR}\InprocServer32");
    let clsid_x86 = format!(r"HKLM\SOFTWARE\Classes\WOW6432Node\CLSID\{CLSID_STR}\InprocServer32");
    let has_legacy_tsf = query_reg_default(&clsid_x64).is_some()
        || query_reg_default(&clsid_x86).is_some();
    if has_legacy_tsf {
        checks.push(HealthCheck {
            name: "Dọn Windows TSF cũ".into(),
            status: CheckStatus::Warn,
            detail: "Còn bản TSF cũ trong Win+Space — chạy UltiKeySetup.exe để tự gỡ sạch".into(),
        });
    } else {
        checks.push(HealthCheck {
            name: "Chế độ độc lập (No TSF)".into(),
            status: CheckStatus::Ok,
            detail: "Không dùng Windows ENG/VIE — gõ trực tiếp ở mọi ứng dụng".into(),
        });
    }

    // 3. Shared AppConfig integrity
    let cfg_path = Path::new(DEFAULT_CONFIG_PATH);
    match AppConfig::load_strict(cfg_path) {
        Ok(cfg) => checks.push(HealthCheck {
            name: "Cấu hình dùng chung".into(),
            status: CheckStatus::Ok,
            detail: format!(
                "{:?} · {:?} · {} macro · {} app Anh · {} app riêng",
                cfg.method,
                cfg.tone_style,
                cfg.macros.len(),
                cfg.english_apps.len(),
                cfg.app_methods.len()
            ),
        }),
        Err(e) => checks.push(HealthCheck {
            name: "Cấu hình dùng chung".into(),
            status: CheckStatus::Warn,
            detail: format!("Đang dùng mặc định ({e})"),
        }),
    }

    // 4. Recent error/panic log scan
    let tail = read_tail_lines(&default_log_path(), 100);
    let err_count = tail
        .iter()
        .filter(|l| l.contains("[ERROR]") || l.contains("PANIC"))
        .count();
    if err_count == 0 {
        checks.push(HealthCheck {
            name: "Nhật ký lỗi / Crash".into(),
            status: CheckStatus::Ok,
            detail: "0 lỗi trong 100 dòng gần nhất".into(),
        });
    } else {
        checks.push(HealthCheck {
            name: "Nhật ký lỗi / Crash".into(),
            status: CheckStatus::Warn,
            detail: format!("Có {err_count} dòng ERROR/PANIC gần đây (xem tab Nhật ký)"),
        });
    }

    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_returns_four_structured_checks() {
        let checks = run_tsf_doctor();
        assert_eq!(checks.len(), 4);
        for c in &checks {
            assert!(!c.name.is_empty());
            assert!(!c.detail.is_empty());
        }
    }
}
