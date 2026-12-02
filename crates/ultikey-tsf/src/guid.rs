// Rust | crates/ultikey-tsf/src/guid.rs | Windows TSF GUIDs & Language Constants

use windows_core::GUID;

/// COM CLSID for UltiKey Text Service (`{B9E47A10-6C21-4F3A-9D82-1A4E55F80C01}`)
pub const CLSID_ULTIKEY_TEXT_SERVICE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C01);

/// TSF Language Profile GUID (`{B9E47A10-6C21-4F3A-9D82-1A4E55F80C02}`)
pub const GUID_ULTIKEY_PROFILE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C02);

/// TSF Preserved Key GUID for `Alt+Z` per-app Vietnamese/English toggle (`{B9E47A10-6C21-4F3A-9D82-1A4E55F80C03}`)
pub const GUID_PRESERVEDKEY_ALT_Z: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C03);

/// TSF Display Attribute GUID for composing-word dotted underline (`{B9E47A10-6C21-4F3A-9D82-1A4E55F80C04}`)
pub const GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT: GUID =
    GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C04);

/// Vietnamese (Vietnam) LANGID = 0x042A
pub const LANGID_VIETNAMESE: u16 = 0x042A;

pub const SERVICE_DESC: &str = "UltiKey Vietnamese IME";
pub const PROFILE_NAME: &str = "UltiKey (Telex/VNI)";

pub fn format_guid_braced(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}
