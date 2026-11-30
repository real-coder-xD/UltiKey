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

/// Run a comprehensive 6-point live health audit of the installed UltiKey Windows TSF stack.
pub fn run_tsf_doctor() -> Vec<HealthCheck> {
    let mut checks = Vec::with_capacity(6);
    let install_dir = Path::new(INSTALL_DIR);

    // 1. x64 TSF DLL + pending hot-swap check
    let dll_x64 = install_dir.join("ultikey_tsf.dll");
    let stale_old_count = fs::read_dir(install_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            (n.starts_with("ultikey_tsf.old") || n.starts_with("ultikey_tsf_x86.old"))
                && n.ends_with(".dll")
        })
        .count();

    if let Ok(meta) = fs::metadata(&dll_x64) {
        if meta.len() > 50_000 {
            if stale_old_count > 0 {
                checks.push(HealthCheck {
                    name: "DLL 64-bit (x64)".into(),
                    status: CheckStatus::Warn,
                    detail: format!(
                        "{} KB · Có {stale_old_count} bản cũ đang bị app giữ trong RAM (mở lại app để nạp bản mới)",
                        meta.len() / 1024
                    ),
                });
            } else {
                checks.push(HealthCheck {
                    name: "DLL 64-bit (x64)".into(),
                    status: CheckStatus::Ok,
                    detail: format!("Sẵn sàng ({} KB)", meta.len() / 1024),
                });
            }
        } else {
            checks.push(HealthCheck {
                name: "DLL 64-bit (x64)".into(),
                status: CheckStatus::Error,
                detail: "File DLL quá nhỏ / bị hỏng".into(),
            });
        }
    } else {
        checks.push(HealthCheck {
            name: "DLL 64-bit (x64)".into(),
            status: CheckStatus::Error,
            detail: format!("Không tìm thấy {}", dll_x64.display()),
        });
    }

    // 2. x86 WoW64 TSF DLL
    let dll_x86 = install_dir.join("ultikey_tsf_x86.dll");
    if let Ok(meta) = fs::metadata(&dll_x86) {
        if meta.len() > 50_000 {
            checks.push(HealthCheck {
                name: "DLL 32-bit (WoW64)".into(),
                status: CheckStatus::Ok,
                detail: format!("Sẵn sàng ({} KB)", meta.len() / 1024),
            });
        } else {
            checks.push(HealthCheck {
                name: "DLL 32-bit (WoW64)".into(),
                status: CheckStatus::Error,
                detail: "File DLL x86 bị hỏng".into(),
            });
        }
    } else {
        checks.push(HealthCheck {
            name: "DLL 32-bit (WoW64)".into(),
            status: CheckStatus::Warn,
            detail: "Chưa cài bản 32-bit — chạy UltiKeySetup.exe để nâng cấp Dual-Arch".into(),
        });
    }

    // 3. COM CLSID x64 registration
    let clsid_x64 = format!(r"HKLM\SOFTWARE\Classes\CLSID\{CLSID_STR}\InprocServer32");
    match query_reg_default(&clsid_x64) {
        Some(path) if Path::new(&path).is_file() => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x64)".into(),
            status: CheckStatus::Ok,
            detail: path,
        }),
        Some(path) => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x64)".into(),
            status: CheckStatus::Error,
            detail: format!("Trỏ tới file không tồn tại: {path}"),
        }),
        None => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x64)".into(),
            status: CheckStatus::Error,
            detail: "Chưa đăng ký CLSID (chạy UltiKeySetup.exe)".into(),
        }),
    }

    // 4. COM CLSID x86 WoW64 registration
    let clsid_x86 = format!(r"HKLM\SOFTWARE\Classes\WOW6432Node\CLSID\{CLSID_STR}\InprocServer32");
    match query_reg_default(&clsid_x86) {
        Some(path) if Path::new(&path).is_file() => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x86 WoW64)".into(),
            status: CheckStatus::Ok,
            detail: path,
        }),
        Some(path) => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x86 WoW64)".into(),
            status: CheckStatus::Warn,
            detail: format!("Trỏ tới file không tồn tại: {path}"),
        }),
        None => checks.push(HealthCheck {
            name: "Đăng ký COM TSF (x86 WoW64)".into(),
            status: CheckStatus::Warn,
            detail: "Chưa đăng ký nhánh 32-bit WoW64".into(),
        }),
    }

    // 5. Shared AppConfig integrity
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

    // 6. Recent error/panic log scan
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
