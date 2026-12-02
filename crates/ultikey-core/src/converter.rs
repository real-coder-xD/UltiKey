// Rust | crates/ultikey-core/src/converter.rs | pure Rust | Vietnamese TCVN3/VNI-Windows -> Unicode converter & text toolkit

use crate::tables::{BaseVowel, Tone, decompose_vowel};

/// Normalize Vietnamese Unicode NFD (tổ hợp — commonly pasted from macOS / PDFs) into standard
/// precomposed Unicode NFC (dựng sẵn), accepting combining diacritics in any order.
pub fn nfd_to_nfc(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];

        // Handle decomposed `d`/`D` + combining short stroke overlay (U+0335) -> `đ`/`Đ`
        if (ch == 'd' || ch == 'D') && chars.get(i + 1) == Some(&'\u{0335}') {
            out.push(if ch == 'D' { 'Đ' } else { 'đ' });
            i += 2;
            continue;
        }

        if let Some((mut base, mut tone, upper)) = decompose_vowel(ch) {
            let mut j = i + 1;
            let mut leftovers: Vec<char> = Vec::new();
            let mut combined = false;

            while j < chars.len() {
                let m = chars[j];
                if !('\u{0300}'..='\u{036F}').contains(&m) {
                    break;
                }
                let merged = match m {
                    '\u{0302}' => match base {
                        BaseVowel::A => {
                            base = BaseVowel::ACirc;
                            true
                        }
                        BaseVowel::E => {
                            base = BaseVowel::ECirc;
                            true
                        }
                        BaseVowel::O => {
                            base = BaseVowel::OCirc;
                            true
                        }
                        _ => false,
                    },
                    '\u{0306}' => match base {
                        BaseVowel::A => {
                            base = BaseVowel::ABreve;
                            true
                        }
                        _ => false,
                    },
                    '\u{031B}' => match base {
                        BaseVowel::O => {
                            base = BaseVowel::OHorn;
                            true
                        }
                        BaseVowel::U => {
                            base = BaseVowel::UHorn;
                            true
                        }
                        _ => false,
                    },
                    '\u{0301}' if tone == Tone::None => {
                        tone = Tone::Acute;
                        true
                    }
                    '\u{0300}' if tone == Tone::None => {
                        tone = Tone::Grave;
                        true
                    }
                    '\u{0309}' if tone == Tone::None => {
                        tone = Tone::Hook;
                        true
                    }
                    '\u{0303}' if tone == Tone::None => {
                        tone = Tone::Tilde;
                        true
                    }
                    '\u{0323}' if tone == Tone::None => {
                        tone = Tone::DotBelow;
                        true
                    }
                    _ => false,
                };
                if merged {
                    combined = true;
                } else {
                    leftovers.push(m);
                }
                j += 1;
            }

            if combined {
                out.push(base.compose(tone, upper));
                for l in leftovers {
                    out.push(l);
                }
                i = j;
                continue;
            }
        }

        out.push(ch);
        i += 1;
    }

    out
}

/// Convert legacy TCVN3 (ABC / .VnTime / .VnArial) string to standard Unicode UTF-8.
pub fn tcvn3_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        let mapped = match ch {
            '\u{00A1}' => 'Ă', '\u{00A2}' => 'Â', '\u{00A3}' => 'Ê', '\u{00A4}' => 'Ô',
            '\u{00A5}' => 'Ơ', '\u{00A6}' => 'Ư', '\u{00A7}' => 'Đ',
            '\u{00A8}' => 'ă', '\u{00A9}' => 'â', '\u{00AA}' => 'ê', '\u{00AB}' => 'ô',
            '\u{00AC}' => 'ơ', '\u{00AD}' => 'ư', '\u{00AE}' => 'đ',
            '\u{00B5}' => 'à', '\u{00B6}' => 'ả', '\u{00B7}' => 'ã', '\u{00B8}' => 'á', '\u{00B9}' => 'ạ',
            '\u{00BB}' => 'ằ', '\u{00BC}' => 'ẳ', '\u{00BD}' => 'ẵ', '\u{00BE}' => 'ắ', '\u{00C6}' => 'ặ',
            '\u{00C7}' => 'ầ', '\u{00C8}' => 'ẩ', '\u{00C9}' => 'ẫ', '\u{00CA}' => 'ấ', '\u{00CB}' => 'ậ',
            '\u{00CC}' => 'è', '\u{00CE}' => 'ẻ', '\u{00CF}' => 'ẽ', '\u{00D0}' => 'é', '\u{00D1}' => 'ẹ',
            '\u{00D2}' => 'ề', '\u{00D3}' => 'ể', '\u{00D4}' => 'ễ', '\u{00D5}' => 'ế', '\u{00D6}' => 'ệ',
            '\u{00D7}' => 'ì', '\u{00D8}' => 'ỉ', '\u{00DC}' => 'ĩ', '\u{00DD}' => 'í', '\u{00DE}' => 'ị',
            '\u{00DF}' => 'ò', '\u{00E1}' => 'ỏ', '\u{00E2}' => 'õ', '\u{00E3}' => 'ó', '\u{00E4}' => 'ọ',
            '\u{00E5}' => 'ồ', '\u{00E6}' => 'ổ', '\u{00E7}' => 'ỗ', '\u{00E8}' => 'ố', '\u{00E9}' => 'ộ',
            '\u{00EA}' => 'ờ', '\u{00EB}' => 'ở', '\u{00EC}' => 'ỡ', '\u{00ED}' => 'ớ', '\u{00EE}' => 'ợ',
            '\u{00EF}' => 'ù', '\u{00F1}' => 'ủ', '\u{00F2}' => 'ũ', '\u{00F3}' => 'ú', '\u{00F4}' => 'ụ',
            '\u{00F5}' => 'ừ', '\u{00F6}' => 'ử', '\u{00F7}' => 'ữ', '\u{00F8}' => 'ứ', '\u{00F9}' => 'ự',
            '\u{00FA}' => 'ỳ', '\u{00FB}' => 'ỷ', '\u{00FC}' => 'ỹ', '\u{00FD}' => 'ý', '\u{00FE}' => 'ỵ',
            other => other,
        };
        out.push(mapped);
    }
    out
}

/// Convert legacy VNI-Windows (VNI-Times) string to standard Unicode UTF-8.
pub fn vni_windows_to_unicode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();

        if let Some(n) = next {
            let pair: Option<char> = match (c, n) {
                // a / A
                ('a', 'ù') => Some('á'), ('a', 'ø') => Some('à'), ('a', 'û') => Some('ả'), ('a', 'õ') => Some('ã'), ('a', 'ï') => Some('ạ'),
                ('a', 'â') => Some('â'), ('a', 'á') => Some('ấ'), ('a', 'à') => Some('ầ'), ('a', 'å') => Some('ẩ'), ('a', 'ã') => Some('ẫ'), ('a', 'ä') => Some('ậ'),
                ('a', 'ê') => Some('ă'), ('a', 'é') => Some('ắ'), ('a', 'è') => Some('ằ'), ('a', 'ú') => Some('ẳ'), ('a', 'ü') => Some('ẵ'), ('a', 'ë') => Some('ặ'),
                ('A', 'Ù') => Some('Á'), ('A', 'Ø') => Some('À'), ('A', 'Û') => Some('Ả'), ('A', 'Õ') => Some('Ã'), ('A', 'Ï') => Some('Ạ'),
                ('A', 'Â') => Some('Â'), ('A', 'Á') => Some('Ấ'), ('A', 'À') => Some('Ầ'), ('A', 'Å') => Some('Ẩ'), ('A', 'Ã') => Some('Ẫ'), ('A', 'Ä') => Some('Ậ'),
                ('A', 'Ê') => Some('Ă'), ('A', 'É') => Some('Ắ'), ('A', 'È') => Some('Ằ'), ('A', 'Ú') => Some('Ẳ'), ('A', 'Ü') => Some('Ẵ'), ('A', 'Ë') => Some('Ặ'),
                // e / E
                ('e', 'ù') => Some('é'), ('e', 'ø') => Some('è'), ('e', 'û') => Some('ẻ'), ('e', 'õ') => Some('ẽ'), ('e', 'ï') => Some('ẹ'),
                ('e', 'â') => Some('ê'), ('e', 'á') => Some('ế'), ('e', 'à') => Some('ề'), ('e', 'å') => Some('ể'), ('e', 'ã') => Some('ễ'), ('e', 'ä') => Some('ệ'),
                ('E', 'Ù') => Some('É'), ('E', 'Ø') => Some('È'), ('E', 'Û') => Some('Ẻ'), ('E', 'Õ') => Some('Ẽ'), ('E', 'Ï') => Some('Ẹ'),
                ('E', 'Â') => Some('Ê'), ('E', 'Á') => Some('Ế'), ('E', 'À') => Some('Ề'), ('E', 'Å') => Some('Ể'), ('E', 'Ã') => Some('Ễ'), ('E', 'Ä') => Some('Ệ'),
                // o / O
                ('o', 'ù') => Some('ó'), ('o', 'ø') => Some('ò'), ('o', 'û') => Some('ỏ'), ('o', 'õ') => Some('õ'), ('o', 'ï') => Some('ọ'),
                ('o', 'â') => Some('ô'), ('o', 'á') => Some('ố'), ('o', 'à') => Some('ồ'), ('o', 'å') => Some('ổ'), ('o', 'ã') => Some('ỗ'), ('o', 'ä') => Some('ộ'),
                ('O', 'Ù') => Some('Ó'), ('O', 'Ø') => Some('Ò'), ('O', 'Û') => Some('Ỏ'), ('O', 'Õ') => Some('Õ'), ('O', 'Ï') => Some('Ọ'),
                ('O', 'Â') => Some('Ô'), ('O', 'Á') => Some('Ố'), ('O', 'À') => Some('Ồ'), ('O', 'Å') => Some('Ổ'), ('O', 'Ã') => Some('Ỗ'), ('O', 'Ä') => Some('Ộ'),
                // ơ / Ơ (encoded as ô / Ô in VNI-Windows)
                ('ô', 'ù') => Some('ớ'), ('ô', 'ø') => Some('ờ'), ('ô', 'û') => Some('ở'), ('ô', 'õ') => Some('ỡ'), ('ô', 'ï') => Some('ợ'),
                ('Ô', 'Ù') => Some('Ớ'), ('Ô', 'Ø') => Some('Ờ'), ('Ô', 'Û') => Some('Ở'), ('Ô', 'Õ') => Some('Ỡ'), ('Ô', 'Ï') => Some('Ợ'),
                // u / U
                ('u', 'ù') => Some('ú'), ('u', 'ø') => Some('ù'), ('u', 'û') => Some('ủ'), ('u', 'õ') => Some('ũ'), ('u', 'ï') => Some('ụ'),
                ('U', 'Ù') => Some('Ú'), ('U', 'Ø') => Some('Ù'), ('U', 'Û') => Some('Ủ'), ('U', 'Õ') => Some('Ũ'), ('U', 'Ï') => Some('Ụ'),
                // ư / Ư (encoded as ö / Ö in VNI-Windows)
                ('ö', 'ù') => Some('ứ'), ('ö', 'ø') => Some('ừ'), ('ö', 'û') => Some('ử'), ('ö', 'õ') => Some('ữ'), ('ö', 'ï') => Some('ự'),
                ('Ö', 'Ù') => Some('Ứ'), ('Ö', 'Ø') => Some('Ừ'), ('Ö', 'Û') => Some('Ử'), ('Ö', 'Õ') => Some('Ữ'), ('Ö', 'Ï') => Some('Ự'),
                // y / Y
                ('y', 'ù') => Some('ý'), ('y', 'ø') => Some('ỳ'), ('y', 'û') => Some('ỷ'), ('y', 'õ') => Some('ỹ'), ('y', 'ï') => Some('ỵ'),
                ('Y', 'Ù') => Some('Ý'), ('Y', 'Ø') => Some('Ỳ'), ('Y', 'Û') => Some('Ỷ'), ('Y', 'Õ') => Some('Ỹ'), ('Y', 'Ï') => Some('Ỵ'),
                _ => None,
            };
            if let Some(ch) = pair {
                out.push(ch);
                i += 2;
                continue;
            }
        }

        let single = match c {
            'ñ' => 'đ', 'Ñ' => 'Đ',
            'ô' => 'ơ', 'Ô' => 'Ơ',
            'ö' => 'ư', 'Ö' => 'Ư',
            'í' => 'í', 'ì' => 'ì', 'æ' => 'ỉ', 'ó' => 'ĩ', 'ò' => 'ị',
            'Í' => 'Í', 'Ì' => 'Ì', 'Æ' => 'Ỉ', 'Ó' => 'Ĩ', 'Ò' => 'Ị',
            'î' => 'ỵ', 'Î' => 'Ỵ',
            other => other,
        };
        out.push(single);
        i += 1;
    }
    out
}

/// Convert standard Unicode UTF-8 to legacy TCVN3 (ABC / `.VnTime` / AutoCAD).
/// Matches the official ABC specification (uppercase accented vowels map to TCVN3 lowercase slots).
pub fn unicode_to_tcvn3(input: &str) -> String {
    let normalized = nfd_to_nfc(input);
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        let mapped = match ch {
            'Ă' => '\u{00A1}', 'Â' => '\u{00A2}', 'Ê' => '\u{00A3}', 'Ô' => '\u{00A4}',
            'Ơ' => '\u{00A5}', 'Ư' => '\u{00A6}', 'Đ' => '\u{00A7}',
            'ă' => '\u{00A8}', 'â' => '\u{00A9}', 'ê' => '\u{00AA}', 'ô' => '\u{00AB}',
            'ơ' => '\u{00AC}', 'ư' => '\u{00AD}', 'đ' => '\u{00AE}',
            'à' | 'À' => '\u{00B5}', 'ả' | 'Ả' => '\u{00B6}', 'ã' | 'Ã' => '\u{00B7}', 'á' | 'Á' => '\u{00B8}', 'ạ' | 'Ạ' => '\u{00B9}',
            'ằ' | 'Ằ' => '\u{00BB}', 'ẳ' | 'Ẳ' => '\u{00BC}', 'ẵ' | 'Ẵ' => '\u{00BD}', 'ắ' | 'Ắ' => '\u{00BE}', 'ặ' | 'Ặ' => '\u{00C6}',
            'ầ' | 'Ầ' => '\u{00C7}', 'ẩ' | 'Ẩ' => '\u{00C8}', 'ẫ' | 'Ẫ' => '\u{00C9}', 'ấ' | 'Ấ' => '\u{00CA}', 'ậ' | 'Ậ' => '\u{00CB}',
            'è' | 'È' => '\u{00CC}', 'ẻ' | 'Ẻ' => '\u{00CE}', 'ẽ' | 'Ẽ' => '\u{00CF}', 'é' | 'É' => '\u{00D0}', 'ẹ' | 'Ẹ' => '\u{00D1}',
            'ề' | 'Ề' => '\u{00D2}', 'ể' | 'Ể' => '\u{00D3}', 'ễ' | 'Ễ' => '\u{00D4}', 'ế' | 'Ế' => '\u{00D5}', 'ệ' | 'Ệ' => '\u{00D6}',
            'ì' | 'Ì' => '\u{00D7}', 'ỉ' | 'Ỉ' => '\u{00D8}', 'ĩ' | 'Ĩ' => '\u{00DC}', 'í' | 'Í' => '\u{00DD}', 'ị' | 'Ị' => '\u{00DE}',
            'ò' | 'Ò' => '\u{00DF}', 'ỏ' | 'Ỏ' => '\u{00E1}', 'õ' | 'Õ' => '\u{00E2}', 'ó' | 'Ó' => '\u{00E3}', 'ọ' | 'Ọ' => '\u{00E4}',
            'ồ' | 'Ồ' => '\u{00E5}', 'ổ' | 'Ổ' => '\u{00E6}', 'ỗ' | 'Ỗ' => '\u{00E7}', 'ố' | 'Ố' => '\u{00E8}', 'ộ' | 'Ộ' => '\u{00E9}',
            'ờ' | 'Ờ' => '\u{00EA}', 'ở' | 'Ở' => '\u{00EB}', 'ỡ' | 'Ỡ' => '\u{00EC}', 'ớ' | 'Ớ' => '\u{00ED}', 'ợ' | 'Ợ' => '\u{00EE}',
            'ù' | 'Ù' => '\u{00EF}', 'ủ' | 'Ủ' => '\u{00F1}', 'ũ' | 'Ũ' => '\u{00F2}', 'ú' | 'Ú' => '\u{00F3}', 'ụ' | 'Ụ' => '\u{00F4}',
            'ừ' | 'Ừ' => '\u{00F5}', 'ử' | 'Ử' => '\u{00F6}', 'ữ' | 'Ữ' => '\u{00F7}', 'ứ' | 'Ứ' => '\u{00F8}', 'ự' | 'Ự' => '\u{00F9}',
            'ỳ' | 'Ỳ' => '\u{00FA}', 'ỷ' | 'Ỷ' => '\u{00FB}', 'ỹ' | 'Ỹ' => '\u{00FC}', 'ý' | 'Ý' => '\u{00FD}', 'ỵ' | 'Ỵ' => '\u{00FE}',
            other => other,
        };
        out.push(mapped);
    }
    out
}

/// Convert standard Unicode UTF-8 to legacy VNI-Windows (`VNI-Times`) preserving full uppercase/lowercase fidelity.
pub fn unicode_to_vni_windows(input: &str) -> String {
    let normalized = nfd_to_nfc(input);
    let mut out = String::with_capacity(normalized.len() * 2);
    for ch in normalized.chars() {
        let mapped: Option<&str> = match ch {
            'đ' => Some("ñ"), 'Đ' => Some("Ñ"),
            // a / A
            'á' => Some("aù"), 'à' => Some("aø"), 'ả' => Some("aû"), 'ã' => Some("aõ"), 'ạ' => Some("aï"),
            'â' => Some("aâ"), 'ấ' => Some("aá"), 'ầ' => Some("aà"), 'ẩ' => Some("aå"), 'ẫ' => Some("aã"), 'ậ' => Some("aä"),
            'ă' => Some("aê"), 'ắ' => Some("aé"), 'ằ' => Some("aè"), 'ẳ' => Some("aú"), 'ẵ' => Some("aü"), 'ặ' => Some("aë"),
            'Á' => Some("AÙ"), 'À' => Some("AØ"), 'Ả' => Some("AÛ"), 'Ã' => Some("AÕ"), 'Ạ' => Some("AÏ"),
            'Â' => Some("AÂ"), 'Ấ' => Some("AÁ"), 'Ầ' => Some("AÀ"), 'Ẩ' => Some("AÅ"), 'Ẫ' => Some("AÃ"), 'Ậ' => Some("AÄ"),
            'Ă' => Some("AÊ"), 'Ắ' => Some("AÉ"), 'Ằ' => Some("AÈ"), 'Ẳ' => Some("AÚ"), 'Ẵ' => Some("AÜ"), 'Ặ' => Some("AË"),
            // e / E
            'é' => Some("eù"), 'è' => Some("eø"), 'ẻ' => Some("eû"), 'ẽ' => Some("eõ"), 'ẹ' => Some("eï"),
            'ê' => Some("eâ"), 'ế' => Some("eá"), 'ề' => Some("eà"), 'ể' => Some("eå"), 'ễ' => Some("eã"), 'ệ' => Some("eä"),
            'É' => Some("EÙ"), 'È' => Some("EØ"), 'Ẻ' => Some("EÛ"), 'Ẽ' => Some("EÕ"), 'Ẹ' => Some("EÏ"),
            'Ê' => Some("EÂ"), 'Ế' => Some("EÁ"), 'Ề' => Some("EÀ"), 'Ể' => Some("EÅ"), 'Ễ' => Some("EÃ"), 'Ệ' => Some("EÄ"),
            // i / I
            'í' => Some("í"), 'ì' => Some("ì"), 'ỉ' => Some("æ"), 'ĩ' => Some("ó"), 'ị' => Some("ò"),
            'Í' => Some("Í"), 'Ì' => Some("Ì"), 'Ỉ' => Some("Æ"), 'Ĩ' => Some("Ó"), 'Ị' => Some("Ò"),
            // o / O / ô / Ô
            'ó' => Some("où"), 'ò' => Some("oø"), 'ỏ' => Some("oû"), 'õ' => Some("oõ"), 'ọ' => Some("oï"),
            'ô' => Some("oâ"), 'ố' => Some("oá"), 'ồ' => Some("oà"), 'ổ' => Some("oå"), 'ỗ' => Some("oã"), 'ộ' => Some("oä"),
            'Ó' => Some("OÙ"), 'Ò' => Some("OØ"), 'Ỏ' => Some("OÛ"), 'Õ' => Some("OÕ"), 'Ọ' => Some("OÏ"),
            'Ô' => Some("OÂ"), 'Ố' => Some("OÁ"), 'Ồ' => Some("OÀ"), 'Ổ' => Some("OÅ"), 'Ỗ' => Some("OÃ"), 'Ộ' => Some("OÄ"),
            // ơ / Ơ
            'ơ' => Some("ô"), 'ớ' => Some("ôù"), 'ờ' => Some("ôø"), 'ở' => Some("ôû"), 'ỡ' => Some("ôõ"), 'ợ' => Some("ôï"),
            'Ơ' => Some("Ô"), 'Ớ' => Some("ÔÙ"), 'Ờ' => Some("ÔØ"), 'Ở' => Some("ÔÛ"), 'Ỡ' => Some("ÔÕ"), 'Ợ' => Some("ÔÏ"),
            // u / U
            'ú' => Some("uù"), 'ù' => Some("uø"), 'ủ' => Some("uû"), 'ũ' => Some("uõ"), 'ụ' => Some("uï"),
            'Ú' => Some("UÙ"), 'Ù' => Some("UØ"), 'Ủ' => Some("UÛ"), 'Ũ' => Some("UÕ"), 'Ụ' => Some("UÏ"),
            // ư / Ư
            'ư' => Some("ö"), 'ứ' => Some("öù"), 'ừ' => Some("öø"), 'ử' => Some("öû"), 'ữ' => Some("öõ"), 'ự' => Some("öï"),
            'Ư' => Some("Ö"), 'Ứ' => Some("ÖÙ"), 'Ừ' => Some("ÖØ"), 'Ử' => Some("ÖÛ"), 'Ữ' => Some("ÖÕ"), 'Ự' => Some("ÖÏ"),
            // y / Y
            'ý' => Some("yù"), 'ỳ' => Some("yø"), 'ỷ' => Some("yû"), 'ỹ' => Some("yõ"), 'ỵ' => Some("yï"),
            'Ý' => Some("YÙ"), 'Ỳ' => Some("YØ"), 'Ỷ' => Some("YÛ"), 'Ỹ' => Some("YÕ"), 'Ỵ' => Some("YÏ"),
            _ => None,
        };
        if let Some(s) = mapped {
            out.push_str(s);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Convert legacy VIQR (RFC 1456: `Tie^'ng Vie^.t dd` -> `Tiếng Việt đ`) to standard Unicode UTF-8.
/// Supports `\` punctuation escapes (`\.`, `\?`, `\'`, `\^`, `\(`, `\+`, `\~`, `\\`) and preserves URLs.
pub fn viqr_to_unicode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0usize;

    while i < chars.len() {
        // Preserve URLs verbatim (`http://...`, `https://...`)
        if chars[i..].starts_with(&['h', 't', 't', 'p', ':', '/', '/'])
            || chars[i..].starts_with(&['h', 't', 't', 'p', 's', ':', '/', '/'])
        {
            while i < chars.len() && !chars[i].is_whitespace() {
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }

        let ch = chars[i];

        // Backslash escape for literal punctuation & `d\d` (RFC 1456)
        if ch == '\\'
            && let Some(&next) = chars.get(i + 1)
            && matches!(
                next,
                '.' | '?' | '\'' | '`' | '~' | '^' | '(' | '+' | '\\' | 'd' | 'D'
            )
        {
            out.push(next);
            i += 2;
            continue;
        }

        // `dd` -> `đ`, `DD` / `Dd` -> `Đ` ONLY at word start (never corrupts English `add`, `odd`, `middle`)
        if (ch == 'd' || ch == 'D')
            && (i == 0 || !chars[i - 1].is_alphabetic())
            && let Some(&next) = chars.get(i + 1)
            && (next == 'd' || next == 'D')
            && (ch == 'D' || next == 'd')
        {
            out.push(if ch == 'D' { 'Đ' } else { 'đ' });
            i += 2;
            continue;
        }

        // Vowel + optional shape (`^`, `(`, `+`) and/or tone (`'`, `` ` ``, `?`, `~`, `.`) in either order
        if let Some((mut base, mut tone, upper)) = decompose_vowel(ch) {
            let mut j = i + 1;
            let mut changed = false;

            for _ in 0..2 {
                let Some(&m) = chars.get(j) else {
                    break;
                };
                let applied = match m {
                    '^' => match base {
                        BaseVowel::A => {
                            base = BaseVowel::ACirc;
                            true
                        }
                        BaseVowel::E => {
                            base = BaseVowel::ECirc;
                            true
                        }
                        BaseVowel::O => {
                            base = BaseVowel::OCirc;
                            true
                        }
                        _ => false,
                    },
                    '(' => match base {
                        BaseVowel::A => {
                            base = BaseVowel::ABreve;
                            true
                        }
                        _ => false,
                    },
                    '+' => match base {
                        BaseVowel::O => {
                            base = BaseVowel::OHorn;
                            true
                        }
                        BaseVowel::U => {
                            base = BaseVowel::UHorn;
                            true
                        }
                        _ => false,
                    },
                    '\'' if tone == Tone::None => {
                        tone = Tone::Acute;
                        true
                    }
                    '`' if tone == Tone::None => {
                        tone = Tone::Grave;
                        true
                    }
                    '?' if tone == Tone::None => {
                        tone = Tone::Hook;
                        true
                    }
                    '~' if tone == Tone::None => {
                        tone = Tone::Tilde;
                        true
                    }
                    '.' if tone == Tone::None => {
                        tone = Tone::DotBelow;
                        true
                    }
                    _ => false,
                };
                if applied {
                    changed = true;
                    j += 1;
                } else {
                    break;
                }
            }

            if changed {
                out.push(base.compose(tone, upper));
                i = j;
                continue;
            }
        }

        out.push(ch);
        i += 1;
    }

    out
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decode a single Windows-1252 (CP1252) byte cleanly: maps `0x80..=0x9F` to proper Unicode
/// typographic characters (`€`, `…`, `‘`, `’`, `“`, `”`, `–`, `—`) instead of C1 control codes,
/// while mapping `0xA0..=0xFF` 1-to-1 to `U+00A0..=U+00FF` (preserving TCVN3 & VNI-Windows slots).
pub fn decode_cp1252_byte(b: u8) -> char {
    const CP1252_80_9F: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
        '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
        '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
        '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    if (0x80..=0x9F).contains(&b) {
        CP1252_80_9F[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// Decode raw Windows-1252 ANSI bytes into a Rust `String` without replacing legacy `0xA1..=0xFE` bytes with U+FFFD.
pub fn decode_cp1252_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| decode_cp1252_byte(b)).collect()
}

fn map_legacy_font_face(face: &str) -> &'static str {
    let lower = face.to_ascii_lowercase();
    if lower.contains("cour") || lower.contains("mono") {
        "Courier New"
    } else if lower.contains("arial")
        || lower.contains("helve")
        || lower.contains("avant")
        || lower.contains("univer")
        || lower.contains("aptima")
        || lower.contains("avo")
    {
        "Arial"
    } else {
        "Times New Roman"
    }
}

/// Replace legacy TCVN3 (`.Vn*`) and VNI (`VNI-*`) font faces strictly inside an RTF `\fonttbl`
/// group up to the `;`/`}` terminator, preventing mangled suffixes (`Times New Roman Narrow`)
/// and leaving body text mentioning `.VnTime` or `VNI-Times` completely untouched.
fn replace_legacy_rtf_fonttbl(fonttbl: &str) -> String {
    let bytes = fonttbl.as_bytes();
    let mut out = String::with_capacity(fonttbl.len());
    let mut i = 0usize;

    while i < bytes.len() {
        let rest = &fonttbl[i..];
        let rest_bytes = rest.as_bytes();
        let is_legacy = rest_bytes
            .get(..3)
            .is_some_and(|b| b.eq_ignore_ascii_case(b".vn"))
            || rest_bytes
                .get(..4)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"vni-"));
        if is_legacy {
            let mut end = i;
            while end < bytes.len() && !matches!(bytes[end], b';' | b'}' | b'{' | b'\\') {
                end += 1;
            }
            let face = &fonttbl[i..end];
            out.push_str(map_legacy_font_face(face));
            i = end;
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn encode_rtf_unicode_text(text: &str, uc: usize) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            c if c.is_ascii() => out.push(c),
            c => {
                for unit in c.encode_utf16(&mut [0u16; 2]) {
                    let signed = *unit as i16;
                    if uc == 0 {
                        out.push_str(&format!(r"\u{signed} "));
                    } else {
                        out.push_str(&format!(r"\u{signed}"));
                        for _ in 0..uc {
                            out.push('?');
                        }
                    }
                }
            }
        }
    }
    out
}

#[derive(Debug)]
enum RtfToken {
    Raw(String),
    FontTbl(String),
    TextRun(String, usize),
}

/// Tokenize an RTF document into verbatim markup tokens, `\fonttbl` blocks, and decoded plain-text
/// runs carrying the active `\ucN` fallback byte count per RTF brace group.
fn tokenize_rtf(rtf: &str) -> Vec<RtfToken> {
    let bytes = rtf.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut skip_depth: Option<usize> = None;
    let mut fonttbl_depth: Option<usize> = None;
    let mut fonttbl_buf = String::new();
    let mut uc_stack: Vec<usize> = vec![1];
    let mut text_buf = String::new();
    let mut text_uc = 1usize;

    let flush_text = |buf: &mut String, uc: usize, out: &mut Vec<RtfToken>| {
        if !buf.is_empty() {
            out.push(RtfToken::TextRun(std::mem::take(buf), uc));
        }
    };

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'{' {
            flush_text(&mut text_buf, text_uc, &mut tokens);
            depth += 1;
            let cur_uc = *uc_stack.last().unwrap_or(&1);
            uc_stack.push(cur_uc);
            if fonttbl_depth.is_some() {
                fonttbl_buf.push('{');
            } else {
                tokens.push(RtfToken::Raw("{".to_string()));
            }
            i += 1;
            continue;
        }
        if b == b'}' {
            flush_text(&mut text_buf, text_uc, &mut tokens);
            if uc_stack.len() > 1 {
                uc_stack.pop();
            }
            if fonttbl_depth == Some(depth) {
                fonttbl_buf.push('}');
                tokens.push(RtfToken::FontTbl(std::mem::take(&mut fonttbl_buf)));
                fonttbl_depth = None;
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
                continue;
            }
            if skip_depth == Some(depth) {
                skip_depth = None;
            }
            depth = depth.saturating_sub(1);
            if fonttbl_depth.is_some() {
                fonttbl_buf.push('}');
            } else {
                tokens.push(RtfToken::Raw("}".to_string()));
            }
            i += 1;
            continue;
        }
        if b == b'\\' {
            // Hex-escaped byte `\'hh` -> decode as Windows-1252 char into active text run when not in skipped header
            if i + 3 < bytes.len()
                && bytes[i + 1] == b'\''
                && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 2]), hex_nibble(bytes[i + 3]))
            {
                if skip_depth.is_none() {
                    let cur_uc = *uc_stack.last().unwrap_or(&1);
                    if !text_buf.is_empty() && text_uc != cur_uc {
                        flush_text(&mut text_buf, text_uc, &mut tokens);
                    }
                    text_uc = cur_uc;
                    let val = (hi << 4) | lo;
                    text_buf.push(decode_cp1252_byte(val));
                } else if fonttbl_depth.is_some() {
                    fonttbl_buf.push_str(&rtf[i..i + 4]);
                } else {
                    flush_text(&mut text_buf, text_uc, &mut tokens);
                    tokens.push(RtfToken::Raw(rtf[i..i + 4].to_string()));
                }
                i += 4;
                continue;
            }
            // Escaped literal `\\`, `\{`, `\}`
            if i + 1 < bytes.len() && matches!(bytes[i + 1], b'\\' | b'{' | b'}') {
                flush_text(&mut text_buf, text_uc, &mut tokens);
                if fonttbl_depth.is_some() {
                    fonttbl_buf.push_str(&rtf[i..i + 2]);
                } else {
                    tokens.push(RtfToken::Raw(rtf[i..i + 2].to_string()));
                }
                i += 2;
                continue;
            }
            // Control word (`\word` + optional numeric parameter + optional single space delimiter)
            flush_text(&mut text_buf, text_uc, &mut tokens);
            let start = i;
            i += 1;
            let mut entered_fonttbl = false;
            if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                let word_start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &rtf[word_start..i];
                if skip_depth.is_none()
                    && matches!(
                        word,
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "object"
                    )
                {
                    skip_depth = Some(depth);
                    if word == "fonttbl" {
                        fonttbl_depth = Some(depth);
                        entered_fonttbl = true;
                    }
                }
                let param_start = i;
                if i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                    if bytes[i] == b'-' {
                        i += 1;
                    }
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let param_str = &rtf[param_start..i];
                if skip_depth.is_none()
                    && word == "uc"
                    && let Ok(n) = param_str.parse::<isize>()
                    && n >= 0
                    && let Some(top) = uc_stack.last_mut()
                {
                    *top = (n as usize).min(8);
                }
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
            } else if i < bytes.len() {
                if bytes[i] == b'*' && skip_depth.is_none() {
                    // Ignorable destination (`\*`)
                    skip_depth = Some(depth);
                }
                i += rtf[i..].chars().next().map_or(1, char::len_utf8);
            }
            let raw_tok = &rtf[start..i];
            if entered_fonttbl || fonttbl_depth.is_some() {
                fonttbl_buf.push_str(raw_tok);
            } else {
                tokens.push(RtfToken::Raw(raw_tok.to_string()));
            }
            continue;
        }
        if b == b'\r' || b == b'\n' {
            flush_text(&mut text_buf, text_uc, &mut tokens);
            if fonttbl_depth.is_some() {
                fonttbl_buf.push(b as char);
            } else {
                tokens.push(RtfToken::Raw(rtf[i..i + 1].to_string()));
            }
            i += 1;
            continue;
        }

        // Advance one UTF-8 character
        let ch = rtf[i..].chars().next().unwrap_or(' ');
        let ch_len = ch.len_utf8();
        if skip_depth.is_none() {
            let cur_uc = *uc_stack.last().unwrap_or(&1);
            if !text_buf.is_empty() && text_uc != cur_uc {
                flush_text(&mut text_buf, text_uc, &mut tokens);
            }
            text_uc = cur_uc;
            text_buf.push(ch);
        } else if fonttbl_depth.is_some() {
            fonttbl_buf.push(ch);
        } else {
            flush_text(&mut text_buf, text_uc, &mut tokens);
            tokens.push(RtfToken::Raw(rtf[i..i + ch_len].to_string()));
        }
        i += ch_len;
    }

    flush_text(&mut text_buf, text_uc, &mut tokens);
    if !fonttbl_buf.is_empty() {
        tokens.push(RtfToken::FontTbl(fonttbl_buf));
    }
    tokens
}

/// Convert legacy TCVN3 / VNI-Windows / NFD text inside an RTF document to Unicode (`\uN?`)
/// while preserving all RTF formatting, `\ucN` counts, colors, and body font mentions intact.
pub fn convert_rtf_to_unicode(rtf: &str) -> (LegacyEncoding, String) {
    let tokens = tokenize_rtf(rtf);
    let mut combined = String::new();
    for tok in &tokens {
        if let RtfToken::TextRun(t, _) = tok {
            combined.push_str(t);
            combined.push(' ');
        }
    }
    let (enc, _) = auto_legacy_to_unicode(&combined);
    if enc == LegacyEncoding::AlreadyUnicode {
        return (LegacyEncoding::AlreadyUnicode, rtf.to_string());
    }

    let mut out = String::with_capacity(rtf.len() * 2);
    for tok in tokens {
        match tok {
            RtfToken::Raw(raw) => out.push_str(&raw),
            RtfToken::FontTbl(ft) => out.push_str(&replace_legacy_rtf_fonttbl(&ft)),
            RtfToken::TextRun(run, uc) => {
                let converted = match enc {
                    LegacyEncoding::UnicodeNfd => nfd_to_nfc(&run),
                    LegacyEncoding::Tcvn3 => tcvn3_to_unicode(&run),
                    LegacyEncoding::VniWindows => vni_windows_to_unicode(&run),
                    LegacyEncoding::AlreadyUnicode => run,
                };
                out.push_str(&encode_rtf_unicode_text(&converted, uc));
            }
        }
    }
    (enc, out)
}

/// Remove all Vietnamese accents & diacritics while preserving original letter casing.
/// Normalizes Unicode NFD input first so macOS/PDF decomposed combining marks are also stripped.
pub fn strip_vietnamese_diacritics(input: &str) -> String {
    let normalized = nfd_to_nfc(input);
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            'đ' => out.push('d'),
            'Đ' => out.push('D'),
            other if ('\u{0300}'..='\u{036F}').contains(&other) => {}
            other => {
                if let Some((base, _, upper)) = decompose_vowel(other) {
                    let plain = base.plain_ascii();
                    out.push(if upper { plain.to_ascii_uppercase() } else { plain });
                } else {
                    out.push(other);
                }
            }
        }
    }
    out
}

/// Capitalize the first letter of every word (Unicode-aware for Vietnamese).
pub fn to_title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut new_word = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            if new_word {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
                new_word = false;
            } else {
                for lo in ch.to_lowercase() {
                    out.push(lo);
                }
            }
        } else {
            out.push(ch);
            new_word = true;
        }
    }
    out
}

/// Invert letter casing (`xIN CHÀO` -> `Xin chào`), ideal for fixing accidental CapsLock typing.
pub fn invert_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_uppercase() {
            for lo in ch.to_lowercase() {
                out.push(lo);
            }
        } else if ch.is_lowercase() {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyEncoding {
    UnicodeNfd,
    Tcvn3,
    VniWindows,
    AlreadyUnicode,
}

fn is_vietnamese_unicode_specific(ch: char) -> bool {
    let cp = ch as u32;
    // Characters strictly above Latin-1 (U+0100..) that decompose as Vietnamese vowels or đ/Đ
    cp >= 0x0100 && (ch == 'đ' || ch == 'Đ' || decompose_vowel(ch).is_some())
}

/// Characters in Latin-1 Supplement (U+00A1..U+00FF) that NEVER occur in standard Unicode Vietnamese,
/// so their presence strongly signals legacy 8-bit TCVN3/VNI-Windows encoding (or non-Vietnamese text).
fn is_non_vietnamese_latin1(ch: char) -> bool {
    let cp = ch as u32;
    if !(0x00A1..=0x00FF).contains(&cp) {
        return false;
    }
    // Standard Unicode Vietnamese letters that happen to sit inside Latin-1:
    // À Á Â Ã È É Ê Ì Í Ò Ó Ô Õ Ù Ú Ý à á â ã è é ê ì í ò ó ô õ ù ú ý
    // Plus common typographic symbols (° ± ² ³ · × ÷ « » §). Wait: § (0xA7 = Đ in TCVN3),
    // « (0xAB = ô in TCVN3), » (0xBB = ằ in TCVN3), × (0xD7 = ì in TCVN3), ÷ (0xF7 = ữ in TCVN3),
    // · (0xB7 = ã in TCVN3) ARE TCVN3 letters, so treat them as non-Vietnamese Latin-1.
    !matches!(
        ch,
        'À' | 'Á'
            | 'Â'
            | 'Ã'
            | 'È'
            | 'É'
            | 'Ê'
            | 'Ì'
            | 'Í'
            | 'Ò'
            | 'Ó'
            | 'Ô'
            | 'Õ'
            | 'Ù'
            | 'Ú'
            | 'Ý'
            | 'à'
            | 'á'
            | 'â'
            | 'ã'
            | 'è'
            | 'é'
            | 'ê'
            | 'ì'
            | 'í'
            | 'ò'
            | 'ó'
            | 'ô'
            | 'õ'
            | 'ù'
            | 'ú'
            | 'ý'
    )
}

fn is_valid_vietnamese_unicode_word(word: &str) -> bool {
    let mut initial = String::new();
    let mut vowels: Vec<crate::tables::BaseVowel> = Vec::new();
    let mut coda = String::new();
    let mut stage = 0u8; // 0=initial, 1=vowels, 2=coda
    let mut active_tone = crate::tables::Tone::None;
    let mut has_mark = false;

    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() || chars.len() > 8 {
        return false;
    }

    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == 'đ' || ch == 'Đ' {
            if stage != 0 || !initial.is_empty() {
                return false;
            }
            initial.push('đ');
            has_mark = true;
            i += 1;
            continue;
        }
        if let Some((base, tone, _)) = decompose_vowel(ch) {
            if tone != crate::tables::Tone::None {
                if active_tone != crate::tables::Tone::None {
                    return false;
                }
                active_tone = tone;
                has_mark = true;
            }
            if base.has_diacritic() {
                has_mark = true;
            }
            // Handle `qu` and `gi` initials before another vowel
            let plain = base.plain_ascii();
            if stage == 0
                && initial == "q"
                && plain == 'u'
                && !base.has_diacritic()
                && tone == crate::tables::Tone::None
                && chars
                    .get(i + 1)
                    .and_then(|&n| decompose_vowel(n))
                    .is_some()
            {
                initial.push('u');
                i += 1;
                continue;
            }
            if stage == 0
                && initial == "g"
                && plain == 'i'
                && !base.has_diacritic()
                && tone == crate::tables::Tone::None
                && chars
                    .get(i + 1)
                    .and_then(|&n| decompose_vowel(n))
                    .is_some()
            {
                initial.push('i');
                i += 1;
                continue;
            }
            if stage == 2 {
                return false;
            }
            stage = 1;
            vowels.push(base);
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let lo = ch.to_ascii_lowercase();
            if stage == 0 {
                initial.push(lo);
            } else {
                stage = 2;
                coda.push(lo);
            }
            i += 1;
            continue;
        }
        return false;
    }

    if vowels.is_empty() {
        return false;
    }
    crate::phonotactics::is_plausible_vietnamese(
        &initial,
        &vowels,
        &coda,
        active_tone,
        has_mark,
        true,
    )
}

/// Evaluate how well `s` matches valid Unicode Vietnamese: returns `(valid_accented_words, invalid_accented_words, non_vi_latin1, specific_vi_chars)`.
fn analyze_vietnamese_quality(s: &str) -> (usize, usize, usize, usize) {
    let mut valid_words = 0usize;
    let mut invalid_words = 0usize;
    let non_vi = s.chars().filter(|&c| is_non_vietnamese_latin1(c)).count();
    let spec = s.chars().filter(|&c| is_vietnamese_unicode_specific(c)).count();

    for token in s.split(|c: char| !c.is_alphanumeric() && !is_non_vietnamese_latin1(c)) {
        if token.is_empty() || token.is_ascii() {
            continue;
        }
        if is_valid_vietnamese_unicode_word(token) {
            valid_words += 1;
        } else {
            invalid_words += 1;
        }
    }
    (valid_words, invalid_words, non_vi, spec)
}

/// Automatically detect whether `input` is Unicode NFD (tổ hợp from macOS/PDF), legacy TCVN3
/// (`.VnTime`), VNI-Windows (`VNI-Times`), or already clean precomposed Unicode/ASCII, and convert
/// to clean NFC Unicode UTF-8 without corrupting valid Vietnamese Unicode (even when it only
/// contains Latin-1 accents like `"Xin chào cô ba"`) or European languages (e.g. `"Café résumé"`).
pub fn auto_legacy_to_unicode(input: &str) -> (LegacyEncoding, String) {
    if input.is_empty() || input.is_ascii() {
        return (LegacyEncoding::AlreadyUnicode, input.to_string());
    }
    // Check Unicode NFD combining diacritics FIRST (NFD text may also include precomposed `đ`).
    let normalized = nfd_to_nfc(input);
    if normalized != input {
        return (LegacyEncoding::UnicodeNfd, normalized);
    }
    // If the string already contains Vietnamese Unicode characters strictly above U+00FF
    // (e.g. `ă, đ, ơ, ư, ế, ệ, ộ, ủ, ự...`), never re-decode it as legacy 8-bit text.
    if input.chars().any(is_vietnamese_unicode_specific) {
        return (LegacyEncoding::AlreadyUnicode, input.to_string());
    }

    let (src_valid, src_invalid, src_non_vi, _) = analyze_vietnamese_quality(input);
    // If there are NO non-Vietnamese Latin-1 bytes and EVERY accented word is already a valid
    // Unicode Vietnamese syllable (e.g. "Xin chào cô ba", "Bà bán cá", "Tòa án"), leave untouched!
    if src_non_vi == 0 && src_invalid == 0 && src_valid > 0 {
        return (LegacyEncoding::AlreadyUnicode, input.to_string());
    }

    let as_tcvn3 = tcvn3_to_unicode(input);
    let as_vni = vni_windows_to_unicode(input);
    let tcvn3_changed = as_tcvn3 != input;
    let vni_changed = as_vni != input;
    if !tcvn3_changed && !vni_changed {
        return (LegacyEncoding::AlreadyUnicode, input.to_string());
    }

    let (t_valid, t_invalid, t_non_vi, t_spec) = analyze_vietnamese_quality(&as_tcvn3);
    let (v_valid, v_invalid, v_non_vi, v_spec) = analyze_vietnamese_quality(&as_vni);

    let score_candidate = |changed: bool, valid: usize, invalid: usize, non_vi: usize, spec: usize| -> i64 {
        if !changed {
            return i64::MIN;
        }
        // Candidate must strictly improve Vietnamese validity (more valid words and fewer invalid/garbage bytes)
        let valid_gain = valid as i64 - src_valid as i64;
        let invalid_drop = src_invalid as i64 - invalid as i64;
        let non_vi_drop = src_non_vi as i64 - non_vi as i64;
        if valid == 0 || (valid_gain <= 0 && invalid_drop <= 0) || invalid > valid {
            return i64::MIN;
        }
        valid_gain * 10 + invalid_drop * 8 + non_vi_drop * 4 + (spec as i64) * 3 - (invalid as i64) * 6
    };

    let t_score = score_candidate(tcvn3_changed, t_valid, t_invalid, t_non_vi, t_spec);
    let v_score = score_candidate(vni_changed, v_valid, v_invalid, v_non_vi, v_spec);

    if v_score > t_score && v_score > 0 {
        (LegacyEncoding::VniWindows, as_vni)
    } else if t_score > 0 {
        (LegacyEncoding::Tcvn3, as_tcvn3)
    } else {
        (LegacyEncoding::AlreadyUnicode, input.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_tcvn3_vni_strip_and_case() {
        assert_eq!(tcvn3_to_unicode("TiÕng ViÖt §Ñp"), "Tiếng Việt Đẹp");
        assert_eq!(vni_windows_to_unicode("Tieáng Vieät Coäng Hoøa"), "Tiếng Việt Cộng Hòa");
        assert_eq!(strip_vietnamese_diacritics("Tiếng Việt Đẹp 100%"), "Tieng Viet Dep 100%");
        assert_eq!(to_title_case("xin chào việt nam"), "Xin Chào Việt Nam");
        assert_eq!(invert_case("xIN CHÀO vIỆT nAM"), "Xin chào Việt Nam");
    }

    #[test]
    fn auto_legacy_detects_tcvn3_vni_and_preserves_unicode() {
        assert_eq!(
            auto_legacy_to_unicode("TiÕng ViÖt §Ñp"),
            (LegacyEncoding::Tcvn3, "Tiếng Việt Đẹp".to_string())
        );
        assert_eq!(
            auto_legacy_to_unicode("Tieáng Vieät Coäng Hoøa"),
            (LegacyEncoding::VniWindows, "Tiếng Việt Cộng Hòa".to_string())
        );
        assert_eq!(
            auto_legacy_to_unicode("Tiếng Việt chuẩn Unicode rồi!"),
            (
                LegacyEncoding::AlreadyUnicode,
                "Tiếng Việt chuẩn Unicode rồi!".to_string()
            )
        );
        assert_eq!(
            auto_legacy_to_unicode("Plain ASCII 123"),
            (LegacyEncoding::AlreadyUnicode, "Plain ASCII 123".to_string())
        );
        assert_eq!(
            auto_legacy_to_unicode(""),
            (LegacyEncoding::AlreadyUnicode, String::new())
        );

        // Adversarial regression: Latin-1-only Unicode Vietnamese MUST NEVER be corrupted
        for valid_latin1_vi in [
            "Xin chào cô ba",
            "Bà bán cá, cô bán hoa",
            "Tòa án",
            "Cô bé bán áo",
            "Hòa bình",
            "Lê la",
            "Má có cái áo",
        ] {
            assert_eq!(
                auto_legacy_to_unicode(valid_latin1_vi),
                (LegacyEncoding::AlreadyUnicode, valid_latin1_vi.to_string()),
                "corrupted valid Latin-1 Unicode Vietnamese: {valid_latin1_vi}"
            );
        }

        // European accents (French/German) must NOT be misclassified as TCVN3/VNI Vietnamese
        for european in ["Café résumé naïve", "Müller Straße"] {
            assert_eq!(
                auto_legacy_to_unicode(european),
                (LegacyEncoding::AlreadyUnicode, european.to_string()),
                "corrupted European text: {european}"
            );
        }

        // Legacy VNI-Windows & TCVN3 phrases must still convert accurately
        assert_eq!(
            auto_legacy_to_unicode("Céng hßa x· héi"),
            (LegacyEncoding::Tcvn3, "Cộng hòa xã hội".to_string())
        );
        assert_eq!(
            auto_legacy_to_unicode("Coâng ty Coå Phaàn"),
            (LegacyEncoding::VniWindows, "Công ty Cổ Phần".to_string())
        );

        // Unicode NFD (tổ hợp — macOS / PDF copy-paste) in both canonical & reversed combining orders
        let nfd_mac = "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t đe\u{0323}p — Ho\u{0300}a Bi\u{0300}nh & Đu\u{031B}o\u{031B}\u{0323}c";
        assert_eq!(nfd_to_nfc(nfd_mac), "Tiếng Việt đẹp — Hòa Bình & Được");
        assert_eq!(
            auto_legacy_to_unicode(nfd_mac),
            (
                LegacyEncoding::UnicodeNfd,
                "Tiếng Việt đẹp — Hòa Bình & Được".to_string()
            )
        );
        // Reversed combining order & macOS canonical NFD (ccc 220 U+0323 BEFORE ccc 230 U+0302)
        let nfd_rev = "d\u{0335}a\u{0301}\u{0302}u a\u{0323}\u{0306}c o\u{0300}\u{031B} U\u{0309}\u{031B} Vie\u{0323}\u{0302}t";
        assert_eq!(nfd_to_nfc(nfd_rev), "đấu ặc ờ Ử Việt");
        // Non-Vietnamese combining mark must not be dropped
        assert_eq!(nfd_to_nfc("n\u{0303}"), "n\u{0303}");
    }

    #[test]
    fn bidirectional_tcvn3_vni_viqr_and_rtf_preserving_markup() {
        // Unicode <-> TCVN3 roundtrip
        let vi_lower = "cộng hòa xã hội chủ nghĩa việt nam — đường phố";
        let tcvn3 = unicode_to_tcvn3(vi_lower);
        assert_eq!(tcvn3_to_unicode(&tcvn3), vi_lower);

        // Unicode <-> VNI-Windows full mixed-case roundtrip
        let vi_mixed = "Cộng Hòa Xã Hội Chủ Nghĩa Việt Nam — ĐƯỜNG PHỐ Ước Mơ";
        let vni = unicode_to_vni_windows(vi_mixed);
        assert_eq!(vni_windows_to_unicode(&vni), vi_mixed);

        // VIQR -> Unicode (word-start `dd` only, preserves English `add`/`middle`, `d\d` escape, URL preservation)
        assert_eq!(
            viqr_to_unicode("Tie^'ng Vie^.t dde.p — DDu+o+.c ho?i\\? add middle d\\d https://a.b/c+d"),
            "Tiếng Việt đẹp — Được hỏi? add middle dd https://a.b/c+d"
        );

        // RTF TCVN3 -> Unicode (\uN?), CP1252 smart quotes (\'93/\'94), scoped \fonttbl replacement
        // (body text mentioning ".VnTime" stays verbatim, ".VnTime Narrow" maps cleanly without dangling suffix),
        // and respects \uc0 / \uc2 group scopes.
        let rtf_tcvn3 = r"{\rtf1\ansi{\fonttbl{\f0 .VnTime Narrow;}{\f1 VNI-Helve-Condense;}}\f0 \'93Ti\'d5ng Vi\'d6t \'a7\'d1p\'94 font .VnTime{\uc0 Ti\'d5ng}{\uc2 Vi\'d6t}\par}";
        let (enc, out_rtf) = convert_rtf_to_unicode(rtf_tcvn3);
        assert_eq!(enc, LegacyEncoding::Tcvn3);
        assert!(out_rtf.contains(r"{\fonttbl{\f0 Times New Roman;}{\f1 Arial;}}"));
        assert!(out_rtf.contains("font .VnTime"), "body text must never be mutated: {out_rtf}");
        assert!(out_rtf.contains(r"{\uc0 Ti\u7871 ng}"), "uc0 must not emit '?': {out_rtf}");
        assert!(out_rtf.contains(r"{\uc2 Vi\u7879??t}"), "uc2 must emit '??': {out_rtf}");
        assert!(out_rtf.contains(r"\par}"));
        assert!(out_rtf.contains(r"\u8220?")); // “ (CP1252 0x93)
        assert!(out_rtf.contains(r"\u8221?")); // ” (CP1252 0x94)
        assert!(out_rtf.contains(r"\u7871?")); // ế
        assert!(out_rtf.contains(r"\u7879?")); // ệ
        assert!(out_rtf.contains(r"\u272?")); // Đ
    }

    #[test]
    fn exhaustive_all_vietnamese_chars_roundtrip_tcvn3_vni_viqr_and_nfd() {
        let bases = [
            BaseVowel::A, BaseVowel::ABreve, BaseVowel::ACirc, BaseVowel::E, BaseVowel::ECirc,
            BaseVowel::I, BaseVowel::O, BaseVowel::OCirc, BaseVowel::OHorn, BaseVowel::U,
            BaseVowel::UHorn, BaseVowel::Y,
        ];
        let tones = [
            Tone::None, Tone::Acute, Tone::Grave, Tone::Hook, Tone::Tilde, Tone::DotBelow,
        ];

        let mut all_lo = String::from("đ");
        let mut all_hi = String::from("Đ");
        for &b in &bases {
            for &t in &tones {
                if !b.has_diacritic() && t == Tone::None {
                    continue;
                }
                all_lo.push(b.compose(t, false));
                all_hi.push(b.compose(t, true));

                for upper in [false, true] {
                    let expected = b.compose(t, upper).to_string();
                    let plain = if upper {
                        b.plain_ascii().to_ascii_uppercase()
                    } else {
                        b.plain_ascii()
                    };
                    let nfd_shape = match b {
                        BaseVowel::ABreve => Some('\u{0306}'),
                        BaseVowel::ACirc | BaseVowel::ECirc | BaseVowel::OCirc => Some('\u{0302}'),
                        BaseVowel::OHorn | BaseVowel::UHorn => Some('\u{031B}'),
                        _ => None,
                    };
                    let nfd_tone = match t {
                        Tone::Acute => Some('\u{0301}'),
                        Tone::Grave => Some('\u{0300}'),
                        Tone::Hook => Some('\u{0309}'),
                        Tone::Tilde => Some('\u{0303}'),
                        Tone::DotBelow => Some('\u{0323}'),
                        Tone::None => None,
                    };
                    let mut n1 = String::from(plain);
                    if let Some(s) = nfd_shape { n1.push(s); }
                    if let Some(tc) = nfd_tone { n1.push(tc); }
                    assert_eq!(nfd_to_nfc(&n1), expected);

                    let mut n2 = String::from(plain);
                    if let Some(tc) = nfd_tone { n2.push(tc); }
                    if let Some(s) = nfd_shape { n2.push(s); }
                    assert_eq!(nfd_to_nfc(&n2), expected);

                    let viqr_shape = match b {
                        BaseVowel::ABreve => Some('('),
                        BaseVowel::ACirc | BaseVowel::ECirc | BaseVowel::OCirc => Some('^'),
                        BaseVowel::OHorn | BaseVowel::UHorn => Some('+'),
                        _ => None,
                    };
                    let viqr_tone = match t {
                        Tone::Acute => Some('\''),
                        Tone::Grave => Some('`'),
                        Tone::Hook => Some('?'),
                        Tone::Tilde => Some('~'),
                        Tone::DotBelow => Some('.'),
                        Tone::None => None,
                    };
                    let mut v1 = String::from(plain);
                    if let Some(s) = viqr_shape { v1.push(s); }
                    if let Some(tc) = viqr_tone { v1.push(tc); }
                    assert_eq!(viqr_to_unicode(&v1), expected);

                    let mut v2 = String::from(plain);
                    if let Some(tc) = viqr_tone { v2.push(tc); }
                    if let Some(s) = viqr_shape { v2.push(s); }
                    assert_eq!(viqr_to_unicode(&v2), expected);
                }
            }
        }
        assert_eq!(tcvn3_to_unicode(&unicode_to_tcvn3(&all_lo)), all_lo);
        assert_eq!(vni_windows_to_unicode(&unicode_to_vni_windows(&all_lo)), all_lo);
        assert_eq!(vni_windows_to_unicode(&unicode_to_vni_windows(&all_hi)), all_hi);
    }

    #[test]
    fn rtf_converter_handles_non_ascii_fonttbl_and_utf8_control_symbols_without_panicking() {
        // Non-ASCII UTF-8 font names straddling byte indices 3 & 4 + backslash before multi-byte UTF-8
        let rtf = "{\\rtf1{\\fonttbl{\\f0 Cỡ chữ;}{\\f1 ＭＳ 明朝;}{\\f2 .VnTime;}}Ti\\'d5ng Vi\\'d6t \\ế}";
        let (enc, out) = convert_rtf_to_unicode(rtf);
        assert_eq!(enc, LegacyEncoding::Tcvn3);
        assert!(out.contains("Cỡ chữ;"));
        assert!(out.contains("ＭＳ 明朝;"));
        assert!(out.contains("Times New Roman;"));
        assert!(!out.contains(".VnTime"));
        assert!(out.contains("\\ế"));
    }
}
