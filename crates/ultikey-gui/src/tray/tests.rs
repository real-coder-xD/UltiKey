// Rust | crates/ultikey-gui/src/tray/tests.rs | Tray, TSF session, switcher, and hotkey test suite

use super::*;

#[test]
fn hotkey_clipboard_transforms_cover_all_actions() {
    let (out_tcvn3, msg_tcvn3, warn1) =
        transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "TiÕng ViÖt §Ñp").unwrap();
    assert_eq!(out_tcvn3, "Tiếng Việt Đẹp");
    assert!(msg_tcvn3.contains("TCVN3"));
    assert!(!warn1);

    let (out_vni, msg_vni, warn2) =
        transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "Tieáng Vieät Coäng Hoøa").unwrap();
    assert_eq!(out_vni, "Tiếng Việt Cộng Hòa");
    assert!(msg_vni.contains("VNI"));
    assert!(!warn2);

    let (out_uni, msg_uni, _) =
        transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "Tiếng Việt chuẩn").unwrap();
    assert_eq!(out_uni, "Tiếng Việt chuẩn");
    assert!(msg_uni.contains("Unicode"));

    let (out_strip, _, _) =
        transform_hotkey_clipboard(HK_CLIP_STRIP_ACCENTS, "Tiếng Việt Đẹp").unwrap();
    assert_eq!(out_strip, "Tieng Viet Dep");

    let (out_inv, _, _) =
        transform_hotkey_clipboard(HK_CLIP_INVERT_CASE, "xIN CHÀO").unwrap();
    assert_eq!(out_inv, "Xin chào");

    assert!(transform_hotkey_clipboard(999, "abc").is_none());
}

unsafe extern "system" fn test_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[test]
fn win32_register_and_unregister_hotkey_roundtrip() {
    unsafe {
        let cls = to_wide_null("UltiKeyHotkeyUnitTestClass");
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_wndproc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )
        .expect("test window must be created");

        // Use an uncommon test hotkey (Ctrl+Shift+Alt+F12 = 0x7B) to avoid colliding with running UltiKey
        let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
        let res = RegisterHotKey(Some(hwnd), 0x7701, mods, 0x7B);
        assert!(res.is_ok(), "RegisterHotKey failed: {res:?}");
        assert!(UnregisterHotKey(Some(hwnd), 0x7701).is_ok());
        let _ = DestroyWindow(hwnd);
    }
}

#[test]
fn hotkey_toggle_method_reloads_disk_config_without_clobbering_external_macros() {
    let tmp_path = std::env::temp_dir().join(format!(
        "ultikey_tray_sync_test_{}.json",
        std::process::id()
    ));
    let mut disk_cfg = AppConfig {
        method: InputMethod::Telex,
        ..Default::default()
    };
    disk_cfg
        .macros
        .insert(";cli_added".to_string(), "Giữ nguyên".to_string());
    disk_cfg.save(&tmp_path).expect("save temp config");

    // Stale in-memory shared_cfg does NOT have `;cli_added`
    let stale_cfg = Arc::new(Mutex::new(AppConfig::default()));
    let (tx, _rx) = mpsc::channel();
    let st = ThreadLocalTray {
        hwnd: HWND::default(),
        focus_hwnd: HWND::default(),
        app_icon: None,
        vi_icon: None,
        en_icon: None,
        shared_cfg: stale_cfg.clone(),
        cfg_dirty: Arc::new(AtomicBool::new(false)),
        force_quit: Arc::new(AtomicBool::new(false)),
        cfg_path: tmp_path.clone(),
        tx,
        egui_ctx: eframe::egui::Context::default(),
    };

    handle_global_hotkey(&st, HK_TOGGLE_METHOD);

    let reloaded = AppConfig::load_strict(&tmp_path).expect("reload temp config");
    assert_eq!(reloaded.method, InputMethod::SimpleTelex);
    assert_eq!(
        reloaded.macros.get(";cli_added").map(String::as_str),
        Some("Giữ nguyên"),
        "external macro was clobbered by stale shared_cfg!"
    );
    let _ = std::fs::remove_file(&tmp_path);
}

#[test]
fn hotkey_clipboard_noop_reports_accurate_status() {
    let (out1, note1, warn1) =
        transform_hotkey_clipboard(HK_CLIP_STRIP_ACCENTS, "Hello ASCII 123").unwrap();
    assert_eq!(out1, "Hello ASCII 123");
    assert!(!warn1);
    assert!(note1.contains("không có dấu"), "unexpected note: {note1}");

    let (out2, note2, warn2) =
        transform_hotkey_clipboard(HK_CLIP_INVERT_CASE, "12345 !@#").unwrap();
    assert_eq!(out2, "12345 !@#");
    assert!(!warn2);
    assert!(note2.contains("không có chữ cái"), "unexpected note: {note2}");

    let nfd = "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t";
    let (out3, note3, warn3) = transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, nfd).unwrap();
    assert_eq!(out3, "Tiếng Việt");
    assert!(!warn3);
    assert!(note3.contains("NFD"), "unexpected note: {note3}");
}

#[test]
fn pick_target_hkl_selects_vietnamese_english_and_fallback_layouts() {
    let hkl_en_us = HKL(0x0409_0409usize as *mut _);
    let hkl_vi_sub = HKL(0xD001_042Ausize as *mut _);
    let hkl_en_gb = HKL(0x0809_0809usize as *mut _);

    let pair = [hkl_en_us, hkl_vi_sub];
    assert_eq!(pick_target_hkl(&pair, true), Some(hkl_vi_sub));
    assert_eq!(pick_target_hkl(&pair, false), Some(hkl_en_us));

    // Non-US English layout fallback
    let uk_pair = [hkl_en_gb, hkl_vi_sub];
    assert_eq!(pick_target_hkl(&uk_pair, false), Some(hkl_en_gb));
    assert_eq!(pick_target_hkl(&uk_pair, true), Some(hkl_vi_sub));

    // Single layout edge case
    assert_eq!(pick_target_hkl(&[hkl_vi_sub], false), None);
    assert_eq!(pick_target_hkl(&[hkl_en_us], true), None);
}

#[test]
fn win32_post_lang_change_request_switches_real_window_hkl() {
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, TranslateMessage};

    let hkls = list_installed_hkls();
    let (Some(hkl_en), Some(hkl_vi)) =
        (pick_target_hkl(&hkls, false), pick_target_hkl(&hkls, true))
    else {
        return;
    };

    unsafe {
        let cls = to_wide_null("UltiKeyLangSwitchUnitTestClass");
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_wndproc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )
        .expect("test window must be created");

        let tid = GetWindowThreadProcessId(hwnd, None);
        let orig = GetKeyboardLayout(tid);

        let pump = || {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        };

        assert!(post_lang_change_request_to_window(hwnd, hkl_en));
        pump();
        assert_eq!(hkl_langid(GetKeyboardLayout(tid)), hkl_langid(hkl_en));

        assert!(post_lang_change_request_to_window(hwnd, hkl_vi));
        pump();
        assert_eq!(hkl_langid(GetKeyboardLayout(tid)), LANGID_VIETNAMESE);

        // Restore original thread layout
        let _ = post_lang_change_request_to_window(hwnd, orig);
        pump();
        let _ = DestroyWindow(hwnd);
    }
}

#[test]
fn decode_tray_ve_lparam_handles_legacy_and_pid_encoded_formats() {
    assert_eq!(decode_tray_ve_lparam(0), (false, 0));
    assert_eq!(decode_tray_ve_lparam(1), (true, 0));

    let pid: u32 = 18700;
    let encoded_focus = (pid as usize) << 1;
    let encoded_toggle = ((pid as usize) << 1) | 1;
    assert_eq!(decode_tray_ve_lparam(encoded_focus), (false, pid));
    assert_eq!(decode_tray_ve_lparam(encoded_toggle), (true, pid));
}

#[test]
fn win_space_inputs_carry_hardware_scan_codes_and_balanced_keyups() {
    let seq = build_win_space_inputs();
    assert_eq!(seq.len(), 4);
    unsafe {
        assert_eq!(seq[0].Anonymous.ki.wVk, VK_LWIN);
        assert!((seq[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_EXTENDEDKEY.0) != 0);
        assert!((seq[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) == 0);
        assert!(seq[0].Anonymous.ki.wScan != 0, "LWin must carry scan code");

        assert_eq!(seq[1].Anonymous.ki.wVk, VK_SPACE);
        assert!((seq[1].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) == 0);
        assert!(seq[1].Anonymous.ki.wScan != 0, "Space must carry scan code");

        assert_eq!(seq[2].Anonymous.ki.wVk, VK_SPACE);
        assert!((seq[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);

        assert_eq!(seq[3].Anonymous.ki.wVk, VK_LWIN);
        assert!((seq[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_EXTENDEDKEY.0) != 0);
        assert!((seq[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
    }
}

#[test]
fn per_app_disable_clears_when_foreground_pid_changes() {
    ACTIVE_HKL_IS_VI.store(true, Ordering::SeqCst);
    ACTIVE_VE_IS_VI.store(false, Ordering::SeqCst);
    PER_APP_DISABLED_PID.store(4242, Ordering::SeqCst);

    // Same PID keeps per-app disable intact
    assert!(!clear_per_app_disable_if_pid_changed(4242));
    assert_eq!(PER_APP_DISABLED_PID.load(Ordering::SeqCst), 4242);
    assert!(!ACTIVE_VE_IS_VI.load(Ordering::SeqCst));

    // Leaving code.exe (4242) for explorer/chrome (9999) clears stale Blue E immediately
    assert!(clear_per_app_disable_if_pid_changed(9999));
    assert_eq!(PER_APP_DISABLED_PID.load(Ordering::SeqCst), 0);
    assert!(ACTIVE_VE_IS_VI.load(Ordering::SeqCst));
}

#[test]
fn per_app_english_override_writes_app_state_true_on_tray_enable() {
    let tmp_states = std::env::temp_dir().join(format!(
        "ultikey_tray_app_states_test_{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp_states);

    let cfg = AppConfig {
        smart_app_switch: true,
        remember_app_state: true,
        english_apps: vec!["code.exe".to_string(), "windowsterminal.exe".to_string()],
        ..Default::default()
    };

    // Clicking tray E -> V while focused on code.exe persists true and returns previous None
    assert_eq!(
        unlock_per_app_vietnamese_if_needed(&cfg, "code.exe", &tmp_states),
        Some(None)
    );
    assert_eq!(get_app_state(&tmp_states, "code.exe"), Some(true));

    // Double-click revert removes the freshly created entry cleanly
    restore_app_state_entry(&tmp_states, "code.exe", None);
    assert_eq!(get_app_state(&tmp_states, "code.exe"), None);

    // Normal app without prior false state doesn't needlessly create an entry
    PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
    assert_eq!(
        unlock_per_app_vietnamese_if_needed(&cfg, "notepad.exe", &tmp_states),
        None
    );
    assert_eq!(get_app_state(&tmp_states, "notepad.exe"), None);

    // Normal app previously toggled off via Ctrl+Shift+Z DOES get unlocked to true, and
    // double-click revert restores its prior Some(false) state cleanly
    set_app_state(&tmp_states, "notepad.exe", false).unwrap();
    assert_eq!(
        unlock_per_app_vietnamese_if_needed(&cfg, "notepad.exe", &tmp_states),
        Some(Some(false))
    );
    assert_eq!(get_app_state(&tmp_states, "notepad.exe"), Some(true));
    restore_app_state_entry(&tmp_states, "notepad.exe", Some(false));
    assert_eq!(get_app_state(&tmp_states, "notepad.exe"), Some(false));

    let _ = std::fs::remove_file(&tmp_states);
}

#[test]
fn should_accept_tray_ve_state_filters_self_stale_and_pending_notifications() {
    let my_pid = 18700;
    let code_pid = 5000;
    let notepad_pid = 6000;

    // Mid-transition non-user-toggled bounces are rejected; explicit Ctrl+Shift+Z is accepted
    assert!(!should_accept_tray_ve_state(false, code_pid, my_pid, code_pid, false, 0));
    assert!(should_accept_tray_ve_state(true, code_pid, my_pid, code_pid, false, 0));

    // Self-notification from UltiKey.exe's own TrayTsfSession/focus_hwnd is rejected unless
    // UltiKey's Settings GUI window is actually foreground
    assert!(!should_accept_tray_ve_state(false, my_pid, my_pid, notepad_pid, false, -1));
    assert!(!should_accept_tray_ve_state(false, my_pid, my_pid, 0, false, -1));
    assert!(should_accept_tray_ve_state(false, my_pid, my_pid, my_pid, true, -1));

    // Late async notification from a background app (code.exe) after focus moved to notepad.exe is rejected
    assert!(!should_accept_tray_ve_state(false, code_pid, my_pid, notepad_pid, false, -1));

    // Matching foreground app notification is accepted
    assert!(should_accept_tray_ve_state(false, code_pid, my_pid, code_pid, false, -1));
    // Legacy 0-PID notifications remain backwards-compatible when idle
    assert!(should_accept_tray_ve_state(false, 0, my_pid, notepad_pid, false, -1));
}

#[test]
fn bare_desktop_class_separation_and_win_space_guard() {
    assert!(is_bare_desktop_class("Progman"));
    assert!(is_bare_desktop_class("WorkerW"));
    assert!(!is_bare_desktop_class("ApplicationFrameWindow"));
    assert!(is_desktop_wallpaper_class("ApplicationFrameWindow"));
    assert!(!is_desktop_wallpaper_class("CASCADIA_HOSTING_WINDOW_CLASS"));

    // Verify WIN_SPACE_IN_FLIGHT blocks concurrent overlap cleanly
    WIN_SPACE_IN_FLIGHT.store(true, Ordering::SeqCst);
    assert!(!send_win_space_async());
    WIN_SPACE_IN_FLIGHT.store(false, Ordering::SeqCst);
}

#[test]
fn focus_helper_window_creates_invisible_layered_toolwindow_and_destroys_cleanly() {
    unsafe {
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let hwnd = create_focus_helper_window(hinst)
            .expect("focus helper window must be created");
        assert!(IsWindow(Some(hwnd)).as_bool());
        assert_eq!(get_window_class_name(hwnd), FOCUS_HELPER_CLASS);
        assert!(is_tray_or_switcher_class(&get_window_class_name(hwnd)));
        assert!(get_window_process_exe_lower(hwnd).is_some());
        assert!(DestroyWindow(hwnd).is_ok());
    }
}

#[test]
fn tsf_session_enumerates_ultikey_tip_advises_sink_and_switches_profiles_cleanly() {
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, TranslateMessage};

    let hkls = list_installed_hkls();
    let (Some(hkl_en), Some(hkl_vi)) =
        (pick_target_hkl(&hkls, false), pick_target_hkl(&hkls, true))
    else {
        return;
    };

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();

        let cls = to_wide_null("UltiKeyTsfSessionUnitTestClass");
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_wndproc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )
        .expect("TSF test window must be created");

        let session = TrayTsfSession::init(hwnd)
            .expect("TrayTsfSession must initialize on STA thread");
        assert_ne!(
            session.sink_cookie, TF_INVALID_COOKIE,
            "ITfInputProcessorProfileActivationSink must advise on ITfThreadMgr"
        );

        // Pump Cicero's async startup messages (takes ~15-25ms on Windows 10) until TSF
        // finishes loading registered TIP profiles for this thread.
        let mut msg = MSG::default();
        let mut vi_prof = session.select_profile(true, Some(hkl_vi));
        for _ in 0..25 {
            if vi_prof
                .as_ref()
                .is_some_and(|p| p.clsid == CLSID_ULTIKEY_TEXT_SERVICE)
            {
                break;
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            thread::sleep(std::time::Duration::from_millis(10));
            vi_prof = session.select_profile(true, Some(hkl_vi));
        }

        let mut orig_prof = TF_INPUTPROCESSORPROFILE::default();
        let has_orig = session
            .profile_mgr
            .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut orig_prof)
            .is_ok();

        let vi_prof = vi_prof.expect("Vietnamese profile must be enumerated");
        assert_eq!(vi_prof.langid, LANGID_VIETNAMESE);
        // If UltiKey COM CLSID is registered on this machine, select_profile MUST return the
        // real TSF TIP (type=1), never the legacy HKL (type=2).
        let ultikey_registered =
            std::path::Path::new(r"C:\Program Files\UltiKey\ultikey_tsf.dll").exists();
        if ultikey_registered {
            assert_eq!(vi_prof.dwProfileType, TF_PROFILETYPE_INPUTPROCESSOR);
            assert_eq!(vi_prof.clsid, CLSID_ULTIKEY_TEXT_SERVICE);
            assert_eq!(vi_prof.guidProfile, GUID_ULTIKEY_PROFILE);
        }

        let en_prof = session
            .select_profile(false, Some(hkl_en))
            .expect("English profile must be enumerated");
        assert_eq!(en_prof.langid, hkl_langid(hkl_en));
        assert_eq!(en_prof.dwProfileType, TF_PROFILETYPE_KEYBOARDLAYOUT);

        // Drain any queued messages before verifying sink suppression during self-activate
        while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {}

        // Switch to ENG via session.activate_profile (IN_SELF_ACTIVATE=true must suppress sink)
        assert!(session.activate_profile(false, Some(hkl_en)));
        let mut active = TF_INPUTPROCESSORPROFILE::default();
        session
            .profile_mgr
            .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active)
            .expect("GetActiveProfile after ENG switch");
        assert_eq!(active.langid, hkl_langid(hkl_en));
        assert_eq!(active.dwProfileType, TF_PROFILETYPE_KEYBOARDLAYOUT);

        let mut saw_self_sink_msg = false;
        while PeekMessageW(&mut msg, Some(hwnd), WM_TRAY_TSF_PROFILE_CHANGED, WM_TRAY_TSF_PROFILE_CHANGED, PM_REMOVE).as_bool() {
            saw_self_sink_msg = true;
        }
        assert!(
            !saw_self_sink_msg,
            "IN_SELF_ACTIVATE must suppress self-triggered WM_TRAY_TSF_PROFILE_CHANGED"
        );

        // External profile activation (IN_SELF_ACTIVATE=false) MUST fire TrayProfileSink!
        let flags_vi = if vi_prof.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
            TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
        } else {
            TF_IPPMF_FORSESSION
        };
        session
            .profile_mgr
            .ActivateProfile(
                vi_prof.dwProfileType,
                vi_prof.langid,
                &vi_prof.clsid,
                &vi_prof.guidProfile,
                vi_prof.hkl,
                flags_vi,
            )
            .expect("External ActivateProfile to VIE must succeed");
        let mut active_vi = TF_INPUTPROCESSORPROFILE::default();
        session
            .profile_mgr
            .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active_vi)
            .expect("GetActiveProfile after VIE switch");
        assert_eq!(active_vi.langid, LANGID_VIETNAMESE);
        if ultikey_registered {
            assert_eq!(active_vi.dwProfileType, TF_PROFILETYPE_INPUTPROCESSOR);
            assert_eq!(active_vi.clsid, CLSID_ULTIKEY_TEXT_SERVICE);
        }

        let mut saw_ext_vi_msg = false;
        while PeekMessageW(&mut msg, Some(hwnd), WM_TRAY_TSF_PROFILE_CHANGED, WM_TRAY_TSF_PROFILE_CHANGED, PM_REMOVE).as_bool() {
            if msg.wParam.0 == 1 {
                saw_ext_vi_msg = true;
            }
        }
        assert!(
            saw_ext_vi_msg,
            "TrayProfileSink must post WM_TRAY_TSF_PROFILE_CHANGED(1) on external VIE switch"
        );

        // Restore original profile cleanly
        if has_orig {
            let flags = if orig_prof.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
            } else {
                TF_IPPMF_FORSESSION
            };
            let _ = session.profile_mgr.ActivateProfile(
                orig_prof.dwProfileType,
                orig_prof.langid,
                &orig_prof.clsid,
                &orig_prof.guidProfile,
                orig_prof.hkl,
                flags,
            );
        }
        session.shutdown();
        let _ = DestroyWindow(hwnd);
        if need_uninit {
            CoUninitialize();
        }
    }
}

#[test]
fn verify_restore_foreground_policy_protects_settings_window_and_dblclk_revert() {
    // Double-click revert (`allow_restore_fg = false`) must NEVER steal focus back to the
    // previous desktop app, regardless of whether Settings is already foreground or opening.
    assert!(!should_restore_foreground_on_verify(false, false, false));
    assert!(!should_restore_foreground_on_verify(false, true, false));
    assert!(!should_restore_foreground_on_verify(false, false, true));
    assert!(!should_restore_foreground_on_verify(false, true, true));

    // Even on a normal single-click (`allow_restore_fg = true`), if Settings is now foreground
    // and the saved target is a different window, do NOT bury Settings.
    assert!(!should_restore_foreground_on_verify(true, true, false));
    // If Settings itself is the target or Settings is not foreground, restore is allowed.
    assert!(should_restore_foreground_on_verify(true, true, true));
    assert!(should_restore_foreground_on_verify(true, false, false));
    assert!(should_restore_foreground_on_verify(true, false, true));

    // End-to-end step check: double-click revert must NOT invoke `restore_fg` before Win+Space.
    let mut restored = false;
    let mut sent = false;
    let outcome = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 1,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 2,
            external_is_vi: Some(false),
            shell_tray_is_vi: None,
            allow_restore_fg: false,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || restored = true,
        || {
            sent = true;
            true
        },
        || Some(false),
    );
    assert!(!restored, "double-click revert must not call SetForegroundWindow");
    assert!(sent, "Win+Space fallback must still be dispatched");
    assert_eq!(
        outcome,
        VerifySwitchOutcome::DispatchedWait {
            delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
        }
    );

    // Normal single-click with another desktop app DOES restore foreground before Win+Space.
    let mut restored_single = false;
    let outcome_single = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 0,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 2,
            external_is_vi: Some(true),
            shell_tray_is_vi: None,
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || restored_single = true,
        || true,
        || Some(true),
    );
    assert!(restored_single);
    assert_eq!(
        outcome_single,
        VerifySwitchOutcome::DispatchedWait {
            delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
        }
    );
}

#[test]
fn tsf_profile_change_requires_external_confirmation_before_canceling_verify_timer() {
    // Idle (no pending switch): apply external profile notifications immediately.
    assert_eq!(
        evaluate_tsf_profile_change(-1, true, None),
        PendingTsfProfileAction::ApplyExternal
    );
    assert_eq!(
        evaluate_tsf_profile_change(-1, false, Some(true)),
        PendingTsfProfileAction::ApplyExternal
    );

    // Pending switch with `external_is_vi == None`: MUST keep waiting (never cancel timer
    // without external confirmation).
    assert_eq!(
        evaluate_tsf_profile_change(1, true, None),
        PendingTsfProfileAction::KeepWaiting
    );
    assert_eq!(
        evaluate_tsf_profile_change(0, false, None),
        PendingTsfProfileAction::KeepWaiting
    );

    // Pending switch with mismatched external or reported side: keep waiting.
    assert_eq!(
        evaluate_tsf_profile_change(1, true, Some(false)),
        PendingTsfProfileAction::KeepWaiting
    );
    assert_eq!(
        evaluate_tsf_profile_change(1, false, Some(true)),
        PendingTsfProfileAction::KeepWaiting
    );
    assert_eq!(
        evaluate_tsf_profile_change(0, false, Some(true)),
        PendingTsfProfileAction::KeepWaiting
    );
    assert_eq!(
        evaluate_tsf_profile_change(0, true, Some(false)),
        PendingTsfProfileAction::KeepWaiting
    );

    // Pending switch confirmed by matching external HKL (`Some(want_vi)`): cancel timer.
    assert_eq!(
        evaluate_tsf_profile_change(1, true, Some(true)),
        PendingTsfProfileAction::ConfirmPending
    );
    assert_eq!(
        evaluate_tsf_profile_change(0, false, Some(false)),
        PendingTsfProfileAction::ConfirmPending
    );
}

#[test]
fn verify_switch_defers_without_consuming_attempt_when_win_space_in_flight() {
    // Case 1: `WIN_SPACE_IN_FLIGHT` is already true -> defer 100ms without calling restore_fg
    // or send_win_space, even when `external_is_vi` is None.
    let mut restored = false;
    let mut send_called = false;
    let busy_none = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 1,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 1,
            external_is_vi: None,
            shell_tray_is_vi: None,
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: true,
        },
        || restored = true,
        || {
            send_called = true;
            true
        },
        || None,
    );
    assert!(!restored);
    assert!(!send_called);
    assert_eq!(
        busy_none,
        VerifySwitchOutcome::DeferredBusy {
            delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
        }
    );

    // Case 2: Race where `send_win_space_async()` returns `false` while `external_is_vi.is_none()`
    // -> must still return `DeferredBusy { delay_ms: 100 }` instead of settling optimistically.
    let race_none = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 0,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 2,
            external_is_vi: None,
            shell_tray_is_vi: None,
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || {},
        || false,
        || None,
    );
    assert_eq!(
        race_none,
        VerifySwitchOutcome::DeferredBusy {
            delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
        }
    );

    // Case 3: Race where `send_win_space_async()` returns `false` with `external_is_vi.is_some()`
    // -> must defer 100ms (not wait 350ms or consume an attempt).
    let race_some = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 1,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 2,
            external_is_vi: Some(false),
            shell_tray_is_vi: None,
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || {},
        || false,
        || Some(false),
    );
    assert_eq!(
        race_some,
        VerifySwitchOutcome::DeferredBusy {
            delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
        }
    );

    // Case 4: Once in-flight tap finishes, retry at `attempt = 0` succeeds cleanly.
    let retry_ok = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 0,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 1,
            external_is_vi: None,
            shell_tray_is_vi: None,
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || {},
        || true,
        || None,
    );
    assert_eq!(
        retry_ok,
        VerifySwitchOutcome::DispatchedOptimistic { want_vi: false }
    );

    // Case 5: Shell_TrayWnd confirms switch when external_is_vi is None -> Confirmed without Win+Space.
    let mut send_on_confirm = false;
    let confirmed = step_pending_windows_switch(
        VerifySwitchInput {
            pending: 1,
            attempt: 0,
            busy_defers: 0,
            max_cfg: 2,
            external_is_vi: None,
            shell_tray_is_vi: Some(true),
            allow_restore_fg: true,
            gui_is_fg: false,
            target_is_gui: false,
            win_space_busy: false,
        },
        || {},
        || {
            send_on_confirm = true;
            true
        },
        || None,
    );
    assert!(!send_on_confirm);
    assert_eq!(confirmed, VerifySwitchOutcome::Confirmed { want_vi: true });

    // Case 6: Exhausted attempts reconcile with observed -> session -> want_vi.
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 2,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: Some(false),
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || Some(true),
        ),
        VerifySwitchOutcome::Exhausted { real_vi: false }
    );
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 1,
                busy_defers: 0,
                max_cfg: 4,
                external_is_vi: None,
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || Some(false),
        ),
        VerifySwitchOutcome::Exhausted { real_vi: false }
    );
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: -1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || None,
        ),
        VerifySwitchOutcome::Idle
    );
}

#[test]
fn verify_switch_caps_busy_defers_and_uses_shell_tray_oracle_for_multi_layout() {
    // Busy deferrals MUST cap at MAX_VERIFY_BUSY_DEFERS so TIMER_VERIFY_SWITCH never spins
    // forever and freezes HKL/TSF/VE synchronization.
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: MAX_VERIFY_BUSY_DEFERS - 1,
                max_cfg: 2,
                external_is_vi: Some(false),
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: true,
            },
            || {},
            || true,
            || Some(true),
        ),
        VerifySwitchOutcome::DeferredBusy {
            delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
        }
    );
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: MAX_VERIFY_BUSY_DEFERS,
                max_cfg: 2,
                external_is_vi: Some(false),
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: true,
            },
            || {},
            || true,
            || Some(true),
        ),
        VerifySwitchOutcome::Exhausted { real_vi: false }
    );
    // Same cap applies when `send_win_space` returns false repeatedly (e.g. spawn failure).
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 0,
                attempt: 0,
                busy_defers: MAX_VERIFY_BUSY_DEFERS,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: Some(true),
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || false,
            || Some(false),
        ),
        VerifySwitchOutcome::Exhausted { real_vi: true }
    );

    // 3+ layout bare-desktop case (`external_is_vi == None`, `shell_tray_is_vi == Some(false)`):
    // must use `shell_tray_is_vi` as a real verification oracle (`DispatchedWait` up to `max_cfg`)
    // instead of prematurely settling with `DispatchedOptimistic` after 1 Win+Space tap.
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: Some(false),
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || Some(false),
        ),
        VerifySwitchOutcome::DispatchedWait {
            delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
        }
    );
    // Second tap (`attempt = 1 < max_cfg = 2`) still dispatches and waits on Shell_TrayWnd.
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 1,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: Some(false),
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || Some(false),
        ),
        VerifySwitchOutcome::DispatchedWait {
            delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
        }
    );
    // After `max_cfg = 2` attempts with Shell_TrayWnd still false, exhausts to real_vi = false.
    assert_eq!(
        step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 2,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: Some(false),
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || Some(true),
        ),
        VerifySwitchOutcome::Exhausted { real_vi: false }
    );
}

#[test]
fn windows_lang_sync_preserves_per_app_blue_e_and_focus_handoff_runs_before_hide() {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

    // Switching to VIE while current foreground app has per-app Blue E pause must NOT clobber VE.
    assert!(!should_sync_ve_to_windows_lang(true, true));
    // Switching to VIE on a normal app DOES sync VE to true.
    assert!(should_sync_ve_to_windows_lang(true, false));
    // Switching to ENG always syncs VE to false and clears per-app disable.
    assert!(should_sync_ve_to_windows_lang(false, true));
    assert!(should_sync_ve_to_windows_lang(false, false));

    // Verify `activate_tsf_profile_with_handoff` invokes its handoff closure WHILE `focus_hwnd`
    // is still visible (preserving Windows foreground lock for `show_gui_window`), and hides
    // `focus_hwnd` immediately afterward.
    unsafe {
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let focus_hwnd =
            create_focus_helper_window(hinst).expect("focus helper window must be created");
        let (tx, _rx) = mpsc::channel();
        let st = ThreadLocalTray {
            hwnd: HWND::default(),
            focus_hwnd,
            app_icon: None,
            vi_icon: None,
            en_icon: None,
            shared_cfg: Arc::new(Mutex::new(AppConfig::default())),
            cfg_dirty: Arc::new(AtomicBool::new(false)),
            force_quit: Arc::new(AtomicBool::new(false)),
            cfg_path: std::env::temp_dir().join("ultikey_handoff_unused.json"),
            tx,
            egui_ctx: eframe::egui::Context::default(),
        };

        let mut visible_during_handoff = false;
        let _ = activate_tsf_profile_with_handoff(&st, true, None, || {
            visible_during_handoff = IsWindowVisible(focus_hwnd).as_bool();
        });
        let visible_after = IsWindowVisible(focus_hwnd).as_bool();
        let _ = DestroyWindow(focus_hwnd);

        assert!(
            visible_during_handoff,
            "handoff must run while focus_hwnd is still shown and owns foreground rights"
        );
        assert!(
            !visible_after,
            "focus_hwnd must be hidden after handoff completes"
        );
    }
}

#[test]
fn elevation_check_and_win_space_cancel_guard_work_cleanly() {
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW};

    // Null HWND is never elevated
    assert!(!is_window_elevated(HWND::default()));

    unsafe {
        let hmod = GetModuleHandleW(None).unwrap();
        let hinst: HINSTANCE = hmod.into();
        let focus_hwnd =
            create_focus_helper_window(hinst).expect("focus helper window must be created");
        // Our own process window returns false (same integrity level)
        assert!(!is_window_elevated(focus_hwnd));

        // Launch send_win_space_async_ex with a 120ms settle delay and immediately cancel it
        // (simulating fast double-click): worker MUST abort before sending any keystrokes and
        // MUST post WM_TRAY_WIN_SPACE_DONE + release WIN_SPACE_IN_FLIGHT.
        if !are_modifier_keys_held() {
            assert!(send_win_space_async_ex(120, Some(focus_hwnd)));
            WIN_SPACE_CANCELLED.store(true, Ordering::SeqCst);

            let mut saw_done = false;
            let mut msg = MSG::default();
            for _ in 0..40 {
                while PeekMessageW(
                    &mut msg,
                    Some(focus_hwnd),
                    WM_TRAY_WIN_SPACE_DONE,
                    WM_TRAY_WIN_SPACE_DONE,
                    PM_REMOVE,
                )
                .as_bool()
                {
                    saw_done = true;
                }
                if saw_done && !WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(saw_done, "WM_TRAY_WIN_SPACE_DONE must be posted on exit");
            assert!(
                !WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst),
                "WIN_SPACE_IN_FLIGHT must be cleared on cancel"
            );
        }
        let _ = DestroyWindow(focus_hwnd);
    }
}

#[test]
fn silent_switch_chord_parser_and_scancodes_cover_all_windows_modes() {
    assert_eq!(parse_toggle_language_hotkey(None), SwitchChord::WinSpace);
    assert_eq!(parse_toggle_language_hotkey(Some("")), SwitchChord::WinSpace);
    assert_eq!(
        parse_toggle_language_hotkey(Some("1")),
        SwitchChord::LeftAltShift
    );
    assert_eq!(
        parse_toggle_language_hotkey(Some(" 2 ")),
        SwitchChord::LeftCtrlShift
    );
    assert_eq!(
        parse_toggle_language_hotkey(Some("3")),
        SwitchChord::WinSpace
    );

    let alt_shift = build_switch_chord_inputs(SwitchChord::LeftAltShift);
    let ctrl_shift = build_switch_chord_inputs(SwitchChord::LeftCtrlShift);
    unsafe {
        assert_eq!(alt_shift[0].Anonymous.ki.wVk, VIRTUAL_KEY(0));
        assert_eq!(alt_shift[0].Anonymous.ki.wScan, 0x38);
        assert!((alt_shift[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
        assert_eq!(alt_shift[1].Anonymous.ki.wScan, 0x2A);
        assert!((alt_shift[1].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
        assert_eq!(alt_shift[2].Anonymous.ki.wScan, 0x2A);
        assert!((alt_shift[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
        assert_eq!(alt_shift[3].Anonymous.ki.wScan, 0x38);
        assert!((alt_shift[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);

        assert_eq!(ctrl_shift[0].Anonymous.ki.wVk, VIRTUAL_KEY(0));
        assert_eq!(ctrl_shift[0].Anonymous.ki.wScan, 0x1D);
        assert!((ctrl_shift[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
        assert_eq!(ctrl_shift[1].Anonymous.ki.wScan, 0x2A);
        assert_eq!(ctrl_shift[2].Anonymous.ki.wScan, 0x2A);
        assert!((ctrl_shift[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
        assert_eq!(ctrl_shift[3].Anonymous.ki.wScan, 0x1D);
        assert!((ctrl_shift[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
    }

    // ensure_silent_language_hotkey configures Language Hotkey to 1 (Left Alt+Shift)
    // so detect_silent_windows_switch_chord detects a silent chord out-of-the-box.
    ensure_silent_language_hotkey();
    let chord = detect_silent_windows_switch_chord();
    assert!(matches!(
        chord,
        SwitchChord::LeftAltShift | SwitchChord::LeftCtrlShift
    ));
}

#[test]
fn app_hotkey_modifier_matching_covers_all_modes() {
    use ultikey_core::config::AppToggleHotkey;
    let alt_z = app_hotkey_mode_code(AppToggleHotkey::AltZ);
    let ctrl_alt_z = app_hotkey_mode_code(AppToggleHotkey::CtrlAltZ);
    let ctrl_shift_z = app_hotkey_mode_code(AppToggleHotkey::CtrlShiftZ);
    let off = app_hotkey_mode_code(AppToggleHotkey::Disabled);

    // (ctrl, alt, shift, win)
    assert!(app_hotkey_modifiers_match(alt_z, false, true, false, false));
    assert!(!app_hotkey_modifiers_match(alt_z, true, true, false, false));
    assert!(!app_hotkey_modifiers_match(alt_z, false, true, true, false));
    assert!(!app_hotkey_modifiers_match(alt_z, false, true, false, true));
    assert!(!app_hotkey_modifiers_match(alt_z, false, false, false, false));

    assert!(app_hotkey_modifiers_match(ctrl_alt_z, true, true, false, false));
    assert!(!app_hotkey_modifiers_match(ctrl_alt_z, false, true, false, false));

    assert!(app_hotkey_modifiers_match(ctrl_shift_z, true, false, true, false));
    assert!(!app_hotkey_modifiers_match(ctrl_shift_z, true, true, true, false));

    assert!(!app_hotkey_modifiers_match(off, false, true, false, false));

    // Verify keydown state machine: first press triggers, repeat swallows without double-trigger,
    // and a lost key-up self-heals on the next plain 'z' so normal typing is never eaten.
    let swallow_up = AtomicBool::new(false);
    assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, true));
    assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, false));
    // Simulate lost Z key-up -> user types plain 'z' (matches = false) -> must pass through & clear flag.
    assert_eq!(step_app_hotkey_keydown(false, &swallow_up, true), (false, false));
    assert!(!swallow_up.load(Ordering::SeqCst));
    // Next hotkey chord works immediately again.
    assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, true));
}
