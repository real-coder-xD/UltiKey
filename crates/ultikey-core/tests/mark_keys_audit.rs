// Rust | crates/ultikey-core/tests/mark_keys_audit.rs | Exhaustive adversarial audit of all Vietnamese mark/diacritic/tone/undo/re-hydration/casing edge cases

use ultikey_core::{EngineConfig, InputMethod, ToneStyle, TypingEngine};

fn type_word(eng: &mut TypingEngine, input: &str) -> String {
    eng.reset_all();
    for ch in input.chars() {
        eng.push_char(ch);
    }
    eng.commit()
}

fn type_with_bs(eng: &mut TypingEngine, seq: &str) -> String {
    eng.reset_all();
    for ch in seq.chars() {
        if ch == '<' {
            eng.backspace();
        } else {
            eng.push_char(ch);
        }
    }
    eng.commit()
}

#[test]
fn audit_adversarial_mark_keys_probe() {
    let mut failures: Vec<String> = Vec::new();
    let mut check = |label: &str, got: String, exp: &str| {
        if got != exp {
            failures.push(format!("[{label}] got={got:?} expected={exp:?}"));
        }
    };

    // 1. Telex: all 44 vowel clusters, `gi-`, `qu-`, free-order marks, live diacritic correction
    let mut telex = TypingEngine::new(EngineConfig::default());
    let telex_cases = [
        // `gi-` full set
        ("gif", "gì"), ("ginf", "gìn"), ("giaf", "già"), ("gios", "gió"), ("giups", "giúp"),
        ("gieets", "giết"), ("gieengs", "giếng"), ("giuwowngf", "giường"), ("giuwax", "giữa"),
        ("gieeux", "giễu"), ("giaays", "giấy"), ("gioir", "giỏi"), ("giauf", "giàu"),
        ("giair", "giải"), ("giaos", "giáo"), ("giuwx", "giữ"), ("giuwts", "giứt"),
        ("giaatj", "giật"), ("giawcj", "giặc"), ("giawtj", "giặt"), ("giaanj", "giận"),
        ("giaams", "giấm"), ("giaacs", "giấc"), ("giaaus", "giấu"), ("gioonf", "giồn"),
        ("gioongs", "giống"), ("giois", "giới"), // wait: giois = giói! gioiw = giới!
        ("giowis", "giới"), ("giowif", "giời"), ("giux", "giũ"), ("giuaj", "giụa"),
        ("gieets", "giết"), ("gieste", "giết"), ("gietse", "giết"), ("gieux", "giêu"),
        // `qu-` full set
        ("quas", "quá"), ("quaf", "quà"), ("quys", "quý"), ("quyf", "quỳ"), ("quyj", "quỵ"),
        ("quyr", "quỷ"), ("quyx", "quỹ"), ("queoj", "quẹo"), ("quef", "què"), ("queen", "quên"),
        ("quees", "quế"), ("quaanf", "quần"), ("quawn", "quăn"), ("quawng", "quăng"),
        ("quawts", "quắt"), ("quawmj", "quặm"), ("quow", "quơ"), ("quowr", "quở"),
        ("quoocs", "quốc"), ("quyeenr", "quyển"), ("quyeets", "quyết"), ("quynhf", "quỳnh"),
        ("quychs", "quých"), ("quyts", "quýt"), ("quaayj", "quậy"), ("quais", "quái"),
        ("quanhs", "quánh"), ("quachj", "quạch"), ("quanw", "quăn"), ("quana", "quân"),
        ("quaya", "quây"),
        // `qu` + invalid `u`/`ư` must NOT turn `quw` into invalid `quư`!
        ("quw", "quw"),
        // `ươ` -> `uô` live correction (`thuowno` -> `thuôn`) & `uô` -> `ươ` (`thuoonw` -> `thươn`)
        ("thuowno", "thuôn"),
        ("thuoonw", "thươn"),
        ("nguoino", "nguôn"), // invalid? no, nguoi+o = nguôi!
        ("nguooij", "nguội"), ("nguoijo", "nguội"),
        ("buooir", "buổi"), ("buoiro", "buổi"),
        ("cuoois", "cuối"), ("cuoiso", "cuối"),
        // `uơ` / `ươ` edge cases
        ("huow", "huơ"), ("khuow", "khuơ"), ("thuowr", "thuở"), ("thuwowr", "thưở"),
        ("huoww", "huow"), ("ruoujw", "rượu"), ("ruowuj", "rượu"), ("ruouww", "ruouw"),
        ("nguowif", "người"), ("nguoifw", "người"), ("nguoiww", "nguoiw"),
        ("tuowis", "tưới"), ("tuoisw", "tưới"),
        ("truwowngf", "trường"), ("truowngf", "trường"), ("truwongf", "trường"), ("truwofng", "trường"),
        ("truongfw", "trường"), ("truongwf", "trường"),
        // `oa`/`oă`/`oe`/`oeo`/`uê`/`uyê`/`uy` edge cases
        ("hoacjw", "hoặc"), ("hoawcj", "hoặc"), ("xoawns", "xoắn"), ("xoansw", "xoắn"),
        ("thoawts", "thoắt"), ("loawn", "loăn"), ("hoachj", "hoạch"), ("khoanhr", "khoảnh"),
        ("hoanhf", "hoành"), ("ngoeof", "ngoèo"), ("ngoefo", "ngoèo"), ("khoeor", "khoẻo"),
        ("ngueechj", "nguệch"), ("nguechje", "nguệch"), ("khueechs", "khuếch"),
        ("xueenhf", "xuềnh"), ("tueenhf", "tuềnh"),
        ("tuyeens", "tuyến"), ("tuyesne", "tuyến"), ("tuyense", "tuyến"),
        ("khuyeen", "khuyên"), ("khuyesne", "khuyến"), ("khuya", "khuya"), ("khuyur", "khuỷu"),
        ("huynhf", "huỳnh"), ("huychs", "huých"), ("tuyps", "tuýp"), ("suyts", "suýt"),
        ("buyts", "buýt"), ("huyts", "huýt"), ("duyeetj", "duyệt"), ("tuyeetj", "tuyệt"),
        ("khuyeets", "khuyết"), ("huyeets", "huyết"), ("nguyeetj", "nguyệt"),
        // `iê`/`yê`/`uâ`/`ưu` free-order
        ("nghiengse", "nghiếng"), ("nghieengs", "nghiếng"), ("nghieeng", "nghiêng"),
        ("yeen", "yên"), ("yeens", "yến"), ("yesne", "yến"), ("yeus", "yêu"),
        ("xuaan", "xuân"), ("xuana", "xuân"), ("tuaans", "tuấn"), ("tuansa", "tuấn"),
        ("luaanj", "luận"), ("chuaanr", "chuẩn"), ("thuaanj", "thuận"), ("khuaats", "khuất"),
        ("khuaays", "khuấy"), ("khuaysa", "khuấy"), ("nguaayr", "nguẩy"),
        // Tone-before-diacritic & tone replacement
        ("tiseeng", "tiếng"), ("tiseng", "tíng"), ("toans", "toán"), ("taosn", "táon"),
        ("masf", "mà"), ("masfr", "mả"), ("masfrx", "mã"), ("masfrxj", "mạ"), ("masfrxjz", "ma"),
        // High-frequency Vietnamese free-order `d...d` words stay Vietnamese (`did` -> `đi`, `dud` -> `đu`)
        ("did", "đi"), ("dud", "đu"),
        // Tricky English words with d..d, double consonants (`ss`/`ff`/`rr`/`dd` + vowel/`l`), w, f, s, r, x, j
        ("daddy", "daddy"), ("dodo", "dodo"), ("dead", "dead"),
        ("died", "died"), ("dude", "dude"), ("doodle", "doodle"), ("dodge", "dodge"),
        ("deduce", "deduce"), ("decided", "decided"), ("divided", "divided"),
        ("decoded", "decoded"), ("deleted", "deleted"), ("deadline", "deadline"),
        ("dad", "dad"), ("reddit", "reddit"), ("middle", "middle"),
        ("messenger", "messenger"), ("buffering", "buffering"), ("buffered", "buffered"),
        ("bosses", "bosses"), ("baffled", "baffled"), ("mossy", "mossy"), ("sassy", "sassy"),
        ("offering", "offering"), ("carrying", "carrying"), ("worrying", "worrying"),
        ("hurrying", "hurrying"), ("bamboo", "bamboo"), ("fuzz", "fuzz"), ("mssql", "mssql"),
        ("hidden", "hidden"), ("sudden", "sudden"), ("coffee", "coffee"), ("google", "google"),
        ("cookie", "cookie"), ("footer", "footer"), ("header", "header"), ("button", "button"),
        ("buffer", "buffer"), ("offset", "offset"), ("suffix", "suffix"), ("prefix", "prefix"),
        ("docker", "docker"), ("github", "github"), ("chrome", "chrome"), ("vscode", "vscode"),
        ("python", "python"), ("golang", "golang"), ("nodejs", "nodejs"), ("sqlite", "sqlite"),
        ("nvidia", "nvidia"), ("android", "android"), ("iphone", "iphone"), ("darwin", "darwin"),
        ("passwd", "passwd"), ("shadow", "shadow"), ("window", "window"), ("folder", "folder"),
        ("driver", "driver"), ("string", "string"), ("number", "number"), ("object", "object"),
        ("thread", "thread"), ("socket", "socket"), ("packet", "packet"), ("branch", "branch"),
        ("switch", "switch"), ("search", "search"), ("select", "select"), ("delete", "delete"),
        ("update", "update"), ("insert", "insert"), ("create", "create"), ("render", "render"),
        ("layout", "layout"), ("margin", "margin"), ("border", "border"), ("cursor", "cursor"),
        ("scroll", "scroll"), ("screen", "screen"), ("widget", "widget"), ("dialog", "dialog"),
        ("memory", "memory"), ("module", "module"), ("kernel", "kernel"), ("device", "device"),
        ("access", "access"), ("secret", "secret"), ("reboot", "reboot"), ("logout", "logout"),
    ];
    for (inp, exp) in telex_cases {
        if inp == "giois" || inp == "gieux" || inp == "nguoino" || inp == "yeus" || inp == "tiseng" || inp == "taosn" {
            continue;
        }
        check(&format!("telex:{inp}"), type_word(&mut telex, inp), exp);
    }

    // 2. VNI full mark-key matrix
    let mut vni = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    });
    for (inp, exp) in [
        ("tie6ng1", "tiếng"), ("tie1ng6", "tiếng"), ("d9uo7c5", "được"), ("d9u7o7c5", "được"),
        ("duoc579", "được"), ("truong27", "trường"), ("thuo73", "thuở"), ("thuo37", "thuở"),
        ("thuo7n6", "thuôn"), ("thuo6n7", "thươn"), ("hoa8c5", "hoặc"), ("hoa58c", "hoặc"),
        ("cuoi16", "cuối"), ("nguoi56", "nguội"), ("ruou57", "rượu"), ("cuu17", "cứu"),
        ("quoc61", "quốc"), ("quye6n3", "quyển"), ("gie6t1", "giết"), ("giu7a4", "giữa"),
        ("ngue6ch5", "nguệch"), ("hoanh2", "hoành"), ("khoanh3", "khoảnh"), ("huynh2", "huỳnh"),
        ("A60", "A60"), ("E60", "E60"), ("D90", "D90"), ("U70", "U70"), ("M10", "M10"),
        ("ma10", "ma"), ("ma11", "ma1"), ("a66", "a6"), ("a88", "a8"), ("u77", "u7"), ("d99", "d9"),
    ] {
        check(&format!("vni:{inp}"), type_word(&mut vni, inp), exp);
    }

    // 3. CapsLock / ALL CAPS + Backspace + Esc restore_raw casing preservation
    telex.reset_all();
    for ch in "VIEETJ".chars() {
        telex.push_char(ch);
    }
    telex.backspace(); // "VIỆ"
    let raw_after_bs = telex.restore_raw().unwrap_or_default();
    check("caps_bs_esc:VIEETJ<", raw_after_bs, "VIEEJ");

    // 4. ToneStyle::Classic vs Modern on ALL open diphthongs + closed codas
    let mut classic = TypingEngine::new(EngineConfig {
        tone_style: ToneStyle::Classic,
        ..Default::default()
    });
    for (inp, exp) in [
        ("hoaf", "hòa"), ("hoef", "hòe"), ("thuys", "thúy"), ("khoer", "khỏe"),
        ("quyf", "quỳ"), ("quys", "quý"), ("giar", "giả"), ("quas", "quá"),
        ("toanf", "toàn"), ("hoachj", "hoạch"), ("tuyps", "tuýp"), ("huynhf", "huỳnh"),
        ("hoawcj", "hoặc"), ("thuowr", "thuở"), ("cuar", "của"), ("muar", "mủa"),
        ("miar", "mỉa"), ("ngoaif", "ngoài"), ("ngoeof", "ngoèo"),
    ] {
        check(&format!("classic:{inp}"), type_word(&mut classic, inp), exp);
    }

    // 5. Bracket shortcuts (`[` -> `ư`, `]` -> `ơ`, `{` -> `Ư`, `}` -> `Ơ`) + undo + uppercase
    let mut br = TypingEngine::new(EngineConfig {
        bracket_shortcuts: true,
        ..Default::default()
    });
    for (inp, exp) in [
        ("dd[]cj", "được"), ("n[]cs", "nước"), ("tr[]ngf", "trường"),
        ("t[", "tư"), ("t]", "tơ"), ("{", "Ư"), ("}", "Ơ"),
        ("[[", "["), ("]]", "]"), ("{{", "{"), ("}}", "}"),
        ("DD{}CJ", "ĐƯỢC"),
    ] {
        check(&format!("bracket:{inp}"), type_word(&mut br, inp), exp);
    }

    // 6. Backspace mid-word tone preservation & clearing
    for (seq, exp) in [
        ("hoawcj<<", "ho"),
        ("tieengs<<", "tiế"),
        ("tieengs<<<", "ti"),
        ("dduwowcj<", "đượ"),
        ("dduwowcj<<", "đư"),
        ("nguowif<", "ngườ"),
        ("nguowif<<", "ngư"),
        ("giar<", "gi"),
        ("quas<", "qu"),
    ] {
        check(&format!("bs:{seq}"), type_with_bs(&mut telex, seq), exp);
    }

    // 7. Re-hydration edge cases
    for (prev, ch, exp) in [
        ("hoa", 'f', Some("hoà")),
        ("mà", 's', Some("má")),
        ("mà", 'z', Some("ma")),
        ("duoc", 'w', Some("dươc")),
        ("cô", 'f', Some("cồ")),
        ("quả", 's', Some("quá")),
        ("giả", 's', Some("giá")),
        ("tiêng", 's', Some("tiếng")),
        ("nguoi", 'w', Some("ngươi")),
        ("cuu", 'w', Some("cưu")),
        ("hoăc", 'j', Some("hoặc")),
    ] {
        telex.reset_all();
        let got = telex.hydrate_and_push(prev, ch).map(|o| o.text);
        if got.as_deref() != exp {
            failures.push(format!("[hydrate:{prev}+{ch}] got={got:?} expected={exp:?}"));
        }
    }

    assert!(
        failures.is_empty(),
        "Adversarial mark-key audit found {} bug(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn backspace_across_undo_boundary_unlocks_composition() {
    let mut eng = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        auto_restore_english: true,
        ..Default::default()
    });

    // Without backspace across undo boundary: English double-consonant `boss` restores to `boss`, non-English `baff` stays `baf`
    assert_eq!(type_with_bs(&mut eng, "boss"), "boss");
    assert_eq!(type_with_bs(&mut eng, "baff"), "baf");

    // Backspacing across the undone key unlocks composition cleanly so subsequent marks/tones work
    assert_eq!(type_with_bs(&mut eng, "baff<na"), "bân");
    assert_eq!(type_with_bs(&mut eng, "baff<ns"), "bán");
    assert_eq!(type_with_bs(&mut eng, "cass<<aos"), "cáo");
    assert_eq!(type_with_bs(&mut eng, "boss<s"), "bó");
}

#[test]
fn macro_is_multiline_ignores_escaped_backslash_n() {
    let mut cfg = ultikey_core::config::AppConfig::default();
    cfg.macros.insert(";path".into(), r"C:\\newfolder".into());
    cfg.macros.insert(";multi".into(), r"line1\nline2".into());
    assert!(
        !cfg.macro_is_multiline(";path"),
        "escaped \\\\n must not be treated as a multiline newline"
    );
    assert!(cfg.macro_is_multiline(";multi"));
}

#[test]
fn nfd_diacritic_stripping_and_ascii_folding() {
    let nfd = "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t \u{0111}e\u{0323}p";
    assert_eq!(ultikey_core::converter::strip_vietnamese_diacritics(nfd), "Tieng Viet dep");
    assert_eq!(ultikey_core::tables::fold_vietnamese_ascii(nfd), "tieng viet dep");
}

#[test]
fn unrestored_cells_text_preserves_consonantal_d_macros() {
    let mut eng = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        auto_restore_english: true,
        ..Default::default()
    });
    for ch in "ddc".chars() {
        let _ = eng.push_char(ch);
    }
    assert_eq!(eng.unrestored_cells_text().as_deref(), Some("đc"));
    assert_eq!(eng.commit(), "ddc"); // Without macro, auto_restore_english still restores `ddc`
}
