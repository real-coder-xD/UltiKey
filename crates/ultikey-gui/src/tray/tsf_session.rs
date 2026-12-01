// Rust | crates/ultikey-gui/src/tray/tsf_session.rs | STA-confined TSF profile session & activation sink

use super::*;

/// STA-confined TSF session owned exclusively by the tray thread so `EnumProfiles(0x042A)` sees
/// UltiKey's TSF TIP (`type=1`), `ActivateProfile(..., TF_IPPMF_FORSESSION)` runs on an active
/// TSF thread with a real `ITfDocumentMgr`, and external Windows `VIE`/`ENG` switches push
/// instant `OnActivated` callbacks.
#[implement(ITfInputProcessorProfileActivationSink)]
pub(super) struct TrayProfileSink {
    tray_hwnd_raw: isize,
}

impl ITfInputProcessorProfileActivationSink_Impl for TrayProfileSink_Impl {
    fn OnActivated(
        &self,
        _dwprofiletype: u32,
        langid: u16,
        _clsid: *const GUID,
        _catid: *const GUID,
        _guidprofile: *const GUID,
        _hkl: HKL,
        dwflags: u32,
    ) -> WinResult<()> {
        if (dwflags & TF_IPSINK_FLAG_ACTIVE) != 0
            && !IN_SELF_ACTIVATE.load(Ordering::SeqCst)
            && self.tray_hwnd_raw != 0
        {
            let is_vi = langid == LANGID_VIETNAMESE;
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.tray_hwnd_raw as *mut _)),
                    WM_TRAY_TSF_PROFILE_CHANGED,
                    WPARAM(usize::from(is_vi)),
                    LPARAM(langid as isize),
                );
            }
        }
        Ok(())
    }
}

pub(super) struct TrayTsfSession {
    thread_mgr: ITfThreadMgr,
    #[allow(dead_code)]
    doc_mgr: Option<ITfDocumentMgr>,
    pub(super) profile_mgr: ITfInputProcessorProfileMgr,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) sink_cookie: u32,
}

impl TrayTsfSession {
    pub(super) fn init(tray_hwnd: HWND) -> Option<Self> {
        unsafe {
            let thread_mgr: ITfThreadMgr =
                CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).ok()?;
            let client_id = thread_mgr.Activate().ok()?;
            let Ok(profile_mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                let _ = thread_mgr.Deactivate();
                return None;
            };

            let doc_mgr = thread_mgr.CreateDocumentMgr().ok().inspect(|dm| {
                let mut ctx = None;
                let mut cookie = 0u32;
                if dm
                    .CreateContext(client_id, 0, None, &mut ctx, &mut cookie)
                    .is_ok()
                    && let Some(c) = ctx
                {
                    let _ = dm.Push(&c);
                }
            });

            let sink_cookie = if !tray_hwnd.0.is_null()
                && let Ok(src) = thread_mgr.cast::<ITfSource>()
            {
                let sink: ITfInputProcessorProfileActivationSink = TrayProfileSink {
                    tray_hwnd_raw: tray_hwnd.0 as isize,
                }
                .into();
                src.AdviseSink(&ITfInputProcessorProfileActivationSink::IID, &sink)
                    .unwrap_or(TF_INVALID_COOKIE)
            } else {
                TF_INVALID_COOKIE
            };

            Some(Self {
                thread_mgr,
                doc_mgr,
                profile_mgr,
                sink_cookie,
            })
        }
    }

    #[cfg(test)]
    pub(super) fn focus_document(&self) {
        if let Some(ref dm) = self.doc_mgr {
            unsafe {
                let _ = self.thread_mgr.SetFocus(dm);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn select_profile(
        &self,
        to_vietnamese: bool,
        target_hkl: Option<HKL>,
    ) -> Option<TF_INPUTPROCESSORPROFILE> {
        let target_langid = target_hkl.map(hkl_langid).unwrap_or(if to_vietnamese {
            LANGID_VIETNAMESE
        } else {
            LANGID_ENGLISH_US
        });
        unsafe {
            let enum_prof = self.profile_mgr.EnumProfiles(target_langid).ok()?;
            let mut best: Option<TF_INPUTPROCESSORPROFILE> = None;
            loop {
                let mut arr = [TF_INPUTPROCESSORPROFILE::default(); 8];
                let mut fetched = 0u32;
                let hr = enum_prof.Next(&mut arr, &mut fetched);
                if fetched == 0 {
                    break;
                }
                for p in &arr[..fetched as usize] {
                    if p.langid != target_langid {
                        continue;
                    }
                    if to_vietnamese {
                        if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
                            && p.clsid == CLSID_ULTIKEY_TEXT_SERVICE
                            && p.guidProfile == GUID_ULTIKEY_PROFILE
                        {
                            return Some(*p);
                        }
                        if best.is_none() {
                            best = Some(*p);
                        }
                    } else if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                        if target_hkl.is_none_or(|h| p.hkl == h) {
                            return Some(*p);
                        }
                        if best.is_none() {
                            best = Some(*p);
                        }
                    } else if best.is_none() {
                        best = Some(*p);
                    }
                }
                if hr.is_err() || fetched < 8 {
                    break;
                }
            }
            best
        }
    }

    #[cfg(test)]
    pub(super) fn activate_profile(&self, to_vietnamese: bool, target_hkl: Option<HKL>) -> bool {
        struct SelfActivateGuard;
        impl Drop for SelfActivateGuard {
            fn drop(&mut self) {
                IN_SELF_ACTIVATE.store(false, Ordering::SeqCst);
            }
        }
        IN_SELF_ACTIVATE.store(true, Ordering::SeqCst);
        let _guard = SelfActivateGuard;

        let target_langid = target_hkl.map(hkl_langid).unwrap_or(if to_vietnamese {
            LANGID_VIETNAMESE
        } else {
            LANGID_ENGLISH_US
        });

        unsafe {
            // 1. Prefer exact registered TF_INPUTPROCESSORPROFILE from EnumProfiles (now sees UltiKey TIP!)
            if let Some(p) = self.select_profile(to_vietnamese, target_hkl) {
                let flags = if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                    TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
                } else {
                    TF_IPPMF_FORSESSION
                };
                if self
                    .profile_mgr
                    .ActivateProfile(
                        p.dwProfileType,
                        p.langid,
                        &p.clsid,
                        &p.guidProfile,
                        p.hkl,
                        flags,
                    )
                    .is_ok()
                {
                    return true;
                }
            }

            // 2. Direct ActivateProfile fallback
            let direct = if to_vietnamese {
                self.profile_mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_VIETNAMESE,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    &GUID_ULTIKEY_PROFILE,
                    HKL(std::ptr::null_mut()),
                    TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE,
                )
            } else {
                let zero = GUID::zeroed();
                let hkl = target_hkl.unwrap_or(HKL(0x0409_0409usize as *mut _));
                self.profile_mgr.ActivateProfile(
                    TF_PROFILETYPE_KEYBOARDLAYOUT,
                    target_langid,
                    &zero,
                    &zero,
                    hkl,
                    TF_IPPMF_FORSESSION,
                )
            };
            if direct.is_ok() {
                return true;
            }

            // 3. Legacy ITfInputProcessorProfiles::ChangeCurrentLanguage fallback
            if let Ok(profs) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) && profs.ChangeCurrentLanguage(target_langid).is_ok()
            {
                return true;
            }

            if let Err(err) = direct {
                log_line(
                    LogLevel::Warn,
                    "ultikey-gui",
                    None,
                    &format!(
                        "TSF ActivateProfile(to_vi={to_vietnamese}, lang=0x{target_langid:04X}) failed: {err:?}"
                    ),
                );
            }
            false
        }
    }

    pub(super) fn shutdown(self) {
        unsafe {
            if self.sink_cookie != TF_INVALID_COOKIE
                && let Ok(src) = self.thread_mgr.cast::<ITfSource>()
            {
                let _ = src.UnadviseSink(self.sink_cookie);
            }
            let _ = self.thread_mgr.Deactivate();
        }
    }
}

thread_local! {
    pub(super) static TRAY_TSF: RefCell<Option<TrayTsfSession>> = const { RefCell::new(None) };
}
