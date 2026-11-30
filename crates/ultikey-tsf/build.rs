// Rust | crates/ultikey-tsf/build.rs | Embed ultikey.ico into ultikey_tsf.dll for Windows Win+Space switcher

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    let arch_dir = if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86") {
        "x86"
    } else {
        "x64"
    };
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits_bin)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join(arch_dir).join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    if let Some(p) = versions.pop() {
        return Some(p);
    }
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("..").join("..").join("assets").join("ultikey.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    // Silence LNK4104 on rustc's auto-generated COM cdylib exports (DllGetClassObject/DllRegisterServer/etc.)
    println!("cargo:rustc-link-arg=/IGNORE:4104");

    if !ico_path.is_file() {
        return;
    }

    if let Some(rc_exe) = find_rc_exe() {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let rc_file = out_dir.join("ultikey_icon.rc");
        let res_file = out_dir.join("ultikey_icon.res");
        let escaped = ico_path
            .canonicalize()
            .unwrap_or(ico_path)
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\\', "\\\\");
        let _ = fs::write(&rc_file, format!("1 ICON \"{escaped}\"\r\n"));

        let status = Command::new(rc_exe)
            .args(["/nologo", "/fo"])
            .arg(&res_file)
            .arg(&rc_file)
            .status();

        if matches!(status, Ok(s) if s.success()) && res_file.is_file() {
            println!("cargo:rustc-link-arg={}", res_file.display());
        }
    }
}
