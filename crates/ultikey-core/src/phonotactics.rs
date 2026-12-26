// Rust | crates/ultikey-core/src/phonotactics.rs | pure Rust | Vietnamese syllable validator

use crate::tables::{BaseVowel, Tone};

const VALID_INITIALS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

const VALID_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Valid completed Vietnamese vowel nuclei (base vowel sequences without tones).
const FINAL_VALID_VOWELS: &[&[BaseVowel]] = {
    use BaseVowel::*;
    &[
        // Single vowels
        &[A], &[ABreve], &[ACirc], &[E], &[ECirc], &[I], &[O], &[OCirc], &[OHorn], &[U], &[UHorn], &[Y],
        // Diphthongs
        &[A, I], &[A, O], &[A, U], &[A, Y],
        &[ACirc, U], &[ACirc, Y],
        &[E, O], &[ECirc, U],
        &[I, A], &[I, ECirc], &[I, U],
        &[O, A], &[O, ABreve], &[O, E], &[O, I],
        &[OCirc, I], &[OHorn, I],
        &[U, A], &[U, ACirc], &[U, ECirc], &[U, I], &[U, OCirc], &[U, OHorn], &[U, Y],
        &[UHorn, A], &[UHorn, I], &[UHorn, OHorn], &[UHorn, U],
        &[Y, ECirc],
        // Triphthongs
        &[I, ECirc, U], &[Y, ECirc, U],
        &[O, A, I], &[O, A, O], &[O, A, Y], &[O, E, O],
        &[U, A, Y], &[U, ACirc, Y], &[U, OCirc, I], &[U, Y, A], &[U, Y, ECirc], &[U, Y, U],
        &[UHorn, OHorn, I], &[UHorn, OHorn, U],
    ]
};

/// Transitional vowel sequences valid only while mid-typing before circumflex/horn is typed
/// (e.g. `duocjdw`, `truongfw`, `tiengse`, `quyenfe`, `ruoujw`, `neuse`, `nhieufe`, `yeuse`, `cuusw`).
/// Rejected on final commit so English words like `dude` (`đue`) auto-restore cleanly.
const TRANSITIONAL_VOWELS: &[&[BaseVowel]] = {
    use BaseVowel::*;
    &[
        &[E, U],
        &[I, E],
        &[I, E, U],
        &[Y, E],
        &[Y, E, U],
        &[U, E],
        &[U, O],
        &[U, U],
        &[U, Y, E],
        &[UHorn, O],
        &[U, O, I],
        &[UHorn, O, I],
        &[U, O, U],
        &[UHorn, O, U],
    ]
};

pub fn is_valid_initial(s: &str) -> bool {
    is_valid_initial_with_opts(s, false)
}

pub fn is_valid_initial_with_opts(s: &str, allow_fjzw: bool) -> bool {
    VALID_INITIALS.contains(&s) || (allow_fjzw && matches!(s, "f" | "j" | "w" | "z"))
}

pub fn is_valid_coda(s: &str) -> bool {
    VALID_CODAS.contains(&s)
}

pub fn is_valid_vowel_cluster(vowels: &[BaseVowel], is_final: bool) -> bool {
    if vowels.is_empty() || vowels.len() > 3 {
        return false;
    }
    if FINAL_VALID_VOWELS.contains(&vowels) {
        return true;
    }
    !is_final && TRANSITIONAL_VOWELS.contains(&vowels)
}

/// Validate syllable phonotactics.
/// - `is_final = false`: mid-typing validation (allows transitional clusters like `uo`+coda, `ie`, `ye`,
///   `uou`, and defers stop-coda tone re-editing when vowel/đ diacritics are already present).
/// - `is_final = true`: strict validation on word commit (rejects unfinished transitional clusters and
///   requires stop codas `c`/`ch`/`p`/`t` to carry Acute or DotBelow tone).
pub fn is_plausible_vietnamese(
    initial: &str,
    vowels: &[BaseVowel],
    coda: &str,
    tone: Tone,
    has_vietnamese_mark: bool,
    is_final: bool,
) -> bool {
    is_plausible_vietnamese_with_opts(
        initial,
        vowels,
        coda,
        tone,
        has_vietnamese_mark,
        is_final,
        false,
    )
}

pub fn is_plausible_vietnamese_with_opts(
    initial: &str,
    vowels: &[BaseVowel],
    coda: &str,
    tone: Tone,
    has_vietnamese_mark: bool,
    is_final: bool,
    allow_fjzw: bool,
) -> bool {
    if !is_valid_initial_with_opts(initial, allow_fjzw) || !is_valid_coda(coda) {
        return false;
    }
    let has_structural_mark =
        initial == "đ" || vowels.iter().any(|v| v.has_diacritic());

    // Vietnamese checked/stop codas (`c`, `ch`, `p`, `t`) can ONLY carry Acute (sắc) or DotBelow (nặng).
    // - On final commit: reject None, Grave, Hook, and Tilde (catches `data`, `goto`, `loop`, `root`, `keep`, `text`, `left`, `port`).
    // - Mid-typing: immediately reject Grave/Hook/Tilde when there are no structural marks (`đ`, `ă`, `â`, `ê`, `ô`, `ơ`, `ư`),
    //   so `text`/`next`/`left`/`soft`/`sort`/`port` restore live before Space while `nguwowif<cj` can still edit tone -> `ngược`.
    if matches!(coda, "c" | "ch" | "p" | "t") && has_vietnamese_mark {
        if is_final {
            if !matches!(tone, Tone::Acute | Tone::DotBelow) {
                return false;
            }
        } else if !has_structural_mark
            && matches!(tone, Tone::Grave | Tone::Hook | Tone::Tilde)
        {
            return false;
        }
    }
    if vowels.is_empty() {
        if !is_final {
            return is_valid_initial_with_opts(initial, allow_fjzw);
        }
        return initial == "đ" || (!has_vietnamese_mark && initial.len() <= 3);
    }
    if !is_valid_vowel_cluster(vowels, is_final) {
        return false;
    }

    // `c` cannot precede e/ê/i/y; `k`/`gh`/`ngh` only precede e/ê/i/y.
    let first_v = vowels[0];
    let is_front = matches!(first_v, BaseVowel::E | BaseVowel::ECirc | BaseVowel::I | BaseVowel::Y);
    if matches!(initial, "k" | "gh" | "ngh") && !is_front && has_vietnamese_mark {
        return false;
    }
    if matches!(initial, "c" | "ng") && is_front && has_vietnamese_mark {
        return false;
    }
    if initial == "g"
        && matches!(first_v, BaseVowel::E | BaseVowel::ECirc | BaseVowel::Y)
        && has_vietnamese_mark
    {
        return false;
    }
    // `qu` already includes the labiovelar glide `/w/`, so `quu` / `quư` never exist in Vietnamese.
    if initial == "qu"
        && matches!(first_v, BaseVowel::U | BaseVowel::UHorn)
        && has_vietnamese_mark
    {
        return false;
    }

    // Short vowels ă, â require a coda in completed Vietnamese syllables
    // (only bare standalone `ă`/`â` with no initial and no tone is allowed for typing the letter itself).
    if vowels.len() == 1 && matches!(first_v, BaseVowel::ABreve | BaseVowel::ACirc) && coda.is_empty() {
        return !is_final || (initial.is_empty() && tone == Tone::None);
    }

    // Open-only diphthongs (`ưa`, `ia`, and final `ua` outside `qu-`) cannot take a coda in Vietnamese.
    if !coda.is_empty() && vowels.len() == 2 {
        match (vowels[0], vowels[1]) {
            (BaseVowel::UHorn, BaseVowel::A) | (BaseVowel::I, BaseVowel::A) => return false,
            (BaseVowel::U, BaseVowel::A) if is_final => return false,
            _ => {}
        }
    }

    // Coda cannot follow off-glides ending in i, y, o, u (e.g., `ai` + `n` is invalid).
    // Exceptions: `uy` can take coda (`huynh`, `quýt`), and mid-typing `uo`/`ưo` before `w`/`7`/`o` (`duocjdw`, `truongfw`).
    if !coda.is_empty() && vowels.len() >= 2 {
        let last = *vowels.last().unwrap();
        let prev = vowels[vowels.len() - 2];
        let is_uy = prev == BaseVowel::U && last == BaseVowel::Y;
        let is_mid_uo = !is_final
            && matches!(prev, BaseVowel::U | BaseVowel::UHorn)
            && last == BaseVowel::O;
        let ends_with_offglide = matches!(last, BaseVowel::I | BaseVowel::Y | BaseVowel::O | BaseVowel::U)
            && !is_uy
            && !is_mid_uo;
        if ends_with_offglide {
            return false;
        }
    }

    // `ch`/`nh` only follow a, ê, i, y (and transitional `e` mid-typing before `ee` -> `ê`, e.g., `benhje` -> `bệnh`).
    if matches!(coda, "ch" | "nh") && has_vietnamese_mark {
        let last = *vowels.last().unwrap();
        let allowed = matches!(last, BaseVowel::A | BaseVowel::ECirc | BaseVowel::I | BaseVowel::Y)
            || (!is_final && last == BaseVowel::E);
        if !allowed {
            return false;
        }
    }

    true
}
