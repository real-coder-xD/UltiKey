// Rust | crates/ultikey-ctl/src/main.rs | Lightweight CLI to configure UltiKey (zero background daemon)

use std::env;
use std::path::Path;
use std::process::Command;
use ultikey_core::app_memory::{
    clear_app_states, default_app_states_path, load_app_states,
};
use ultikey_core::config::{AppConfig, AppToggleHotkey};
use ultikey_core::diagnostics::{CheckStatus, run_tsf_doctor};
use ultikey_core::logger::{default_log_path, read_tail_lines};
use ultikey_core::{InputMethod, ToneStyle};

fn print_help() {
    println!("UltiKey Control CLI (Standalone Hook Vietnamese IME)");
    println!("Config: {}", AppConfig::default_path().display());
    println!("Log   : {}\n", default_log_path().display());
    println!("Cac lenh:");
    println!("  ultikey-ctl status                      Xem cau hinh hien tai");
    println!("  ultikey-ctl doctor                      Kiem tra suc khoe he thong UltiKey");
    println!("  ultikey-ctl method <telex|simple|vni>   Doi kieu go (Telex / Simple Telex / VNI)");
    println!("  ultikey-ctl tone <modern|classic>       Doi quy tac bo dau (hoa/hòa)");
    println!("  ultikey-ctl quicktelex <on|off>         Bat/tat Go nhanh phu am dau (cc->ch, nn->ng...)");
    println!("  ultikey-ctl hotkeys <on|off>            Bat/tat phim tat toan cuc (Ctrl+Shift+F6..F9 & Ctrl+Alt+S)");
    println!("  ultikey-ctl apphotkey <winspace|ctrlshift|altz|ctrlaltz|ctrlshiftz|off>  Doi phim bat/tat V/E");
    println!("  ultikey-ctl esc <on|off>                Bat/tat phim Esc hoan tac tu ve ASCII goc");
    println!("  ultikey-ctl toggle                      Bat/tat bo go mac dinh");
    println!("  ultikey-ctl debug <on|off>              Bat/tat ghi Debug Log chi tiet");
    println!("  ultikey-ctl logs [N]                    Xem N dong cuoi trong ultikey.log (mac dinh 40)");
    println!("  ultikey-ctl macro add <key> <value>     Them go tat (ho tro \\n, {{clip}}, {{date}}, {{time}}, {{user}})");
    println!("  ultikey-ctl macro rm <key>              Xoa go tat");
    println!("  ultikey-ctl macro list                  Liet ke bang go tat");
    println!("  ultikey-ctl macro <on|off>              Bat/tat toan bo go tat");
    println!("  ultikey-ctl macro punct <on|off>        Bat/tat bung go tat bang dau cau");
    println!("  ultikey-ctl macro test <key>            Thu bung gia tri go tat hien tai");
    println!("  ultikey-ctl macro test-all              Kiem tra bung toan bo macro trong config");
    println!("  ultikey-ctl app list                    Liet ke app tu tat tieng Viet");
    println!("  ultikey-ctl app add <exe>               Them app tu tat tieng Viet (vd: Code.exe)");
    println!("  ultikey-ctl app rm <exe>                Xoa app khoi danh sach tu tat");
    println!("  ultikey-ctl app memory <list|clear>     Xem hoac xoa bo nho Anh/Viet da hoc theo App");
    println!("  ultikey-ctl open                        Mo file config.json bang Notepad");
    println!("\nDoi tieng Viet <-> tieng Anh: theo cau hinh apphotkey (mac dinh Win + Space) hoac bam icon khay he thong");
}

fn usage_exit(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}

fn normalize_exe_name(raw: &str) -> String {
    Path::new(raw.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(raw.trim())
        .to_ascii_lowercase()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cfg_path = AppConfig::default_path();

    if args.is_empty() || args[0] == "help" || args[0] == "--help" || args[0] == "-h" {
        print_help();
        return;
    }

    let cmd = args[0].to_ascii_lowercase();

    // Commands that must remain usable even when `config.json` has a JSON syntax error.
    if cmd == "doctor" {
        println!("=== UltiKey Health Doctor ===");
        let checks = run_tsf_doctor();
        let mut has_err = false;
        for c in &checks {
            let tag = match c.status {
                CheckStatus::Ok => "[ OK ]",
                CheckStatus::Warn => "[WARN]",
                CheckStatus::Error => {
                    has_err = true;
                    "[ERR ]"
                }
            };
            println!("  {tag} {:24} : {}", c.name, c.detail);
        }
        if has_err {
            std::process::exit(1);
        }
        return;
    }
    if cmd == "open" {
        if !cfg_path.exists() {
            let _ = AppConfig::default().save(&cfg_path);
        }
        let _ = Command::new("notepad.exe").arg(&cfg_path).spawn();
        return;
    }

    let mut cfg = if cfg_path.exists() {
        match AppConfig::load_strict(&cfg_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Loi doc cau hinh {}: {e}", cfg_path.display());
                eprintln!("Sua JSON bang `ultikey-ctl open` hoac kiem tra `ultikey-ctl doctor` (khong ghi de mat du lieu).");
                std::process::exit(1);
            }
        }
    } else {
        AppConfig::default()
    };

    let mut dirty = false;

    match cmd.as_str() {
        "status" => {
            println!("=== UltiKey Status ===");
            println!("  Trang thai       : {}", if cfg.enabled { "BAT" } else { "TAT" });
            println!("  Kieu go          : {:?}", cfg.method);
            println!("  Quy tac bo dau   : {:?}", cfg.tone_style);
            println!("  Quick Telex      : {}", cfg.quick_telex);
            println!("  Go tat [ ] -> u/o: {}", cfg.bracket_shortcuts);
            println!("  Tu khoi phuc Anh : {} (tu dien Anh: {})", cfg.auto_restore_english, cfg.english_dict_override);
            println!("  Tu tat theo App  : {} ({} apps, {} kieu go rieng)", cfg.smart_app_switch, cfg.english_apps.len(), cfg.app_methods.len());
            println!(
                "  Nho V/E theo App : {} ({} apps da hoc · {})",
                cfg.remember_app_state,
                load_app_states(&default_app_states_path()).len(),
                cfg.app_toggle_hotkey.label()
            );
            println!("  Esc hoan tac goc : {}", cfg.esc_restore_raw);
            println!("  Sua goi y Web/XLS: {}", cfg.fix_autocomplete);
            println!("  Tu viet hoa cau  : {}", cfg.auto_capitalize_sentence);
            println!("  Phu am f,j,w,z   : {}", cfg.allow_fjzw_consonants);
            println!("  Tat khi khac US  : {}", cfg.disable_on_non_us_layout);
            println!("  O noi V/E (OSD)  : {}", cfg.show_ve_osd);
            println!("  Chay Admin logon : {}", cfg.run_as_admin);
            println!(
                "  Bang go tat      : {} macros (bat={}, dau cau={}, ca che do E={}, dan nhanh={})",
                cfg.macros.len(),
                cfg.macros_enabled,
                cfg.macro_on_punctuation,
                cfg.macros_in_english,
                cfg.macro_paste_clipboard
            );
            println!(
                "  Phim tat toan cuc: {} (Ctrl+Shift+F6..F9 & Ctrl+Alt+S)",
                cfg.global_hotkeys
            );
            println!("  Debug Log        : {} ({})", cfg.debug_log, default_log_path().display());
            println!("  File cau hinh    : {}", cfg_path.display());
            println!("  Doi Anh / Viet   : {}", cfg.app_toggle_hotkey.label());
        }
        "quicktelex" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("on") | Some("1") | Some("true") => {
                cfg.quick_telex = true;
                dirty = true;
                println!("Da BAT Quick Telex (cc->ch, gg->gi, kk->kh, nn->ng, qq->qu, pp->ph, tt->th).");
            }
            Some("off") | Some("0") | Some("false") => {
                cfg.quick_telex = false;
                dirty = true;
                println!("Da TAT Quick Telex.");
            }
            _ => usage_exit("Dung: ultikey-ctl quicktelex <on|off>"),
        },
        "hotkeys" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("on") | Some("1") | Some("true") => {
                cfg.global_hotkeys = true;
                dirty = true;
                println!("Da BAT phim tat toan cuc (Ctrl+Shift+F6..F9 & Ctrl+Alt+S).");
            }
            Some("off") | Some("0") | Some("false") => {
                cfg.global_hotkeys = false;
                dirty = true;
                println!("Da TAT phim tat toan cuc.");
            }
            _ => usage_exit("Dung: ultikey-ctl hotkeys <on|off>"),
        },
        "esc" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("on") | Some("1") | Some("true") => {
                cfg.esc_restore_raw = true;
                dirty = true;
                println!("Da BAT phim Esc hoan tac tu dang go ve ASCII goc.");
            }
            Some("off") | Some("0") | Some("false") => {
                cfg.esc_restore_raw = false;
                dirty = true;
                println!("Da TAT phim Esc hoan tac tu goc.");
            }
            _ => usage_exit("Dung: ultikey-ctl esc <on|off>"),
        },
        "debug" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("on") | Some("1") | Some("true") => {
                cfg.debug_log = true;
                dirty = true;
                println!("Da BAT Debug Log chi tiet: {}", default_log_path().display());
            }
            Some("off") | Some("0") | Some("false") => {
                cfg.debug_log = false;
                dirty = true;
                println!("Da TAT Debug Log chi tiet (loi va crash van luon tu dong ghi).");
            }
            _ => usage_exit("Dung: ultikey-ctl debug <on|off>"),
        },
        "logs" => {
            let n = match args.get(1) {
                Some(raw) => match raw.parse::<usize>() {
                    Ok(v) if v >= 1 => v,
                    _ => usage_exit("Dung: ultikey-ctl logs [N] (N phai la so nguyen >= 1)"),
                },
                None => 40,
            };
            let path = default_log_path();
            let lines = read_tail_lines(&path, n);
            if lines.is_empty() {
                println!("Chua co log tai {}", path.display());
            } else {
                for l in lines {
                    println!("{l}");
                }
            }
        }
        "apphotkey" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("winspace") | Some("win+space") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::WinSpace;
                dirty = true;
                println!("Da dat phim chuyen V/E: Win + Space");
            }
            Some("ctrlshift") | Some("ctrl+shift") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::CtrlShift;
                dirty = true;
                println!("Da dat phim chuyen V/E: Ctrl + Shift");
            }
            Some("altz") | Some("alt+z") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::AltZ;
                dirty = true;
                println!("Da dat phim chuyen V/E theo App: Alt + Z");
            }
            Some("ctrlaltz") | Some("ctrl+alt+z") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::CtrlAltZ;
                dirty = true;
                println!("Da dat phim chuyen V/E theo App: Ctrl + Alt + Z");
            }
            Some("ctrlshiftz") | Some("ctrl+shift+z") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::CtrlShiftZ;
                dirty = true;
                println!("Da dat phim chuyen V/E theo App: Ctrl + Shift + Z");
            }
            Some("off") | Some("none") | Some("disabled") => {
                cfg.app_toggle_hotkey = AppToggleHotkey::Disabled;
                dirty = true;
                println!("Da TAT phim chuyen V/E theo App.");
            }
            _ => usage_exit("Dung: ultikey-ctl apphotkey <winspace|ctrlshift|altz|ctrlaltz|ctrlshiftz|off>"),
        },
        "method" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("telex") => {
                cfg.method = InputMethod::Telex;
                dirty = true;
                println!("Da chuyen kieu go sang: Telex");
            }
            Some("simple") | Some("simpletelex") | Some("simple-telex") => {
                cfg.method = InputMethod::SimpleTelex;
                dirty = true;
                println!("Da chuyen kieu go sang: Simple Telex (khong bien w don le thanh u)");
            }
            Some("vni") => {
                cfg.method = InputMethod::Vni;
                dirty = true;
                println!("Da chuyen kieu go sang: VNI");
            }
            _ => usage_exit("Dung: ultikey-ctl method <telex|simple|vni>"),
        },
        "tone" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("modern") => {
                cfg.tone_style = ToneStyle::Modern;
                dirty = true;
                println!("Da chuyen quy tac bo dau sang: Modern (hoà, thuý)");
            }
            Some("classic") => {
                cfg.tone_style = ToneStyle::Classic;
                dirty = true;
                println!("Da chuyen quy tac bo dau sang: Classic (hòa, thúy)");
            }
            _ => usage_exit("Dung: ultikey-ctl tone <modern|classic>"),
        },
        "toggle" => {
            cfg.enabled = !cfg.enabled;
            dirty = true;
            println!("Trang thai mac dinh: {}", if cfg.enabled { "BAT" } else { "TAT" });
        }
        "macro" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("list") => {
                for (k, v) in &cfg.macros {
                    let display = v.replace("\r\n", "\n").replace('\n', r"\n");
                    println!("  {k} => {display}");
                }
            }
            Some("add") if args.len() >= 4 => {
                let key = args[2].trim().to_string();
                if key.is_empty() {
                    usage_exit("Tu khoa macro khong duoc de trong.");
                }
                let val = args[3..].join(" ");
                let dup_keys: Vec<String> = cfg
                    .macros
                    .keys()
                    .filter(|k| k.eq_ignore_ascii_case(&key) && k.as_str() != key.as_str())
                    .cloned()
                    .collect();
                for dup in dup_keys {
                    cfg.macros.remove(&dup);
                }
                cfg.macros.insert(key.clone(), val.clone());
                dirty = true;
                println!("Da them macro: {key} => {val}");
            }
            Some("rm") if args.len() >= 3 => {
                let needle = args[2].trim();
                let target_key = if cfg.macros.contains_key(needle) {
                    Some(needle.to_string())
                } else {
                    cfg.macros
                        .keys()
                        .find(|k| k.eq_ignore_ascii_case(needle))
                        .cloned()
                };
                if let Some(found) = target_key {
                    cfg.macros.remove(&found);
                    dirty = true;
                    println!("Da xoa macro: {found}");
                } else {
                    usage_exit(&format!("Khong tim thay macro: {needle}"));
                }
            }
            Some("on") | Some("1") | Some("true") => {
                cfg.macros_enabled = true;
                dirty = true;
                println!("Da BAT tinh nang go tat (Macro v2).");
            }
            Some("off") | Some("0") | Some("false") => {
                cfg.macros_enabled = false;
                dirty = true;
                println!("Da TAT tinh nang go tat (Macro v2).");
            }
            Some("punct") => match args.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("on") | Some("1") | Some("true") => {
                    cfg.macro_on_punctuation = true;
                    dirty = true;
                    println!("Da BAT bung go tat khi go dau cau.");
                }
                Some("off") | Some("0") | Some("false") => {
                    cfg.macro_on_punctuation = false;
                    dirty = true;
                    println!("Da TAT bung go tat bang dau cau (chi bung bang Space/Enter/Tab).");
                }
                _ => usage_exit("Dung: ultikey-ctl macro punct <on|off>"),
            },
            Some("test") if args.len() >= 3 => {
                if !cfg.macros_enabled {
                    usage_exit("Macro dang TAT (chay `ultikey-ctl macro on` de bat).");
                }
                let sample_ctx = ultikey_core::config::MacroContext {
                    clipboard: Some("https://example.com"),
                };
                match cfg.expand_macro_with_context(&args[2], &sample_ctx) {
                    Some(expanded) => println!("{expanded}"),
                    None => usage_exit(&format!("Khong khop macro: {}", args[2])),
                }
            }
            Some("test-all") => {
                if !cfg.macros_enabled {
                    usage_exit("Macro dang TAT (chay `ultikey-ctl macro on` de bat).");
                }
                let mut ok_count = 0usize;
                let mut fail_count = 0usize;
                let sample_ctx = ultikey_core::config::MacroContext {
                    clipboard: Some("https://example.com"),
                };
                for key in cfg.macros.keys() {
                    match cfg.expand_macro_with_context(key, &sample_ctx) {
                        Some(expanded) => {
                            ok_count += 1;
                            let one_line = expanded.replace('\n', " \\n ");
                            println!("  [ OK ] {key:10} => {one_line}");
                        }
                        None => {
                            fail_count += 1;
                            println!("  [FAIL] {key:10} => (khong bung)");
                        }
                    }
                }
                println!("Tong ket: {ok_count} OK, {fail_count} FAIL.");
                if fail_count > 0 {
                    std::process::exit(1);
                }
            }
            _ => usage_exit(
                "Dung: ultikey-ctl macro <list|add <key> <value>|rm <key>|on|off|punct <on|off>|test <key>|test-all>",
            ),
        },
        "app" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("list") => {
                for app in &cfg.english_apps {
                    println!("  {app}");
                }
            }
            Some("add") if args.len() >= 3 => {
                let exe = normalize_exe_name(&args[2]);
                if exe.is_empty() {
                    usage_exit("Ten file thuc thi khong hop le.");
                }
                if !cfg.english_apps.iter().any(|a| a.eq_ignore_ascii_case(&exe)) {
                    cfg.english_apps.push(exe.clone());
                    dirty = true;
                    println!("Da them app tu dong tieng Anh: {exe}");
                }
            }
            Some("rm") if args.len() >= 3 => {
                let exe = normalize_exe_name(&args[2]);
                let before = cfg.english_apps.len();
                cfg.english_apps.retain(|a| !a.eq_ignore_ascii_case(&exe));
                if cfg.english_apps.len() != before {
                    dirty = true;
                    println!("Da go app: {exe}");
                }
            }
            Some("memory") => {
                let p = default_app_states_path();
                match args.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
                    Some("list") | None => {
                        let map = load_app_states(&p);
                        if map.is_empty() {
                            println!("Chua co trang thai App nao duoc ghi nho (bam Alt+Z trong app).");
                        } else {
                            for (exe, is_vi) in map {
                                println!("  {exe:24} => {}", if is_vi { "Viet (V)" } else { "Anh (E)" });
                            }
                        }
                    }
                    Some("clear") => {
                        if let Err(e) = clear_app_states(&p) {
                            eprintln!("Loi xoa bo nho App: {e}");
                            std::process::exit(1);
                        }
                        println!("Da xoa toan bo trang thai Anh/Viet da hoc theo App.");
                    }
                    _ => usage_exit("Dung: ultikey-ctl app memory <list|clear>"),
                }
            }
            _ => usage_exit("Dung: ultikey-ctl app <list|add <exe>|rm <exe>|memory <list|clear>>"),
        },
        _ => {
            eprintln!("Lenh khong hop le: {}", args[0]);
            print_help();
            std::process::exit(1);
        }
    }

    if dirty
        && let Err(e) = cfg.save(&cfg_path)
    {
        eprintln!("Loi luu {}: {e}", cfg_path.display());
        std::process::exit(1);
    }
}
