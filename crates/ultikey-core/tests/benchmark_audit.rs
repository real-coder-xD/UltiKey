// Rust | crates/ultikey-core/tests/benchmark_audit.rs | Round 2 Adversarial Benchmark & Quantitative Audit Suite

use std::time::Instant;
use ultikey_core::config::AppConfig;
use ultikey_core::{EngineConfig, InputMethod, TypingEngine};

fn type_word(eng: &mut TypingEngine, input: &str) -> String {
    eng.reset();
    for ch in input.chars() {
        eng.push_char(ch);
    }
    eng.commit()
}

fn type_stream(eng: &mut TypingEngine, raw: &str) -> String {
    eng.reset_all();
    let mut out = String::new();
    for ch in raw.chars() {
        let is_word = ch.is_ascii_alphabetic()
            || (eng.config.method == InputMethod::Vni && !eng.is_empty() && ch.is_ascii_digit());
        if is_word {
            eng.push_char(ch);
        } else {
            out.push_str(&eng.commit_with_boundary(ch));
            out.push(ch);
        }
    }
    out.push_str(&eng.commit());
    out
}

fn type_with_bs(eng: &mut TypingEngine, seq: &str) -> String {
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
fn audit_1_vietnamese_comprehensive_orthography() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let cases: &[(&str, &str)] = &[
        // Proper names & high-difficulty syllables
        ("Nguyeenx", "Nguyễn"),
        ("Huynhf", "Huỳnh"),
        ("Quynhf", "Quỳnh"),
        ("Phuwowngj", "Phượng"),
        ("Khanhs", "Khánh"),
        ("Thuys", "Thuý"),
        ("Hieeus", "Hiếu"),
        ("Nghiax", "Nghĩa"),
        ("Duyeen", "Duyên"),
        ("Xuyeens", "Xuyến"),
        ("Luyeenj", "Luyện"),
        ("Chuyeen", "Chuyên"),
        ("Tuyeenf", "Tuyền"),
        ("Thuyeets", "Thuyết"),
        ("Quyeets", "Quyết"),
        ("Khueechs", "Khuếch"),
        ("Hoachj", "Hoạch"),
        ("Xoawns", "Xoắn"),
        ("Ngoawfn", "Ngoằn"),
        ("Ngoefo", "Ngoèo"),
        ("Ngoej", "Ngoẹ"),
        ("Ngoeo", "Ngoeo"),
        ("Khoeor", "Khoẻo"),
        ("Khuyur", "Khuỷu"),
        ("Khuyar", "Khuỷa"),
        ("Nguayr", "Nguảy"),
        ("Nguaayr", "Nguẩy"),
        ("Quaayr", "Quẩy"),
        ("Quaays", "Quấy"),
        ("Quaayj", "Quậy"),
        ("Quayr", "Quảy"),
        // gi- full matrix
        ("Giuwax", "Giữa"),
        ("Giuowngf", "Giường"),
        ("Gieengs", "Giếng"),
        ("Gieets", "Giết"),
        ("Gieeux", "Giễu"),
        ("Giawtj", "Giặt"),
        ("Gioir", "Giỏi"),
        ("Giauf", "Giàu"),
        ("Giair", "Giải"),
        ("Giaays", "Giấy"),
        ("Ginf", "Gìn"),
        ("Gif", "Gì"),
        ("Gir", "Gỉ"),
        ("Gis", "Gí"),
        ("Gix", "Gĩ"),
        ("Giowf", "Giờ"),
        ("Giux", "Giũ"),
        ("Giuwx", "Giữ"),
        // qu- full matrix
        ("Quoocs", "Quốc"),
        ("Quys", "Quý"),
        ("Quyts", "Quýt"),
        ("Quyx", "Quỹ"),
        ("Quyj", "Quỵ"),
        ("Quytj", "Quỵt"),
        ("Quaanf", "Quần"),
        ("Quawn", "Quăn"),
        ("Queoj", "Quẹo"),
        ("Quow", "Quơ"),
        ("Quowr", "Quở"),
        // uơ / ươ / ươu / ưu matrix
        ("Thuowr", "Thuở"),
        ("Huow", "Huơ"),
        ("Huwowu", "Hươu"),
        ("Ruwowuj", "Rượu"),
        ("Buwowus", "Bướu"),
        ("Cuwus", "Cứu"),
        ("Luwuj", "Lựu"),
        ("Tuwuj", "Tựu"),
        ("Muwu", "Mưu"),
        ("Suwur", "Sửu"),
        ("Huwux", "Hữu"),
        ("Cuwur", "Cửu"),
        ("Buwur", "Bửu"),
        // uâ / oă / uô / iê / yê
        ("Khuaats", "Khuất"),
        ("Xuaats", "Xuất"),
        ("Tuaats", "Tuất"),
        ("Luaatj", "Luật"),
        ("Suaats", "Suất"),
        ("Thuaatj", "Thuật"),
        ("Quaats", "Quất"),
        ("Quaatj", "Quật"),
        ("Thoawts", "Thoắt"),
        ("Ngoawtj", "Ngoặt"),
        ("Loawts", "Loắt"),
        ("Choawts", "Choắt"),
        ("Hoawcj", "Hoặc"),
        ("Quawcj", "Quặc"),
        // đ full matrix
        ("Ddaats", "Đất"),
        ("Ddawcs", "Đắc"),
        ("Dduwts", "Đứt"),
        ("Dduwcs", "Đức"),
        ("Dduwcj", "Đực"),
        ("Dduwowmj", "Đượm"),
        ("Dduwowng", "Đương"),
        ("Dduwowngf", "Đường"),
        ("Dduooir", "Đuổi"),
        ("Dduooi", "Đuôi"),
        ("Dduoocs", "Đuốc"),
        ("Dduwowcs", "Đước"),
        // yê / iê / uyê / uê / oa / oe
        ("Yeens", "Yến"),
        ("Yeeu", "Yêu"),
        ("Yeeus", "Yếu"),
        ("Yeen", "Yên"),
        ("Thuees", "Thuế"),
        ("Hueej", "Huệ"),
        ("Xueef", "Xuề"),
        ("Loef", "Loè"),
        ("Hoef", "Hoè"),
        ("Khoer", "Khoẻ"),
        ("Toaf", "Toà"),
        ("Hoaf", "Hoà"),
        ("Xoas", "Xoá"),
        ("Quas", "Quá"),
        // c/k/g/gh/ng/ngh spelling rules
        ("Kieems", "Kiếm"),
        ("Ker", "Kẻ"),
        ("Keer", "Kể"),
        ("Kys", "Ký"),
        ("Ghi", "Ghi"),
        ("Gher", "Ghẻ"),
        ("Ghees", "Ghế"),
        ("Nghix", "Nghĩ"),
        ("Ngheef", "Nghề"),
        ("Nghieeng", "Nghiêng"),
        // Free-order diacritic/tone stress
        ("phuongjw", "phượng"),
        ("duongfw", "dường"),
        ("duongfwd", "đường"),
        ("truocsw", "trước"),
        ("nuocsw", "nước"),
        ("muonso", "muốn"),
        ("muono", "muôn"),
        ("cuocjo", "cuộc"),
        ("buoiro", "buổi"),
        ("khuaysa", "khuấy"),
        ("thuyetse", "thuyết"),
        ("quyetse", "quyết"),
        // High-frequency Vietnamese words that MUST NOT be stolen by English dict/stemmer
        ("toots", "tốt"),
        ("soots", "sốt"),
        ("beeps", "bếp"),
        ("seeps", "sếp"),
        ("beef", "bề"),
        ("max", "mã"),
        ("gif", "gì"),
        ("buf", "bù"),
        ("lex", "lẽ"),
        ("var", "vả"),
        ("ver", "vẻ"),
        ("xor", "xỏ"),
        ("sw", "sư"),
        ("bans", "bán"),
        ("maps", "máp"),
        ("tins", "tín"),
        ("lats", "lát"),
        ("cats", "cát"),
        ("ruts", "rút"),
        ("moon", "môn"),
        ("been", "bên"),
        ("teen", "tên"),
    ];

    let mut passed = 0usize;
    let mut failures = Vec::new();
    for &(inp, exp) in cases {
        let got = type_word(&mut eng, inp);
        if got == exp {
            passed += 1;
        } else {
            failures.push(format!("  '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }
    println!("[Audit 1] Vietnamese Orthography & Protection: {passed}/{}", cases.len());
    assert!(
        failures.is_empty(),
        "Audit 1 failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn audit_2_code_urls_emails_paths_acronyms_telex() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let streams = [
        ("https://github.com/user/repo", "https://github.com/user/repo"),
        ("http://localhost:8080/api/v1/users", "http://localhost:8080/api/v1/users"),
        ("www.google.com/search?q=rust", "www.google.com/search?q=rust"),
        ("admin@example.com", "admin@example.com"),
        ("hacker.dev@gmail.com", "hacker.dev@gmail.com"),
        (r"C:\Users\Hacker\Desktop\text.txt", r"C:\Users\Hacker\Desktop\text.txt"),
        ("cargo test --release --workspace", "cargo test --release --workspace"),
        ("git commit -m \"fix password diff error\"", "git commit -m \"fix password diff error\""),
        ("fn get_user_by_id(id: usize) -> Result<String, Error>", "fn get_user_by_id(id: usize) -> Result<String, Error>"),
        ("let mut vec: Vec<String> = Vec::new();", "let mut vec: Vec<String> = Vec::new();"),
        ("const MAX_BUFFER_SIZE: usize = 4096;", "const MAX_BUFFER_SIZE: usize = 4096;"),
        ("0xDEAD_BEEF", "0xDEAD_BEEF"),
        ("foo_bar_baz, getUserById, isPasswordValid", "foo_bar_baz, getUserById, isPasswordValid"),
        ("test.gif, obj.var, api.res, config.ver", "test.gif, obj.var, api.res, config.ver"),
        ("/usr/bin/env, C:\\Users\\var\\buf", "/usr/bin/env, C:\\Users\\var\\buf"),
        ("admin@bar.com, https://foo.bar/var/gif", "admin@bar.com, https://foo.bar/var/gif"),
        ("std::var::ref, core::ops::Add", "std::var::ref, core::ops::Add"),
        ("README.md Cargo.toml package.json index.tsx", "README.md Cargo.toml package.json index.tsx"),
        ("UTF-8, HTTP/2, TCP/IP, JSON, YAML, HTML, CSS, SQL", "UTF-8, HTTP/2, TCP/IP, JSON, YAML, HTML, CSS, SQL"),
        ("x86_64-pc-windows-msvc", "x86_64-pc-windows-msvc"),
        ("Ctrl+Shift+P, Alt+Z, Win+Space", "Ctrl+Shift+P, Alt+Z, Win+Space"),
        ("async/await, map/filter/reduce, push/pop", "async/await, map/filter/reduce, push/pop"),
        ("v1.2.3-beta.1", "v1.2.3-beta.1"),
        // Vietnamese prose around slashes, periods, and colons must STAY 100% Vietnamese!
        ("cos/khoong, dduwngs/sai, truwowcs/sau", "có/không, đứng/sai, trước/sau"),
        ("Xin chaof. Hoom nay tooi gox max laf gif?", "Xin chào. Hôm nay tôi gõ mã là gì?"),
        ("Xin chaof.Tooi ddi ngur.", "Xin chào.Tôi đi ngủ."),
        ("Luwu ys: tooi gox tieengs Vieetj.", "Lưu ý: tôi gõ tiếng Việt."),
    ];

    let mut passed = 0usize;
    let mut failures = Vec::new();
    for (inp, exp) in streams {
        let got = type_stream(&mut eng, inp);
        if got == exp {
            passed += 1;
        } else {
            failures.push(format!("  '{inp}'\n    got:      '{got}'\n    expected: '{exp}'"));
        }
    }
    println!("[Audit 2] Code/URL/Email/CLI streams: {passed}/{}", streams.len());
    assert!(
        failures.is_empty(),
        "Audit 2 failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn audit_3_english_dev_extended_500_words() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let words = [
        // Inflected / suffixed English words
        "tested", "testing", "tests", "texts", "nexts", "loops", "roots", "boots", "keeps",
        "posts", "hosts", "costs", "lists", "casts", "rusts", "fasts", "lasts", "rests",
        "boxes", "fixed", "mixed", "taxes", "buses", "gases", "users", "files", "lines",
        "modes", "nodes", "codes", "dates", "rates", "gates", "bytes", "types", "names",
        "games", "makes", "takes", "gives", "lives", "saves", "moves", "loads", "reads",
        "leads", "needs", "feeds", "seeds", "heads", "deads", "goods", "woods", "foods",
        "books", "looks", "hooks", "tools", "pools", "cools", "rooms", "booms", "zooms",
        "doors", "mores", "cores", "bores", "sores", "pores", "tores", "wore", "worn",
        "worked", "working", "works", "words", "worlds", "forms", "norms", "terms", "perms",
        "forks", "ports", "sorts", "parts", "carts", "darts", "marks", "parks", "darks",
        "starts", "charts", "smarts", "hearts", "alerts", "asserts", "inserts", "reverts",
        "exports", "imports", "reports", "supports", "deports", "efforts", "comforts",
        "passed", "passing", "passes", "missed", "missing", "misses", "messed", "messes",
        "logged", "logging", "logger", "logs", "tagged", "tags", "bugs", "debugs",
        "builds", "fields", "yields", "shields", "wields", "holds", "folds", "golds",
        "failed", "failing", "fails", "mailed", "mails", "rails", "tails", "nails",
        "called", "calling", "calls", "walls", "falls", "balls", "halls", "malls",
        "pulled", "pulling", "pulls", "fulls", "nulls", "hulls", "bulls", "dulls",
        "pushed", "pushing", "pushes", "rushes", "flushes", "crushes", "brushes",
        "cached", "caching", "caches", "matched", "matches", "patched", "patches",
        "fetched", "fetches", "watched", "watches", "catches", "batches", "latches",
        "parsed", "parsing", "parses", "merged", "merging", "merges", "purged",
        "locked", "locking", "locks", "blocks", "clocks", "stocks", "mocks", "socks",
        "packed", "packing", "packs", "stacks", "tracks", "cracks", "hacks", "backs",
        "picked", "picking", "picks", "clicks", "tricks", "sticks", "bricks", "ticks",
        "linked", "linking", "links", "sinks", "pinks", "thinks", "drinks", "shrinks",
        "synced", "syncing", "syncs", "asyncs",
        // Non-Vietnamese tech tokens & acronyms
        "api", "app", "arg", "args", "aux", "avg", "awk", "baz", "bin", "bit",
        "cfg", "cgi", "cli", "cmd", "cmp", "com", "cpu", "crc", "css", "csv", "ctx",
        "cwd", "dbg", "deb", "del", "dep", "dev", "dll", "dmg", "dns", "doc",
        "docs", "dom", "dot", "dpi", "dst", "dto", "dup", "env", "err",
        "etc", "exe", "exp", "ext", "faq", "fat", "fd", "ffi", "fmt", "foo", "fps", "ftp",
        "gcc", "gdb", "get", "git", "gnu", "gpu", "gui", "hex", "hid", "hkl", "hr",
        "html", "http", "https", "hwnd", "i32", "i64", "ico", "ide", "idl", "iid", "ime",
        "img", "inc", "inf", "ini", "int", "ipc", "iso", "jar", "jpg", "jpeg", "json", "jsx",
        "jwt", "kbd", "key", "kit", "lan", "len", "let", "lib", "loc", "log", "lpm",
        "lua", "mac", "map", "md", "mem", "min", "mip", "mit", "mk", "mod", "mov",
        "mp3", "mp4", "msg", "msi", "mtu", "mut", "mvc", "nat", "net", "new", "nil", "nix",
        "npm", "npx", "ntp", "nul", "num", "obj", "ocr", "odd", "oem", "off", "oid", "ok",
        "old", "oop", "opt", "org", "out", "pad", "pak", "pat",
        "pcb", "pdf", "pem", "php", "pid", "pin", "pip", "pkg", "png", "poc", "pod", "pop",
        "pow", "ppm", "pre", "pro", "ptr", "pub", "put", "pwd", "py", "qml", "qos",
        "ram", "raw", "rc", "rdp", "reg", "rel", "rem", "rep", "req", "ret",
        "rev", "rgb", "rip", "rom", "row", "rpc", "rpm", "rsa", "rss", "rtf", "rtl", "run",
        "sdk", "sec", "sed", "sel", "seq", "set", "sha", "sh", "sig", "sim", "sip",
        "sku", "sla", "smb", "sms", "soa", "soc", "sol", "sql", "src", "ssh", "ssl", "sso",
        "std", "str", "sub", "sum", "svg", "svn", "sym", "sys", "tab", "tag", "tar",
        "tax", "tcp", "tdp", "tel", "tmp", "tls", "toc", "tok", "top", "tor", "ts", "tsf",
        "tsx", "ttl", "tty", "txt", "u8", "u16", "u32", "u64", "uac", "udp", "ui", "uid",
        "uml", "url", "usb", "usd", "utc", "utf", "uwp", "val",
        "vba", "vcs", "vec", "vga", "vim", "vip", "vk", "vm", "vnc", "vod", "vol",
        "vpn", "vps", "vram", "vs", "vue", "wan", "war", "wav", "web", "win", "wmi", "wpa",
        "wsl", "www", "x64", "x86", "xml", "xsd", "xsl", "xss", "xz", "yaml", "yml",
        "zip", "zsh",
    ];

    let mut passed = 0usize;
    let mut failures = Vec::new();
    for word in words {
        let got = type_word(&mut eng, word);
        if got == word {
            passed += 1;
        } else {
            failures.push(format!("  '{word}' -> '{got}'"));
        }
    }
    println!("[Audit 3] Extended English/Dev 500+ words: {passed}/{}", words.len());
    assert!(
        failures.is_empty(),
        "Audit 3 failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn audit_4_vni_digits_mixed_with_words() {
    let mut eng = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    });

    let vi_cases = [
        ("Vie6t5", "Việt"),
        ("tie6ng1", "tiếng"),
        ("d9uo7c5", "được"),
        ("nguo7i2", "người"),
        ("hoac85", "hoặc"),
        ("thuo73", "thuở"),
        ("huo7", "huơ"),
        ("ruou75", "rượu"),
        ("quye6n2", "quyền"),
        ("giuong72", "giường"),
        ("be6nh5", "bệnh"),
        ("benh56", "bệnh"),
    ];
    let mut vi_fail = Vec::new();
    for (inp, exp) in vi_cases {
        let got = type_word(&mut eng, inp);
        if got != exp {
            vi_fail.push(format!("  VNI VI '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    let tech_cases = [
        "v2", "h2o", "mp3", "mp4", "x64", "x86", "win11", "utf8", "sha256",
        "base64", "ec2", "s3", "k8s", "i18n", "a11y", "u32", "i32", "i64", "f32",
        "http2", "ipv4", "ipv6", "es6", "html5", "css3", "vue3", "web3",
        "gpt4", "arm64", "win32", "crc32", "md5", "rc4", "rsa2048",
    ];
    let mut tech_fail = Vec::new();
    for tok in tech_cases {
        let got = type_stream(&mut eng, tok);
        if got != tok {
            tech_fail.push(format!("  VNI Tech '{tok}' -> got '{got}'"));
        }
    }
    println!(
        "[Audit 4] VNI Vietnamese: {}/{}, VNI Tech-with-digits: {}/{}",
        vi_cases.len() - vi_fail.len(),
        vi_cases.len(),
        tech_cases.len() - tech_fail.len(),
        tech_cases.len()
    );
    assert!(
        vi_fail.is_empty() && tech_fail.is_empty(),
        "Audit 4 failures:\n{}\n{}",
        vi_fail.join("\n"),
        tech_fail.join("\n")
    );
}

#[test]
fn audit_5_undo_backspace_casing_and_config() {
    let mut eng = TypingEngine::new(EngineConfig::default());

    let cases = [
        ("VIEETJ", "VIỆT"),
        ("HOAWCJ", "HOẶC"),
        ("THUOWR", "THUỞ"),
        ("NGUWOWIF", "NGƯỜI"),
        ("DDUWOWCJ", "ĐƯỢC"),
        ("PASSWORD", "PASSWORD"),
        ("Password", "Password"),
        ("DIFF", "DIFF"),
        ("TEXT", "TEXT"),
        ("DATA", "DATA"),
        // Backspace torture (including deleting tone-bearing vowel!)
        ("dduwowcj<<cj", "đực"),
        ("dduwowcj<<owcj", "được"),
        ("hoawcj<<awcj", "hoặc"),
        ("tieengs<<<<<<", ""),
        ("password<<<ord", "password"),
        ("password<<<<word", "password"),
        ("texxt<<xt", "text"),
        ("muoons<<ns", "mún"),
        ("muoons<<oons", "muốn"),
        ("ruwowuj<<uj", "rựu"),
        ("ruwowuj<<owuj", "rượu"),
    ];
    let mut failures = Vec::new();
    for &(inp, exp) in &cases {
        let got = type_with_bs(&mut eng, inp);
        if got != exp {
            failures.push(format!("  '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    // Config smart-app, per-app method override & macro checks
    let mut cfg = AppConfig::default();
    assert!(!cfg.to_engine_config(Some("code.exe")).enabled);
    assert!(!cfg.to_engine_config(Some("CODE.EXE")).enabled);
    assert!(!cfg.to_engine_config(Some("WindowsTerminal.exe")).enabled);
    assert!(cfg.to_engine_config(Some("notepad.exe")).enabled);
    assert!(cfg.to_engine_config(Some("chrome.exe")).enabled);
    assert_eq!(cfg.to_engine_config(Some("notepad.exe")).method, InputMethod::Telex);
    cfg.app_methods.insert("notepad.exe".to_string(), InputMethod::Vni);
    assert_eq!(cfg.to_engine_config(Some("NOTEPAD.EXE")).method, InputMethod::Vni);
    assert_eq!(cfg.to_engine_config(Some("chrome.exe")).method, InputMethod::Telex);
    assert_eq!(cfg.expand_macro(";vn").as_deref(), Some("Việt Nam"));
    assert_eq!(cfg.expand_macro(";VN").as_deref(), Some("VIỆT NAM"));
    assert_eq!(cfg.expand_macro(";tv").as_deref(), Some("tiếng Việt"));
    assert_eq!(cfg.expand_macro(";Tv").as_deref(), Some("Tiếng Việt"));
    assert_eq!(cfg.expand_macro(";uk").as_deref(), Some("UltiKey"));
    assert_eq!(cfg.expand_macro(";unknown"), None);

    // Bracket shortcuts (`[` -> `ư`, `]` -> `ơ`) & User Custom Whitelist
    let mut br = TypingEngine::new(EngineConfig {
        bracket_shortcuts: true,
        ignore_words: vec!["fpt".into(), "mybrand".into(), "vng".into()],
        ..Default::default()
    });
    assert_eq!(type_word(&mut br, "t[s"), "tứ");
    assert_eq!(type_word(&mut br, "t]i"), "tơi");
    assert_eq!(type_word(&mut br, "dd[]cj"), "được");
    assert_eq!(type_word(&mut br, "[["), "[");
    assert_eq!(type_word(&mut br, "]]"), "]");
    assert_eq!(type_word(&mut br, "mybrand"), "mybrand");
    assert_eq!(type_word(&mut br, "FPT"), "FPT");

    // Committed-word re-editing (TSF surrounding text hydration)
    let mut re = TypingEngine::new(EngineConfig::default());
    assert_eq!(re.hydrate_and_push("hoa", 'f').unwrap().text, "hoà");
    assert_eq!(re.commit(), "hoà");
    assert_eq!(re.hydrate_and_push("mà", 's').unwrap().text, "má");
    assert_eq!(re.commit(), "má");
    assert_eq!(re.hydrate_and_push("mà", 'z').unwrap().text, "ma");
    assert_eq!(re.commit(), "ma");
    assert_eq!(re.hydrate_and_push("Việt", 's').unwrap().text, "Viết");
    assert_eq!(re.commit(), "Viết");
    // Multi-step re-edit: `duoc` + `w` -> `dươc` + `d` -> `đươc` + `j` -> `được`
    assert_eq!(re.hydrate_and_push("duoc", 'w').unwrap().text, "dươc");
    assert_eq!(re.push_char('d').text, "đươc");
    assert_eq!(re.push_char('j').text, "được");
    assert_eq!(re.commit(), "được");
    // Must NEVER hijack English/non-Vietnamese words or no-op appends
    assert!(re.hydrate_and_push("text", 's').is_none());
    assert!(re.hydrate_and_push("hello", 's').is_none());
    assert!(re.hydrate_and_push("password", 's').is_none());
    assert!(re.hydrate_and_push("tiế", 'p').is_none());
    assert_eq!(re.hydrate_and_push("tiếp", 'j').unwrap().text, "tiệp");
    assert_eq!(re.commit(), "tiệp");

    // Quick Telex consonant shortcuts (`cc->ch`, `gg->gi`, `kk->kh`, `nn->ng`, `qq->qu`, `pp->ph`, `tt->th`)
    let mut qt = TypingEngine::new(EngineConfig {
        quick_telex: true,
        ..Default::default()
    });
    for (inp, exp) in [
        ("ccaof", "chào"),
        ("ggaf", "già"),
        ("kkoong", "không"),
        ("nnayf", "ngày"),
        ("nnuwowif", "người"),
        ("qqas", "quá"),
        ("qqyeets", "quyết"),
        ("ppowr", "phở"),
        ("ttichs", "thích"),
        ("Ttichs", "Thích"),
        ("TTICHS", "THÍCH"),
        ("ccc", "cc"),
        ("ttt", "tt"),
    ] {
        assert_eq!(type_word(&mut qt, inp), exp, "Quick Telex failed on '{inp}'");
    }

    println!("[Audit 5] Casing/Backspace/Config/QuickTelex: {}/{}", cases.len() - failures.len(), cases.len());
    assert!(
        failures.is_empty(),
        "Audit 5 failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn audit_6_throughput_and_latency_500k() {
    let mut eng = TypingEngine::new(EngineConfig::default());
    let sample = "Tooi ddang code Rust vowis egui vaf tokio treen Windows. Kieemr tra password, diff, error, array vaf buffer trong server! Hoawcj laf duocjdw, hoawcj laf khuechse beenhj trong mootj lats. ";
    let chars: Vec<char> = sample.chars().collect();
    let total_keys = 500_000usize;

    let start = Instant::now();
    for i in 0..total_keys {
        let ch = chars[i % chars.len()];
        if ch.is_ascii_alphabetic() {
            let _ = eng.push_char(ch);
        } else {
            let _ = eng.commit();
        }
    }
    let elapsed = start.elapsed();
    let ns_per_key = elapsed.as_nanos() as f64 / total_keys as f64;
    let keys_per_sec = total_keys as f64 / elapsed.as_secs_f64();
    println!(
        "[Audit 6] 500k realistic bilingual keystrokes: {:?} ({:.1} ns/key, {:.0} keys/sec)",
        elapsed, ns_per_key, keys_per_sec
    );
    assert!(elapsed.as_secs() < 5, "Too slow: {:?}", elapsed);
}

#[test]
fn audit_7_mega_fuzz_1m_all_modes_and_invariants() {
    use ultikey_core::converter::{
        invert_case, strip_vietnamese_diacritics, tcvn3_to_unicode, to_title_case,
        vni_windows_to_unicode,
    };
    use ultikey_core::ToneStyle;

    let mut eng = TypingEngine::new(EngineConfig::default());
    let alphabet: Vec<char> =
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_./\\:@,;!? "
            .chars()
            .collect();
    let hydrate_seeds = [
        "hoa", "duoc", "mà", "tiếng", "Việt", "hoặc", "người", "text", "hello", "password", "tiế",
        "tiếp", "123", "a", "",
    ];

    let mut state: u64 = 0xCAFE_BABE_9988_7766;
    let total = 1_000_000u32;
    let start = Instant::now();

    for step in 0..total {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let r = (state >> 32) as usize;

        match r % 32 {
            0 => {
                let _ = eng.commit();
            }
            1 => {
                let _ = eng.backspace();
            }
            2 => {
                eng.reset_all();
            }
            3 => {
                let seed = hydrate_seeds[r % hydrate_seeds.len()];
                let ch = alphabet[r % 62];
                let _ = eng.hydrate_and_push(seed, ch);
            }
            _ => {
                let ch = alphabet[r % alphabet.len()];
                if ch.is_ascii_alphabetic()
                    || (eng.config.method == InputMethod::Vni && !eng.is_empty() && ch.is_ascii_digit())
                {
                    let out = eng.push_char(ch);
                    assert!(!out.text.is_empty());
                } else {
                    let _ = eng.commit_with_boundary(ch);
                }
            }
        }

        if step % 10_000 == 0 {
            let mode = (step / 10_000) % 4;
            eng.config.method = if mode % 2 == 0 {
                InputMethod::Telex
            } else {
                InputMethod::Vni
            };
            eng.config.quick_telex = mode >= 2;
            eng.config.tone_style = if (step / 20_000) % 2 == 0 {
                ToneStyle::Modern
            } else {
                ToneStyle::Classic
            };
        }
    }

    // Verify converter invariants on Vietnamese + legacy samples
    let samples = [
        "TiÕng ViÖt §Ñp 100%",
        "Tieáng Vieät Coäng Hoøa Xaõ Hoäi Chuû Nghóa",
        "Xin chào Việt Nam! Đường phố buổi sáng rất đẹp.",
        "xIN cHÀO uLTIkEY 2026",
    ];
    for s in samples {
        let u1 = tcvn3_to_unicode(s);
        let u2 = vni_windows_to_unicode(s);
        let stripped = strip_vietnamese_diacritics(&u2);
        assert!(stripped.is_ascii() || !stripped.is_empty());
        let titled = to_title_case(&u1);
        let inv = invert_case(&invert_case(&titled));
        assert_eq!(inv, titled);
    }

    let elapsed = start.elapsed();
    let ns_per_op = elapsed.as_nanos() as f64 / total as f64;
    println!(
        "[Audit 7] 1,000,000 all-mode fuzz ops (Telex/VNI/QuickTelex/Hydrate/ContextShield): {:?} ({:.1} ns/op)",
        elapsed, ns_per_op
    );
    assert!(elapsed.as_secs() < 5, "1M fuzz too slow: {:?}", elapsed);
}
