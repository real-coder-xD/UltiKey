// Rust | crates/ultikey-setup/build.rs | Embed UAC requireAdministrator manifest + ultikey.ico into UltiKeySetup.exe

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits_bin)
        .ok()?
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    versions.pop()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let manifest_path = manifest_dir.join("setup.manifest");
    let ico_path = manifest_dir.join("..").join("..").join("assets").join("ultikey.ico");

    println!("cargo:rerun-if-changed={}", manifest_path.display());
    println!("cargo:rerun-if-changed={}", ico_path.display());
    println!("cargo:rerun-if-changed=payload/ultikey_tsf.dll");
    println!("cargo:rerun-if-changed=payload/ultikey_tsf_x86.dll");
    println!("cargo:rerun-if-changed=payload/UltiKey.exe");
    println!("cargo:rerun-if-changed=payload/ultikey-ctl.exe");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    // Link UAC requireAdministrator manifest + icon ONLY onto the real `ultikey-setup` binary
    // (not test harnesses), so `cargo test` runs unelevated while `UltiKeySetup.exe` stays elevated.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest_path.display()
    );

    if ico_path.is_file()
        && let Some(rc_exe) = find_rc_exe()
    {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let rc_file = out_dir.join("setup_icon.rc");
        let res_file = out_dir.join("setup_icon.res");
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
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
    }
}
