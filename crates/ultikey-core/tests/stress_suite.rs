// Rust | crates/ultikey-core/tests/stress_suite.rs | Comprehensive Vietnamese, Bilingual, Backspace, Undo & Fuzz stress tests

use ultikey_core::{EngineConfig, InputMethod, ToneStyle, TypingEngine};

fn run_word(eng: &mut TypingEngine, keys: &str) -> String {
    eng.reset();
    for ch in keys.chars() {
        eng.push_char(ch);
    }
    eng.commit()
}

fn run_with_backspaces(eng: &mut TypingEngine, seq: &str) -> String {
    eng.reset();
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
fn stress_telex_free_order_and_complex_syllables() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let cases = [
        // Free-order diacritic & tone placement
        ("tieengs", "tiếng"),
        ("tiengse", "tiếng"),
        ("tienges", "tiếng"),
        ("dduwowcj", "được"),
        ("dduowcj", "được"),
        ("dduocjw", "được"),
        ("dduocwj", "được"),
        ("duocwjd", "được"),
        ("duocjdw", "được"),
        ("nguwowif", "người"),
        ("nguoifw", "người"),
        ("nguoiwf", "người"),
        ("truwowngf", "trường"),
        ("truongwf", "trường"),
        ("truongfw", "trường"),
        ("chuwowng", "chương"),
        ("chuongw", "chương"),
        ("khuyeenf", "khuyền"),
        ("khuyenef", "khuyền"),
        ("nghieeng", "nghiêng"),
        ("nghiengse", "nghiếng"),
        ("quyeenf", "quyền"),
        ("quyenef", "quyền"),
        ("quyenfe", "quyền"),
        ("gieengs", "giếng"),
        ("giengse", "giếng"),
        ("thuowngr", "thưởng"),
        ("thuongwr", "thưởng"),
        ("thuongrw", "thưởng"),
        ("luwowngj", "lượng"),
        ("luongwj", "lượng"),
        ("buwowcs", "bước"),
        ("buocws", "bước"),
        ("muwowif", "mười"),
        ("muoiwf", "mười"),
        ("cuwowif", "cười"),
        ("cuoiwf", "cười"),
        ("tuwowis", "tưới"),
        ("tuoiws", "tưới"),
        ("huwowu", "hươu"),
        ("ruwowuj", "rượu"),
        ("ruoujw", "rượu"),
        ("thuaanf", "thuần"),
        ("thuanaf", "thuần"),
        ("hoangf", "hoàng"),
        ("khoanr", "khoản"),
        ("toans", "toán"),
        ("ngoaif", "ngoài"),
        ("xoays", "xoáy"),
        // oă cluster (`oa` + `w` must breve `a`, NEVER horn `o` into `ơa`)
        ("hoawcj", "hoặc"),
        ("xoawns", "xoắn"),
        ("thoawts", "thoắt"),
        ("ngoawtj", "ngoặt"),
        ("hoawngr", "hoẳng"),
        ("quawng", "quăng"),
        // Free-order `e` -> `ê` before `ch`/`nh` codas
        ("beenhj", "bệnh"),
        ("benhje", "bệnh"),
        ("benhej", "bệnh"),
        ("khueechs", "khuếch"),
        ("khuechse", "khuếch"),
        ("khueches", "khuếch"),
        // Common Vietnamese words that must NOT be broken by English dict
        ("lats", "lát"),
        ("cats", "cát"),
        ("ruts", "rút"),
        ("moon", "môn"),
        ("been", "bên"),
        ("teen", "tên"),
        ("thuowr", "thuở"),
        ("huow", "huơ"),
        ("quow", "quơ"),
        ("khuaysa", "khuấy"),
        ("khuaays", "khuấy"),
        ("buooir", "buổi"),
        ("muoons", "muốn"),
        ("cuoocj", "cuộc"),
        // Special gi- and qu- rules
        ("quas", "quá"),
        ("quys", "quý"),
        ("quyr", "quỷ"),
        ("quyeets", "quyết"),
        ("quees", "quế"),
        ("quef", "què"),
        ("quawng", "quăng"),
        ("quaanf", "quần"),
        ("giaf", "già"),
        ("gif", "gì"),
        ("giuf", "giù"),
        ("giuwax", "giữa"),
        ("giuowngf", "giường"),
        ("gieets", "giết"),
        ("gias", "giá"),
        ("gioir", "giỏi"),
        // Standalone w -> ư
        ("w", "ư"),
        ("tw", "tư"),
        ("nhw", "như"),
        ("swr", "sử"),
        ("thwr", "thử"),
        // Tone replacement & z removal
        ("masf", "mà"),
        ("masr", "mả"),
        ("masj", "mạ"),
        ("masz", "ma"),
        ("tieengsz", "tiêng"),
        // Casing preservation
        ("VIEETJ", "VIỆT"),
        ("DDUWOWCJ", "ĐƯỢC"),
        ("NGUWOWIF", "NGƯỜI"),
        ("TRUWOWNGF", "TRƯỜNG"),
        ("TIEENGS", "TIẾNG"),
        ("Vieetj", "Việt"),
        ("Dduwowcj", "Được"),
        ("Ddawng", "Đăng"),
        ("Uwng", "Ưng"),
        ("Ow", "Ơ"),
    ];

    let mut failures = Vec::new();
    for (input, expected) in cases {
        let actual = run_word(&mut eng, input);
        if actual != expected {
            failures.push(format!("  '{input}' -> got '{actual}', expected '{expected}'"));
        }
    }
    assert!(
        failures.is_empty(),
        "Telex failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn stress_vni_free_order_and_undo() {
    let mut eng = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    });

    let cases = [
        ("tie6ng1", "tiếng"),
        ("tieng61", "tiếng"),
        ("tieng16", "tiếng"),
        ("d9uo7c5", "được"),
        ("duoc759", "được"),
        ("duoc975", "được"),
        ("nguo7i2", "người"),
        ("truong72", "trường"),
        ("ho7n", "hơn"),
        ("a8n", "ăn"),
        ("a6n", "ân"),
        ("ruou75", "rượu"),
        ("quye6n2", "quyền"),
        ("giuong72", "giường"),
        // VNI double-tap undo
        ("a11", "a1"),
        ("a66", "a6"),
        ("a88", "a8"),
        ("d99", "d9"),
        ("u77", "u7"),
    ];

    let mut failures = Vec::new();
    for (input, expected) in cases {
        let actual = run_word(&mut eng, input);
        if actual != expected {
            failures.push(format!("  '{input}' -> got '{actual}', expected '{expected}'"));
        }
    }
    assert!(
        failures.is_empty(),
        "VNI failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn stress_bilingual_english_and_dev_vocabulary() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let words = [
        // Tricky Telex-colliding English & programming words
        "text", "next", "test", "left", "soft", "sort", "port", "part", "cart", "dart",
        "fast", "last", "list", "must", "post", "host", "most", "cost", "lost", "past",
        "best", "rest", "world", "windows", "software", "system", "struct", "async", "await",
        "const", "match", "trait", "extern", "unsafe", "return", "import", "export", "default",
        "public", "private", "function", "variable", "string", "vector", "option", "result",
        "unwrap", "expect", "format", "println", "browser", "chrome", "firefox", "github",
        "docker", "typescript", "javascript", "python", "golang", "powershell", "terminal",
        "database", "endpoint", "response", "request", "middleware", "framework", "component",
        "interface", "architecture", "configuration", "implementation", "authentication",
        "performance", "optimization", "deployment", "production", "repository", "workspace",
        "screenshot", "clipboard", "password", "username", "localhost", "websocket",
        // W-words & double-d words
        "for", "from", "with", "what", "when", "where", "while", "write", "work", "word",
        "web", "win", "was", "way", "war", "wow", "why", "who", "wifi", "view", "new", "now",
        "how", "show", "flow", "grow", "know", "slow", "draw", "add", "odd", "good", "need",
        "feed", "seed", "dead", "read", "head", "lead", "load", "code", "mode", "node", "todo",
        "sudo", "data", "date", "edit", "diff", "debug", "build", "field", "child", "would",
        "could", "should", "middle", "hidden", "sudden", "discord", "android", "download",
        "dashboard", "command", "extend", "append", "depend", "render", "sender", "header",
        "border", "folder", "order", "under", "index", "model", "modern", "module", "video",
        "audio", "studio", "radio", "media", "redis", "redux", "dude", "goto", "mono", "meme",
        "photo", "gene", "focus", "server", "google", "logo", "cool", "tool", "loop", "root",
        "boot", "keep", "deep", "seem", "meet", "box", "tax", "mix", "bus", "gas", "has", "yes",
        "tokio", "serde", "egui", "eframe", "winit", "rustup", "clippy", "cargo", "crate",
        // Double-letter English words (`ss`, `ff`, `rr`) that trigger Telex undo mid-word
        "pass", "password", "passkey", "class", "less", "mess", "boss", "loss", "miss", "kiss",
        "cross", "dress", "press", "stress", "guess", "access", "process", "success", "message",
        "session", "issue", "asset", "assert", "assign", "missing", "passing", "express",
        "address", "compass", "massive", "passive", "classic", "glass", "grass", "brass", "mass",
        "bass", "chess", "bless", "lesson", "vessel", "fossil", "gossip", "missile",
        "diff", "off", "offer", "office", "offline", "offset", "effect", "effort", "coffee",
        "staff", "stuff", "cliff", "stiff", "sniff", "buffer", "suffer", "differ", "different",
        "difference", "suffix", "traffic", "waffle", "shuffle", "muffin", "official", "buff",
        "array", "error", "err", "sorry", "carry", "marry", "worry", "hurry", "curry", "berry",
        "cherry", "ferry", "merry", "mirror", "horror", "terror", "arrow", "narrow", "borrow",
        "sorrow", "correct", "current", "currency", "arrange", "arrest", "arrive", "barrier",
        "carrier", "warrior", "barrel", "carrot", "parrot", "torrent", "override", "territory",
        "tomorrow", "rust", "cast", "postgres", "sqlite", "graphql", "regex", "stdin", "stdout",
        "stderr", "webpack", "kubectl", "terraform", "eslint", "prettier", "monorepo",
    ];

    let mut failures = Vec::new();
    for word in words {
        let actual = run_word(&mut eng, word);
        if actual != word {
            failures.push(format!("  '{word}' -> '{actual}'"));
        }
    }
    assert!(
        failures.is_empty(),
        "English/dev failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn stress_backspace_editing_and_retyping() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let cases = [
        ("tieengs<<p", "tiếp"),
        ("dduwowcj<<<<", ""),
        ("text<t", "text"),
        ("texxt<t", "text"),
        ("hoaf<is", "hói"),
        ("hoaf<ais", "hoái"),
        ("nguwowif<cj", "ngược"),
    ];
    let mut failures = Vec::new();
    for (seq, expected) in cases {
        let actual = run_with_backspaces(&mut eng, seq);
        if actual != expected {
            failures.push(format!("  '{seq}' -> got '{actual}', expected '{expected}'"));
        }
    }
    assert!(
        failures.is_empty(),
        "Backspace failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn stress_modern_vs_classic_tone_rules() {
    let mut modern = TypingEngine::new(EngineConfig {
        tone_style: ToneStyle::Modern,
        ..Default::default()
    });
    let mut classic = TypingEngine::new(EngineConfig {
        tone_style: ToneStyle::Classic,
        ..Default::default()
    });

    for (raw, exp_mod, exp_cls) in [
        ("hoaf", "hoà", "hòa"),
        ("hoef", "hoè", "hòe"),
        ("thuys", "thuý", "thúy"),
        ("loas", "loá", "lóa"),
        ("khoer", "khoẻ", "khỏe"),
        ("quys", "quý", "quý"), // `qu` is initial, so only 1 vowel `y` in both styles!
        ("hoangf", "hoàng", "hoàng"), // has coda -> 2nd vowel in both styles!
    ] {
        assert_eq!(run_word(&mut modern, raw), exp_mod, "Modern failed on '{raw}'");
        assert_eq!(run_word(&mut classic, raw), exp_cls, "Classic failed on '{raw}'");
    }
}

#[test]
fn stress_bilingual_real_sentences_and_punctuation() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let type_sentence = |eng: &mut TypingEngine, raw: &str| -> String {
        eng.reset();
        let mut out = String::new();
        for ch in raw.chars() {
            if ch.is_ascii_alphanumeric() {
                eng.push_char(ch);
            } else {
                out.push_str(&eng.commit());
                out.push(ch);
            }
        }
        out.push_str(&eng.commit());
        out
    };

    let sentences = [
        (
            "Tooi ddang code Rust vowis egui vaf tokio treen Windows.",
            "Tôi đang code Rust với egui và tokio trên Windows.",
        ),
        (
            "Kieemr tra password, diff, error, array vaf buffer trong server!",
            "Kiểm tra password, diff, error, array và buffer trong server!",
        ),
        (
            "Hoawcj laf duocjdw, hoawcj laf khuechse beenhj trong mootj lats.",
            "Hoặc là được, hoặc là khuếch bệnh trong một lát.",
        ),
        (
            "Gox text, next, left, soft, sort, port, cast, last, rust, data, goto, mono, meme, dude!",
            "Gõ text, next, left, soft, sort, port, cast, last, rust, data, goto, mono, meme, dude!",
        ),
        (
            "Nguwowif Vieetj gox tieengs Vieetj raats nhanh vowis UltiKey.",
            "Người Việt gõ tiếng Việt rất nhanh với UltiKey.",
        ),
    ];

    let mut failures = Vec::new();
    for (raw, expected) in sentences {
        let actual = type_sentence(&mut eng, raw);
        if actual != expected {
            failures.push(format!("  '{raw}'\n    got:      '{actual}'\n    expected: '{expected}'"));
        }
    }
    assert!(
        failures.is_empty(),
        "Sentence failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn stress_fuzz_100k_keystrokes_no_panic_and_fast() {
    let mut eng = TypingEngine::new(EngineConfig::default());
    let alphabet: Vec<char> = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars().collect();
    let mut state: u64 = 0xDEAD_BEEF_CAFE_1337;

    let start = std::time::Instant::now();
    for step in 0..100_000u32 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r = (state >> 32) as usize;
        match r % 20 {
            0 => {
                let _ = eng.commit();
            }
            1 => {
                let _ = eng.backspace();
            }
            _ => {
                let ch = alphabet[r % alphabet.len()];
                let out = eng.push_char(ch);
                assert!(!out.text.is_empty());
            }
        }
        if step % 5000 == 0 {
            eng.config.method = if (step / 5000) % 2 == 0 {
                InputMethod::Telex
            } else {
                InputMethod::Vni
            };
        }
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 2000,
        "100k keystrokes too slow: {:?}",
        elapsed
    );
}
