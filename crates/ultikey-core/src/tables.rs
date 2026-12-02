// Rust | crates/ultikey-core/src/tables.rs | pure Rust | Vietnamese Unicode tables

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    None = 0,
    Acute = 1,    // sắc
    Grave = 2,    // huyền
    Hook = 3,     // hỏi
    Tilde = 4,    // ngã
    DotBelow = 5, // nặng
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseVowel {
    A = 0,
    ABreve = 1, // ă
    ACirc = 2,  // â
    E = 3,
    ECirc = 4,  // ê
    I = 5,
    O = 6,
    OCirc = 7,  // ô
    OHorn = 8,  // ơ
    U = 9,
    UHorn = 10, // ư
    Y = 11,
}

/// Matrix: [BaseVowel][Tone] -> lowercase Unicode char
const LOWER_TABLE: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
];

const UPPER_TABLE: [[char; 6]; 12] = [
    ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
];

impl BaseVowel {
    #[inline]
    pub fn compose(self, tone: Tone, upper: bool) -> char {
        if upper {
            UPPER_TABLE[self as usize][tone as usize]
        } else {
            LOWER_TABLE[self as usize][tone as usize]
        }
    }

    #[inline]
    pub fn has_diacritic(self) -> bool {
        matches!(
            self,
            BaseVowel::ABreve
                | BaseVowel::ACirc
                | BaseVowel::ECirc
                | BaseVowel::OCirc
                | BaseVowel::OHorn
                | BaseVowel::UHorn
        )
    }

    #[inline]
    pub fn plain_ascii(self) -> char {
        match self {
            BaseVowel::A | BaseVowel::ABreve | BaseVowel::ACirc => 'a',
            BaseVowel::E | BaseVowel::ECirc => 'e',
            BaseVowel::I => 'i',
            BaseVowel::O | BaseVowel::OCirc | BaseVowel::OHorn => 'o',
            BaseVowel::U | BaseVowel::UHorn => 'u',
            BaseVowel::Y => 'y',
        }
    }

    #[inline]
    pub fn from_ascii_lower(c: char) -> Option<Self> {
        match c {
            'a' => Some(BaseVowel::A),
            'e' => Some(BaseVowel::E),
            'i' => Some(BaseVowel::I),
            'o' => Some(BaseVowel::O),
            'u' => Some(BaseVowel::U),
            'y' => Some(BaseVowel::Y),
            _ => None,
        }
    }
}

/// Decompose any Vietnamese vowel char into (BaseVowel, Tone, is_upper) in O(1) time.
#[inline]
pub fn decompose_vowel(ch: char) -> Option<(BaseVowel, Tone, bool)> {
    // Ultra-fast ASCII hot path (90%+ of calls during typing)
    if ch.is_ascii() {
        return match ch {
            'a' => Some((BaseVowel::A, Tone::None, false)),
            'e' => Some((BaseVowel::E, Tone::None, false)),
            'i' => Some((BaseVowel::I, Tone::None, false)),
            'o' => Some((BaseVowel::O, Tone::None, false)),
            'u' => Some((BaseVowel::U, Tone::None, false)),
            'y' => Some((BaseVowel::Y, Tone::None, false)),
            'A' => Some((BaseVowel::A, Tone::None, true)),
            'E' => Some((BaseVowel::E, Tone::None, true)),
            'I' => Some((BaseVowel::I, Tone::None, true)),
            'O' => Some((BaseVowel::O, Tone::None, true)),
            'U' => Some((BaseVowel::U, Tone::None, true)),
            'Y' => Some((BaseVowel::Y, Tone::None, true)),
            _ => Option::None,
        };
    }

    use BaseVowel::*;
    use Tone::*;
    match ch {
        // Lowercase Vietnamese vowels
        'á' => Some((A, Acute, false)), 'à' => Some((A, Grave, false)), 'ả' => Some((A, Hook, false)), 'ã' => Some((A, Tilde, false)), 'ạ' => Some((A, DotBelow, false)),
        'ă' => Some((ABreve, None, false)), 'ắ' => Some((ABreve, Acute, false)), 'ằ' => Some((ABreve, Grave, false)), 'ẳ' => Some((ABreve, Hook, false)), 'ẵ' => Some((ABreve, Tilde, false)), 'ặ' => Some((ABreve, DotBelow, false)),
        'â' => Some((ACirc, None, false)), 'ấ' => Some((ACirc, Acute, false)), 'ầ' => Some((ACirc, Grave, false)), 'ẩ' => Some((ACirc, Hook, false)), 'ẫ' => Some((ACirc, Tilde, false)), 'ậ' => Some((ACirc, DotBelow, false)),
        'é' => Some((E, Acute, false)), 'è' => Some((E, Grave, false)), 'ẻ' => Some((E, Hook, false)), 'ẽ' => Some((E, Tilde, false)), 'ẹ' => Some((E, DotBelow, false)),
        'ê' => Some((ECirc, None, false)), 'ế' => Some((ECirc, Acute, false)), 'ề' => Some((ECirc, Grave, false)), 'ể' => Some((ECirc, Hook, false)), 'ễ' => Some((ECirc, Tilde, false)), 'ệ' => Some((ECirc, DotBelow, false)),
        'í' => Some((I, Acute, false)), 'ì' => Some((I, Grave, false)), 'ỉ' => Some((I, Hook, false)), 'ĩ' => Some((I, Tilde, false)), 'ị' => Some((I, DotBelow, false)),
        'ó' => Some((O, Acute, false)), 'ò' => Some((O, Grave, false)), 'ỏ' => Some((O, Hook, false)), 'õ' => Some((O, Tilde, false)), 'ọ' => Some((O, DotBelow, false)),
        'ô' => Some((OCirc, None, false)), 'ố' => Some((OCirc, Acute, false)), 'ồ' => Some((OCirc, Grave, false)), 'ổ' => Some((OCirc, Hook, false)), 'ỗ' => Some((OCirc, Tilde, false)), 'ộ' => Some((OCirc, DotBelow, false)),
        'ơ' => Some((OHorn, None, false)), 'ớ' => Some((OHorn, Acute, false)), 'ờ' => Some((OHorn, Grave, false)), 'ở' => Some((OHorn, Hook, false)), 'ỡ' => Some((OHorn, Tilde, false)), 'ợ' => Some((OHorn, DotBelow, false)),
        'ú' => Some((U, Acute, false)), 'ù' => Some((U, Grave, false)), 'ủ' => Some((U, Hook, false)), 'ũ' => Some((U, Tilde, false)), 'ụ' => Some((U, DotBelow, false)),
        'ư' => Some((UHorn, None, false)), 'ứ' => Some((UHorn, Acute, false)), 'ừ' => Some((UHorn, Grave, false)), 'ử' => Some((UHorn, Hook, false)), 'ữ' => Some((UHorn, Tilde, false)), 'ự' => Some((UHorn, DotBelow, false)),
        'ý' => Some((Y, Acute, false)), 'ỳ' => Some((Y, Grave, false)), 'ỷ' => Some((Y, Hook, false)), 'ỹ' => Some((Y, Tilde, false)), 'ỵ' => Some((Y, DotBelow, false)),
        // Uppercase Vietnamese vowels
        'Á' => Some((A, Acute, true)), 'À' => Some((A, Grave, true)), 'Ả' => Some((A, Hook, true)), 'Ã' => Some((A, Tilde, true)), 'Ạ' => Some((A, DotBelow, true)),
        'Ă' => Some((ABreve, None, true)), 'Ắ' => Some((ABreve, Acute, true)), 'Ằ' => Some((ABreve, Grave, true)), 'Ẳ' => Some((ABreve, Hook, true)), 'Ẵ' => Some((ABreve, Tilde, true)), 'Ặ' => Some((ABreve, DotBelow, true)),
        'Â' => Some((ACirc, None, true)), 'Ấ' => Some((ACirc, Acute, true)), 'Ầ' => Some((ACirc, Grave, true)), 'Ẩ' => Some((ACirc, Hook, true)), 'Ẫ' => Some((ACirc, Tilde, true)), 'Ậ' => Some((ACirc, DotBelow, true)),
        'É' => Some((E, Acute, true)), 'È' => Some((E, Grave, true)), 'Ẻ' => Some((E, Hook, true)), 'Ẽ' => Some((E, Tilde, true)), 'Ẹ' => Some((E, DotBelow, true)),
        'Ê' => Some((ECirc, None, true)), 'Ế' => Some((ECirc, Acute, true)), 'Ề' => Some((ECirc, Grave, true)), 'Ể' => Some((ECirc, Hook, true)), 'Ễ' => Some((ECirc, Tilde, true)), 'Ệ' => Some((ECirc, DotBelow, true)),
        'Í' => Some((I, Acute, true)), 'Ì' => Some((I, Grave, true)), 'Ỉ' => Some((I, Hook, true)), 'Ĩ' => Some((I, Tilde, true)), 'Ị' => Some((I, DotBelow, true)),
        'Ó' => Some((O, Acute, true)), 'Ò' => Some((O, Grave, true)), 'Ỏ' => Some((O, Hook, true)), 'Õ' => Some((O, Tilde, true)), 'Ọ' => Some((O, DotBelow, true)),
        'Ô' => Some((OCirc, None, true)), 'Ố' => Some((OCirc, Acute, true)), 'Ồ' => Some((OCirc, Grave, true)), 'Ổ' => Some((OCirc, Hook, true)), 'Ỗ' => Some((OCirc, Tilde, true)), 'Ộ' => Some((OCirc, DotBelow, true)),
        'Ơ' => Some((OHorn, None, true)), 'Ớ' => Some((OHorn, Acute, true)), 'Ờ' => Some((OHorn, Grave, true)), 'Ở' => Some((OHorn, Hook, true)), 'Ỡ' => Some((OHorn, Tilde, true)), 'Ợ' => Some((OHorn, DotBelow, true)),
        'Ú' => Some((U, Acute, true)), 'Ù' => Some((U, Grave, true)), 'Ủ' => Some((U, Hook, true)), 'Ũ' => Some((U, Tilde, true)), 'Ụ' => Some((U, DotBelow, true)),
        'Ư' => Some((UHorn, None, true)), 'Ứ' => Some((UHorn, Acute, true)), 'Ừ' => Some((UHorn, Grave, true)), 'Ử' => Some((UHorn, Hook, true)), 'Ữ' => Some((UHorn, Tilde, true)), 'Ự' => Some((UHorn, DotBelow, true)),
        'Ý' => Some((Y, Acute, true)), 'Ỳ' => Some((Y, Grave, true)), 'Ỷ' => Some((Y, Hook, true)), 'Ỹ' => Some((Y, Tilde, true)), 'Ỵ' => Some((Y, DotBelow, true)),
        _ => Option::None,
    }
}

/// Strip all Vietnamese diacritics and tones to ASCII lowercase for fuzzy/prefix matching.
/// Also strips Unicode combining diacritical marks (`U+0300..=U+036F`) for NFD inputs.
pub fn fold_vietnamese_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ('\u{0300}'..='\u{036F}').contains(&ch) {
            continue;
        }
        if ch == 'đ' || ch == 'Đ' {
            out.push('d');
        } else if let Some((base, _, _)) = decompose_vowel(ch) {
            out.push(base.plain_ascii());
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_144_vietnamese_vowels_roundtrip_compose_and_decompose() {
        let bases = [
            BaseVowel::A,
            BaseVowel::ABreve,
            BaseVowel::ACirc,
            BaseVowel::E,
            BaseVowel::ECirc,
            BaseVowel::I,
            BaseVowel::O,
            BaseVowel::OCirc,
            BaseVowel::OHorn,
            BaseVowel::U,
            BaseVowel::UHorn,
            BaseVowel::Y,
        ];
        let tones = [
            Tone::None,
            Tone::Acute,
            Tone::Grave,
            Tone::Hook,
            Tone::Tilde,
            Tone::DotBelow,
        ];
        let mut seen = std::collections::HashSet::new();
        for &b in &bases {
            for &t in &tones {
                for upper in [false, true] {
                    let ch = b.compose(t, upper);
                    assert!(seen.insert(ch), "duplicate vowel char in table: {ch}");
                    assert_eq!(
                        decompose_vowel(ch),
                        Some((b, t, upper)),
                        "roundtrip mismatch for {ch} ({b:?}, {t:?}, upper={upper})"
                    );
                }
            }
        }
        assert_eq!(seen.len(), 144);
    }
}
