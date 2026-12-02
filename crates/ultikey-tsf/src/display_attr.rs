// Rust | crates/ultikey-tsf/src/display_attr.rs | Native TSF ITfDisplayAttributeInfo & Enumerator for composing underline

use crate::guid::GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT;
use std::cell::Cell;
use windows::Win32::Foundation::{E_INVALIDARG, S_FALSE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl,
    ITfCategoryMgr, ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl, TF_ATTR_INPUT,
    TF_CT_NONE, TF_DA_COLOR, TF_DISPLAYATTRIBUTE, TF_LS_SOLID,
};
use windows_core::{BOOL, BSTR, GUID, Result, implement};

pub fn default_input_display_attribute() -> TF_DISPLAYATTRIBUTE {
    TF_DISPLAYATTRIBUTE {
        crText: TF_DA_COLOR {
            r#type: TF_CT_NONE,
            ..Default::default()
        },
        crBk: TF_DA_COLOR {
            r#type: TF_CT_NONE,
            ..Default::default()
        },
        lsStyle: TF_LS_SOLID,
        fBoldLine: BOOL(0),
        crLine: TF_DA_COLOR {
            r#type: TF_CT_NONE,
            ..Default::default()
        },
        bAttr: TF_ATTR_INPUT,
    }
}

/// Register UltiKey's composing-word display attribute GUID with TSF's global `ITfCategoryMgr`
/// and return its `TfGuidAtom` (`u32`) for `GUID_PROP_ATTRIBUTE` values.
pub fn register_display_attribute_atom() -> Option<u32> {
    let cat_mgr: ITfCategoryMgr =
        unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER).ok()? };
    unsafe { cat_mgr.RegisterGUID(&GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT).ok() }
}

#[implement(ITfDisplayAttributeInfo)]
pub struct UltiKeyDisplayAttributeInfo {
    attr: Cell<TF_DISPLAYATTRIBUTE>,
}

impl UltiKeyDisplayAttributeInfo {
    pub fn create() -> ITfDisplayAttributeInfo {
        crate::dll_add_ref();
        Self {
            attr: Cell::new(default_input_display_attribute()),
        }
        .into()
    }
}

impl Drop for UltiKeyDisplayAttributeInfo {
    fn drop(&mut self) {
        crate::dll_release();
    }
}

impl ITfDisplayAttributeInfo_Impl for UltiKeyDisplayAttributeInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("UltiKey Input Underline"))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if pda.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            *pda = self.attr.get();
        }
        Ok(())
    }

    fn SetAttributeInfo(&self, pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        if pda.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            self.attr.set(*pda);
        }
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.attr.set(default_input_display_attribute());
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
pub struct UltiKeyEnumDisplayAttributeInfo {
    index: Cell<u32>,
}

impl UltiKeyEnumDisplayAttributeInfo {
    pub fn create(index: u32) -> IEnumTfDisplayAttributeInfo {
        crate::dll_add_ref();
        Self {
            index: Cell::new(index),
        }
        .into()
    }
}

impl Drop for UltiKeyEnumDisplayAttributeInfo {
    fn drop(&mut self) {
        crate::dll_release();
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for UltiKeyEnumDisplayAttributeInfo_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(UltiKeyEnumDisplayAttributeInfo::create(self.index.get()))
    }

    fn Next(
        &self,
        ulcount: u32,
        rginfo: *mut Option<ITfDisplayAttributeInfo>,
        pcfetched: *mut u32,
    ) -> Result<()> {
        if ulcount > 0 && rginfo.is_null() {
            return Err(E_INVALIDARG.into());
        }
        if ulcount > 1 && pcfetched.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut fetched = 0u32;
        while fetched < ulcount && self.index.get() == 0 {
            let info = UltiKeyDisplayAttributeInfo::create();
            unsafe {
                rginfo.add(fetched as usize).write(Some(info));
            }
            self.index.set(1);
            fetched += 1;
        }
        if !pcfetched.is_null() {
            unsafe {
                *pcfetched = fetched;
            }
        }
        if fetched == ulcount {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }

    fn Reset(&self) -> Result<()> {
        self.index.set(0);
        Ok(())
    }

    fn Skip(&self, ulcount: u32) -> Result<()> {
        if ulcount == 0 {
            return Ok(());
        }
        if self.index.get() == 0 {
            self.index.set(1);
            if ulcount == 1 {
                return Ok(());
            }
        }
        Err(S_FALSE.into())
    }
}
