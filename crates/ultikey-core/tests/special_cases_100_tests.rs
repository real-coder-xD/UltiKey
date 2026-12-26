// Rust | crates/ultikey-core/tests/special_cases_100_tests.rs
// 100 targeted unit tests covering Vietnamese special clusters, special characters,
// bilingual Vietnamese-English streams, code/URL/email/path shields, folder naming,
// Backspace/Esc/re-hydration, macros, converters, and configuration invariants.

use ultikey_core::config::{AppConfig, AppToggleHotkey, MacroContext, split_macro_cursor};
use ultikey_core::converter::{
    convert_rtf_to_unicode, invert_case, nfd_to_nfc, strip_vietnamese_diacritics, tcvn3_to_unicode,
    to_title_case, unicode_to_tcvn3, unicode_to_vni_windows, viqr_to_unicode,
    vni_windows_to_unicode,
};
use ultikey_core::{EngineConfig, InputMethod, ToneStyle, TypingEngine};

fn type_stream(engine: &mut TypingEngine, input: &str) -> String {
    engine.reset_all();
    let mut out = String::new();
    for ch in input.chars() {
        if ch == '\x08' {
            if !engine.is_empty() {
                engine.backspace();
            } else {
                out.pop();
            }
            continue;
        }
        let is_word_key = ch.is_ascii_alphabetic()
            || (engine.config.method == InputMethod::Vni
                && ch.is_ascii_digit()
                && !engine.is_empty())
            || (engine.config.method == InputMethod::Telex
                && engine.config.bracket_shortcuts
                && matches!(ch, '[' | ']' | '{' | '}'));
        if is_word_key {
            engine.push_char(ch);
        } else {
            let committed = engine.commit_with_boundary(ch);
            out.push_str(&committed);
            out.push(ch);
        }
    }
    out.push_str(&engine.commit());
    out
}

fn telex() -> TypingEngine {
    TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        auto_restore_english: true,
        english_dict_override: true,
        ..Default::default()
    })
}

fn telex_classic() -> TypingEngine {
    TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Classic,
        auto_restore_english: true,
        english_dict_override: true,
        ..Default::default()
    })
}

fn vni() -> TypingEngine {
    TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Modern,
        auto_restore_english: true,
        english_dict_override: true,
        ..Default::default()
    })
}

// ============================================================================
// GROUP 1 (001-015): Vietnamese special clusters, diphthongs, triphthongs, undo
// ============================================================================

#[test]
fn test_001_gi_standalone_w_cluster() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "giwx giwax giwongf giwong giwocj giwocs giww Giwx GIWAX"),
        "giữ giữa giường giương giược giước giw Giữ GIỮA"
    );
}

#[test]
fn test_002_oao_and_oeo_triphthongs() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "ngoao ngoafo ngoaso ngoefo khoero ngoeo"),
        "ngoao ngoào ngoáo ngoèo khoẻo ngoeo"
    );
}

#[test]
fn test_003_uu_horn_lands_on_first_u_and_undoes() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "cuuws luwu luwuj muwu huwux suwur tuwuj cuuww"),
        "cứu lưu lựu mưu hữu sửu tựu cuuw"
    );
}

#[test]
fn test_004_uo_horn_open_vs_closed_upgrade() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "huow thuowr nguwowif dduwowcj ruwowuj nuwowcs"),
        "huơ thuở người được rượu nước"
    );
}

#[test]
fn test_005_qu_cluster_tones_and_diacritics() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "quys quas quaf quoocs quyeenf quyst quaanr quaans quawnj quetj"),
        "quý quá quà quốc quyền quýt quẩn quấn quặn quẹt"
    );
}

#[test]
fn test_006_gi_initial_and_gi_syllables() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "giaf gias giar giax gif gifn gieengs gieets gior gioir giups giun"),
        "già giá giả giã gì gìn giếng giết giỏ giỏi giúp giun"
    );
}

#[test]
fn test_007_uy_uya_uye_uyu_clusters() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "khuya khuyru khuyeets tuyeens tuyeetj huynhf thuyr duyeetj xuyeen"),
        "khuya khuỷu khuyết tuyến tuyệt huỳnh thuỷ duyệt xuyên"
    );
}

#[test]
fn test_008_ie_ye_ieu_yeu_clusters() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "tieengs vieetj yeeu yeens yeemr hieeur kieeuf chieeuf nghieeng chuyeenj"),
        "tiếng việt yêu yến yểm hiểu kiều chiều nghiêng chuyện"
    );
}

#[test]
fn test_009_modern_vs_classic_tone_placement() {
    let mut em = telex();
    let mut ec = telex_classic();
    assert_eq!(type_stream(&mut em, "hoaf hoas hoef khoer thuys tuyf quys gias"), "hoà hoá hoè khoẻ thuý tuỳ quý giá");
    assert_eq!(type_stream(&mut ec, "hoaf hoas hoef khoer thuys tuyf quys gias"), "hòa hóa hòe khỏe thúy tùy quý giá");
}

#[test]
fn test_010_telex_free_order_and_early_tone() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "tieengs tiengse tiseeng dduwowcj duocjdw ddujowc ngufowi trufowng"),
        "tiếng tiếng tiếng được được được người trường"
    );
}

#[test]
fn test_011_live_vowel_diacritic_switching() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "caanw cawna coongw cowngo thuoonw thuowno cuooisw cuwowiso"),
        "căn cân cơng công thươn thuôn cưới cuối"
    );
}

#[test]
fn test_012_live_tone_replacement_cycling() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "asf asfr asfrx asfrxj asfrxjz tieengsfrxj"),
        "à ả ã ạ a tiệng"
    );
}

#[test]
fn test_013_tone_clear_z_and_vni_0_on_checked_codas() {
    let mut et = telex();
    let mut ev = vni();
    assert_eq!(
        type_stream(&mut et, "tieengsz vieetjz dduwowcjz hoawcjz matsz"),
        "tiêng viêt đươc hoăc mat"
    );
    assert_eq!(
        type_stream(&mut ev, "tie6ng10 vie6t50 d9uo7c50 hoa20"),
        "tiêng viêt đươc hoa"
    );
}

#[test]
fn test_014_telex_double_tap_undo_all_triggers() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "aaa eee ooo ddd aww oww uww ww giww uoww ass aff arr axx ajj"),
        "aa ee oo dd aw ow uw w giw uow as af ar ax aj"
    );
}

#[test]
fn test_015_vni_double_tap_undo_all_triggers() {
    let mut e = vni();
    assert_eq!(
        type_stream(&mut e, "a66 e66 o66 a88 o77 u77 d99 a11 a22 a33 a44 a55 uo77 uu77"),
        "a6 e6 o6 a8 o7 u7 d9 a1 a2 a3 a4 a5 uo7 uu7"
    );
}

// ============================================================================
// GROUP 2 (016-030): Casing, SimpleTelex, QuickTelex, VNI, Brackets, Homographs
// ============================================================================

#[test]
fn test_016_title_case_vietnamese_names() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Tieengs Vieetj Ddaf Nawngx Ddaf Latj Nguyeenx Truwowngf Tooj Giwax Giwongf Quyeenf"),
        "Tiếng Việt Đà Nẵng Đà Lạt Nguyễn Trường Tộ Giữa Giường Quyền"
    );
}

#[test]
fn test_017_all_caps_vietnamese() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "TIEENGS VIEETJ DDUWOWCJ NGUWOWIF GIWX GIFN QUYEENF LOWIJ KHOONG DDUWOWCJ PHEPS"),
        "TIẾNG VIỆT ĐƯỢC NGƯỜI GIỮ GÌN QUYỀN LỢI KHÔNG ĐƯỢC PHÉP"
    );
}

#[test]
fn test_018_mixed_case_per_cell_preservation() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "tIEENGS dDUwOwCj hOAf"),
        "tIẾNG đƯỢC hOÀ"
    );
}

#[test]
fn test_019_simple_telex_keeps_standalone_w_literal() {
    let mut e = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut e, "w W ww wfh dduwowcj mowis nawngf"),
        "w W ww wfh được mới nằng"
    );
}

#[test]
fn test_020_quick_telex_all_seven_pairs_and_bare_gg() {
    let mut e = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        quick_telex: true,
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut e, "ccao gga kki nna ppa qqa tta gg"),
        "chao gia khi nga pha qua tha gg"
    );
}

#[test]
fn test_021_quick_telex_uppercase_initials() {
    let mut e = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        quick_telex: true,
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut e, "Ccao Gga Kki Nna Ppa Qqa Tta CCao"),
        "Chao Gia Khi Nga Pha Qua Tha CHao"
    );
}

#[test]
fn test_022_extended_telex_brackets_and_undo() {
    let mut e = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        bracket_shortcuts: true,
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut e, "ng[]if tr[]ngf dd[]cj {] [[ ]] {{ }}"),
        "người trường được Ươ [ ] { }"
    );
}

#[test]
fn test_023_brackets_disabled_keeps_code_brackets_literal() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "[array] {json} [0] [{key}]"),
        "[array] {json} [0] [{key}]"
    );
}

#[test]
fn test_024_vni_modern_and_classic_orthography() {
    let mut em = vni();
    let mut ec = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Classic,
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut em, "Tie6ng1 Vie6t5 d9uo7c5 nguo7i2 hoa2 thu7o7ng khuy3u"),
        "Tiếng Việt được người hoà thương khuỷu"
    );
    assert_eq!(
        type_stream(&mut ec, "hoa2 khoe3 thuy1 tuy2"),
        "hòa khỏe thúy tùy"
    );
}

#[test]
fn test_025_vni_free_order_tone_before_diacritic() {
    let mut e = vni();
    assert_eq!(
        type_stream(&mut e, "tieng16 duoc597 nguoi27 truong27"),
        "tiếng được người trường"
    );
}

#[test]
fn test_026_vni_digits_mixed_with_tech_and_numbers() {
    let mut e = vni();
    assert_eq!(
        type_stream(&mut e, "2026 v2 UTF-8 IPv4 HTTP/2 SHA-256 base64 0x1F 100% 192.168.1.1"),
        "2026 v2 UTF-8 IPv4 HTTP/2 SHA-256 base64 0x1F 100% 192.168.1.1"
    );
}

#[test]
fn test_027_vni_all_caps() {
    let mut e = vni();
    assert_eq!(
        type_stream(&mut e, "TIE6NG1 VIE6T5 D9UO7C5 NGUO7I2 QUYE6N2"),
        "TIẾNG VIỆT ĐƯỢC NGƯỜI QUYỀN"
    );
}

#[test]
fn test_028_uwo_alternate_horn_style() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "nguwowi dduwocj truwongf nuwocs buwocs cuwowif"),
        "ngươi được trường nước bước cười"
    );
}

#[test]
fn test_029_single_vowels_and_standalone_letters() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "a as af ar ax aj aw aa e ee i o oo ow u uw y dd"),
        "a á à ả ã ạ ă â e ê i o ô ơ u ư y đ"
    );
}

#[test]
fn test_030_fixed_vietnamese_homographs_with_english_dict_on() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "suees thus soar tongs towns"),
        "suế thú soả tóng tớn"
    );
}

// ============================================================================
// GROUP 3 (031-050): Special Characters, Punctuation, Math, Code, URLs, Paths
// ============================================================================

#[test]
fn test_031_sentence_punctuation_attached_to_vietnamese() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Xin chaof, banj khoer khoong? Toots! Quas tuyeetj: ddungs; thaatj."),
        "Xin chào, bạn khoẻ không? Tốt! Quá tuyệt: đúng; thật."
    );
}

#[test]
fn test_032_brackets_wrapping_vietnamese_phrases() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "(tieengs Vieetj), [quan trongj], {mawcj ddinjh}, <tieeu ddeef>"),
        "(tiếng Việt), [quan trọng], {mặc định}, <tiêu đề>"
    );
}

#[test]
fn test_033_quotes_and_backticks() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "\"Vieetj Nam\", 'ddoocj laapj', `tuwf khoas`"),
        "\"Việt Nam\", 'độc lập', `từ khoá`"
    );
}

#[test]
fn test_034_hyphenated_vietnamese_and_ranges() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Haf Nooij - TP.HCM, tieengs Vieetj-Anh, tuwf 1-10, booj-gox"),
        "Hà Nội - TP.HCM, tiếng Việt-Anh, từ 1-10, bộ-gõ"
    );
}

#[test]
fn test_035_vietnamese_slash_pairs_vs_posix_paths() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "cos/khoong ddungs/sai baatj/tawts /usr/local/bin/rust /etc/hosts"),
        "có/không đúng/sai bật/tắt /usr/local/bin/rust /etc/hosts"
    );
}

#[test]
fn test_036_currency_percent_and_numbers() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "100.000dd 50% $100 200.000 VNDD 1.500.000dd/thangs"),
        "100.000dd 50% $100 200.000 VNDD 1.500.000dd/thangs"
    );
}

#[test]
fn test_037_math_and_comparison_operators() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "a + b = c, x <= 10, y >= 20, a != b, 2 * 3 = 6, 10 / 2 = 5"),
        "a + b = c, x <= 10, y >= 20, a != b, 2 * 3 = 6, 10 / 2 = 5"
    );
}

#[test]
fn test_038_ellipsis_and_repeated_punctuation() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "ddowij chuts... thaatj sao?! quas ddax!!! khoong---bieets"),
        "đợi chút... thật sao?! quá đã!!! không---biết"
    );
}

#[test]
fn test_039_mentions_hashtags_vs_emails() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "@hungf @tuaans #tieengsVieetj hung@company.com admin@dev.io"),
        "@hùng @tuấn #tieengsVieetj hung@company.com admin@dev.io"
    );
}

#[test]
fn test_040_markdown_emphasis_symbols() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "*quan trongj* **in ddaamj** ~gachj~ foo_bar"),
        "*quan trọng* **in đậm** ~gạch~ foo_bar"
    );
}

#[test]
fn test_041_colons_and_semicolons_in_vietnamese_prose() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "toongr keets: raats toots; mootj; hai; ba."),
        "tổng kết: rất tốt; một; hai; ba."
    );
}

#[test]
fn test_042_numbers_with_units_and_versions() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "100ms 60fps 16GB 500MB 4K v2.0.1 32bit 64bit x86_64"),
        "100ms 60fps 16GB 500MB 4K v2.0.1 32bit 64bit x86_64"
    );
}

#[test]
fn test_043_hex_binary_octal_and_color_codes() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "0xDEAD_BEEF 0xFF00AA 0b1010_0101 0o755 #FF5733"),
        "0xDEAD_BEEF 0xFF00AA 0b1010_0101 0o755 #FF5733"
    );
}

#[test]
fn test_044_windows_paths_and_unc_shares() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, r"C:\Users\Admin\Documents D:\UltiKey\src\lib.rs \\server\share\folder"),
        r"C:\Users\Admin\Documents D:\UltiKey\src\lib.rs \\server\share\folder"
    );
}

#[test]
fn test_045_urls_with_queries_fragments_and_ports() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "https://example.com/search?q=test&lang=vi#top http://localhost:8080/api/v1/users"),
        "https://example.com/search?q=test&lang=vi#top http://localhost:8080/api/v1/users"
    );
}

#[test]
fn test_046_common_file_extensions() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "file.txt image.png archive.rar video.mp4 main.rs index.tsx style.css app.exe photo.gif"),
        "file.txt image.png archive.rar video.mp4 main.rs index.tsx style.css app.exe photo.gif"
    );
}

#[test]
fn test_047_complex_email_addresses() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "first.last+tag@sub.domain-name.co.uk dev_ops@company.org"),
        "first.last+tag@sub.domain-name.co.uk dev_ops@company.org"
    );
}

#[test]
fn test_048_json_and_yaml_snippets() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "{\"method\": \"Telex\", \"enabled\": true, \"count\": 10}"),
        "{\"method\": \"Telex\", \"enabled\": true, \"count\": 10}"
    );
}

#[test]
fn test_049_sql_and_regex_snippets() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "SELECT * FROM users WHERE status = 'active' ORDER BY id DESC;"),
        "SELECT * FROM users WHERE status = 'active' ORDER BY id DESC;"
    );
}

#[test]
fn test_050_shell_and_git_commands_with_vietnamese_message() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "git commit -m \"fix: suwar looix booj gox\" && cargo test --release"),
        "git commit -m \"fix: sửa lỗi bộ gõ\" && cargo test --release"
    );
}

// ============================================================================
// GROUP 4 (051-070): Bilingual Vietnamese-English Tech & Everyday Streams
// ============================================================================

#[test]
fn test_051_bilingual_rust_dev() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Hamf async fn trar veef Result<usize, Error> khi loop chayj xong."),
        "Hàm async fn trả về Result<usize, Error> khi loop chạy xong."
    );
}

#[test]
fn test_052_bilingual_frontend_web() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Caapj nhaatj React component, fix CSS flexbox vaf deploy leen Vercel."),
        "Cập nhật React component, fix CSS flexbox và deploy lên Vercel."
    );
}

#[test]
fn test_053_bilingual_devops_cloud() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Build Docker image, push leen registry rooif restart Kubernetes pod treen AWS."),
        "Build Docker image, push lên registry rồi restart Kubernetes pod trên AWS."
    );
}

#[test]
fn test_054_bilingual_git_workflow() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Taoj branch mowis, rebase main, resolve conflict rooif mowr Pull Request."),
        "Tạo branch mới, rebase main, resolve conflict rồi mở Pull Request."
    );
}

#[test]
fn test_055_bilingual_windows_system() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Caif ddatwj driver treen Windows 10, kieemr tra Task Manager vaf Registry."),
        "Cài đặt driver trên Windows 10, kiểm tra Task Manager và Registry."
    );
}

#[test]
fn test_056_bilingual_database() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Toois uwu query PostgreSQL, theem index cho bangr users vaf cache bawngf Redis."),
        "Tối ưu query PostgreSQL, thêm index cho bảng users và cache bằng Redis."
    );
}

#[test]
fn test_057_bilingual_security_reverse_engineering() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Phaan tichs binary PE bawngf Ghidra, hook API vaf dump offset tuwf memory."),
        "Phân tích binary PE bằng Ghidra, hook API và dump offset từ memory."
    );
}

#[test]
fn test_058_bilingual_gaming() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Chowi Valorant bij drop fps, ping cao quas neen phair ddooir server khacs."),
        "Chơi Valorant bị drop fps, ping cao quá nên phải đổi server khác."
    );
}

#[test]
fn test_059_bilingual_office_business() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Guwir baos caos deadline thuws Saus, ddinhs kemf file Excel vaf slide PowerPoint."),
        "Gửi báo cáo deadline thứ Sáu, đính kèm file Excel và slide PowerPoint."
    );
}

#[test]
fn test_060_bilingual_casual_chat() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Okie banj, toois nay ddi uoongs coffee rooif review project nhes!"),
        "Okie bạn, tối nay đi uống coffee rồi review project nhé!"
    );
}

#[test]
fn test_061_english_double_letter_telex_triggers() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "password message messenger buffer buffering error array sorry diff off pass bosses baffled daddy mossy offering carrying"),
        "password message messenger buffer buffering error array sorry diff off pass bosses baffled daddy mossy offering carrying"
    );
}

#[test]
fn test_062_english_es_ed_ing_suffixes() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "boxes tested looping fixed mixed saved pushed merged running working debugging testing"),
        "boxes tested looping fixed mixed saved pushed merged running working debugging testing"
    );
}

#[test]
fn test_063_english_s_plurals() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "tests posts rooms loops roots boots docs keeps windows servers files folders buffers"),
        "tests posts rooms loops roots boots docs keeps windows servers files folders buffers"
    );
}

#[test]
fn test_064_english_uppercase_acronyms() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "API URL HTTP HTTPS JSON HTML CSS SQL CPU GPU RAM SSD USB PDF PNG JPG SVG EXE DLL UTF ASCII TSF GUI CLI SSH TLS DNS TCP UDP"),
        "API URL HTTP HTTPS JSON HTML CSS SQL CPU GPU RAM SSD USB PDF PNG JPG SVG EXE DLL UTF ASCII TSF GUI CLI SSH TLS DNS TCP UDP"
    );
}

#[test]
fn test_065_programming_keywords_and_types() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "usize isize str struct enum impl trait pub fn let mut const static match loop while for return async await true false null void class import export"),
        "usize isize str struct enum impl trait pub fn let mut const static match loop while for return async await true false null void class import export"
    );
}

#[test]
fn test_066_identifier_naming_conventions() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "snake_case_var MAX_BUFFER_SIZE getUserById TypingEngine ultikey-core is_english_override"),
        "snake_case_var MAX_BUFFER_SIZE getUserById TypingEngine ultikey-core is_english_override"
    );
}

#[test]
fn test_067_bilingual_with_quotes_and_parens() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Hoom nay fix xong bug \"auto-restore\" (khoong cofn bieens usize thanhf usie nuwax)."),
        "Hôm nay fix xong bug \"auto-restore\" (không còn biến usize thành usie nữa)."
    );
}

#[test]
fn test_068_bilingual_with_inline_url_and_email() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "Xem docs taij https://docs.rs/tokio hoawcj guwir mail veef support@ultikey.dev nhes!"),
        "Xem docs tại https://docs.rs/tokio hoặc gửi mail về support@ultikey.dev nhé!"
    );
}

#[test]
fn test_069_bilingual_with_windows_path() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, r"Mowr file C:\ProgramData\UltiKey\config.json bawngf Notepad ddeer kieemr tra."),
        r"Mở file C:\ProgramData\UltiKey\config.json bằng Notepad để kiểm tra."
    );
}

#[test]
fn test_070_custom_ignore_words_whitelist() {
    let mut e = TypingEngine::new(EngineConfig {
        ignore_words: vec!["UltiKey".into(), "MyBrand".into(), "hoas".into()],
        ..Default::default()
    });
    assert_eq!(
        type_stream(&mut e, "UltiKey MyBrand hoas tieengs"),
        "UltiKey MyBrand hoas tiếng"
    );
}

// ============================================================================
// GROUP 5 (071-085): Explorer Folder Naming, Backspace, Esc, Re-hydration
// ============================================================================

#[test]
fn test_071_filename_mode_underscores_and_leading_underscore() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "_Taif lieeuj 01_Baos_caos_taif_chinhs Thuw_mucj_mowis_nhaats"),
        "_Tài liệu 01_Báo_cáo_tài_chính Thư_mục_mới_nhất"
    );
}

#[test]
fn test_072_filename_mode_digit_dot_and_digit_uppercase() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "01.Kees hoachj 1.2.Toongr howpj 2026Baos caos 01Duwj ans"),
        "01.Kế hoạch 1.2.Tổng hợp 2026Báo cáo 01Dự án"
    );
}

#[test]
fn test_073_filename_mode_digit_dot_extension_shield() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "01.rar 02.gif 1.tar 2.exe 3.iso"),
        "01.rar 02.gif 1.tar 2.exe 3.iso"
    );
}

#[test]
fn test_074_filename_mode_leading_at_pin_vs_email() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "@Taif lieeuj quan trongj"),
        "@Tài liệu quan trọng"
    );
    assert_eq!(
        type_stream(&mut e, "user@domain.com"),
        "user@domain.com"
    );
}

#[test]
fn test_075_filename_mode_brackets_and_dash_tags() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "[Quan trongj] Hoof sow (Banr nhaps) Kees hoachj - Q1 2026"),
        "[Quan trọng] Hồ sơ (Bản nháp) Kế hoạch - Q1 2026"
    );
}

#[test]
fn test_076_filename_mode_english_folders_still_restore() {
    let mut e = telex();
    e.set_filename_mode(true);
    assert_eq!(
        type_stream(&mut e, "01_Windows_Backup 02_Software_Tools My_Photos_2026"),
        "01_Windows_Backup 02_Software_Tools My_Photos_2026"
    );
}

#[test]
fn test_077_mid_syllable_backspace_coda_and_retype() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "dduwowcj\x08c nguwowif\x08i tieengs\x08\x08ng quyeenf\x08n giwongf\x08g"),
        "được người tiếng quyền giường"
    );
}

#[test]
fn test_078_backspace_tone_bearing_vowel_clears_tone() {
    let mut e = telex();
    assert_eq!(type_stream(&mut e, "hoaf\x08a"), "hoa");
    assert_eq!(type_stream(&mut e, "tas\x08a"), "ta");
}

#[test]
fn test_079_backspace_across_undo_boundary_unlocks_telex() {
    let mut e = telex();
    assert_eq!(type_stream(&mut e, "ass\x08s"), "á");
    assert_eq!(type_stream(&mut e, "aaa\x08a"), "â");
}

#[test]
fn test_080_backspace_to_empty_fully_resets_state() {
    let mut e = telex();
    assert_eq!(
        type_stream(&mut e, "tieengs\x08\x08\x08\x08\x08hoaf"),
        "hoà"
    );
}

#[test]
fn test_081_esc_restore_raw_transformed_vs_plain() {
    let mut e = telex();
    for ch in "vieetj".chars() {
        e.push_char(ch);
    }
    assert_eq!(e.current_text(), "việt");
    assert_eq!(e.restore_raw().as_deref(), Some("vieetj"));

    e.reset_all();
    for ch in "abc".chars() {
        e.push_char(ch);
    }
    assert_eq!(e.restore_raw(), None);
}

#[test]
fn test_082_rehydrate_telex_committed_words() {
    let mut e = telex();
    assert_eq!(e.hydrate_and_push("hoa", 'f').unwrap().text, "hoà");
    assert_eq!(e.hydrate_and_push("duoc", 'w').unwrap().text, "dươc");
    assert_eq!(e.hydrate_and_push("mà", 's').unwrap().text, "má");
    assert_eq!(e.hydrate_and_push("mà", 'z').unwrap().text, "ma");
    assert_eq!(e.hydrate_and_push("sang", 's').unwrap().text, "sáng");
    assert_eq!(e.hydrate_and_push("ten", 'e').unwrap().text, "tên");
}

#[test]
fn test_083_rehydrate_vni_committed_words() {
    let mut e = vni();
    assert_eq!(e.hydrate_and_push("hoa", '2').unwrap().text, "hoà");
    assert_eq!(e.hydrate_and_push("duoc", '7').unwrap().text, "dươc");
    assert_eq!(e.hydrate_and_push("tieng", '6').unwrap().text, "tiêng");
    assert_eq!(e.hydrate_and_push("mà", '0').unwrap().text, "ma");
}

#[test]
fn test_084_rehydrate_guards_english_plurals() {
    let mut e = telex();
    assert!(e.hydrate_and_push("test", 's').is_none());
    assert!(e.hydrate_and_push("loop", 's').is_none());
    assert!(e.hydrate_and_push("room", 's').is_none());
    assert!(e.hydrate_and_push("window", 's').is_none());
}

#[test]
fn test_085_rehydrate_preserves_raw_for_double_tap_undo() {
    let mut e = telex();
    assert_eq!(e.hydrate_and_push("hoa", 'f').unwrap().text, "hoà");
    assert_eq!(e.push_char('f').text, "hoaf");
    assert_eq!(e.commit(), "hoaf");
}

// ============================================================================
// GROUP 6 (086-100): Macros, Config, Smart App, Converters & End-to-End
// ============================================================================

#[test]
fn test_086_macro_case_templates() {
    let mut cfg = AppConfig::default();
    cfg.macros.insert(";vn".into(), "việt nam".into());
    assert_eq!(cfg.expand_macro(";vn").as_deref(), Some("việt nam"));
    assert_eq!(cfg.expand_macro(";VN").as_deref(), Some("VIỆT NAM"));
    assert_eq!(cfg.expand_macro(";Vn").as_deref(), Some("Việt nam"));
}

#[test]
fn test_087_macro_dynamic_placeholders() {
    let mut cfg = AppConfig::default();
    cfg.macros.insert(";c".into(), "Clip: {clip}".into());
    cfg.macros.insert(";d".into(), "{iso_date}".into());
    let ctx = MacroContext {
        clipboard: Some("Xin chào"),
    };
    assert_eq!(
        cfg.expand_macro_with_context(";c", &ctx).as_deref(),
        Some("Clip: Xin chào")
    );
    let iso = cfg.expand_macro_with_context(";d", &MacroContext::default()).unwrap();
    assert_eq!(iso.len(), 10);
    assert_eq!(&iso[4..5], "-");
}

#[test]
fn test_088_macro_cursor_unicode_step_count() {
    assert_eq!(split_macro_cursor("<div>{cursor}</div>"), ("<div></div>".into(), 6));
    assert_eq!(split_macro_cursor("«{cursor}»"), ("«»".into(), 1));
    assert_eq!(
        split_macro_cursor("Tiếng {cursor} Việt"),
        ("Tiếng  Việt".into(), 5)
    );
}

#[test]
fn test_089_macro_multiline_vs_escaped_backslash_n() {
    let mut cfg = AppConfig::default();
    cfg.macros.insert(";real".into(), "A\\nB".into());
    cfg.macros.insert(";lit".into(), "A\\\\nB".into());
    assert!(cfg.macro_is_multiline(";real"));
    assert!(!cfg.macro_is_multiline(";lit"));
}

#[test]
fn test_090_unikey_macro_import_export_preserves_urls() {
    let mut cfg = AppConfig::default();
    cfg.macros.clear();
    let sample = ";gh:https://github.com/ultikey\n#vn:Việt Nam\n";
    assert_eq!(cfg.import_unikey_macro_text(sample), 2);
    assert_eq!(cfg.macros.get(";gh").map(String::as_str), Some("https://github.com/ultikey"));
    assert_eq!(cfg.macros.get("#vn").map(String::as_str), Some("Việt Nam"));
    let exported = cfg.export_unikey_macro_text();
    let mut cfg2 = AppConfig::default();
    cfg2.macros.clear();
    assert_eq!(cfg2.import_unikey_macro_text(&exported), 2);
    assert_eq!(cfg2.macros, cfg.macros);
}

#[test]
fn test_091_app_toggle_hotkey_all_variants_serde_roundtrip() {
    for (hk, lbl) in [
        (AppToggleHotkey::WinSpace, "Win + Space"),
        (AppToggleHotkey::AltZ, "Alt + Z"),
        (AppToggleHotkey::CtrlAltZ, "Ctrl + Alt + Z"),
        (AppToggleHotkey::CtrlShiftZ, "Ctrl + Shift + Z"),
        (AppToggleHotkey::Disabled, "Tắt"),
    ] {
        assert_eq!(hk.label(), lbl);
        let json = serde_json::to_string(&hk).unwrap();
        let back: AppToggleHotkey = serde_json::from_str(&json).unwrap();
        assert_eq!(back, hk);
    }
}

#[test]
fn test_092_smart_app_switch_case_insensitive() {
    let cfg = AppConfig::default();
    assert!(!cfg.to_engine_config(Some("Code.exe")).enabled);
    assert!(!cfg.to_engine_config(Some("POWERSHELL.EXE")).enabled);
    assert!(!cfg.to_engine_config(Some("windowsterminal.exe")).enabled);
    assert!(cfg.to_engine_config(Some("notepad.exe")).enabled);
    assert!(cfg.to_engine_config(Some("explorer.exe")).enabled);
}

#[test]
fn test_093_per_app_method_override() {
    let mut cfg = AppConfig {
        method: InputMethod::Telex,
        ..Default::default()
    };
    cfg.app_methods.insert("notepad.exe".into(), InputMethod::Vni);
    cfg.app_methods.insert("winword.exe".into(), InputMethod::SimpleTelex);
    assert_eq!(cfg.to_engine_config(Some("Notepad.EXE")).method, InputMethod::Vni);
    assert_eq!(cfg.to_engine_config(Some("winword.exe")).method, InputMethod::SimpleTelex);
    assert_eq!(cfg.to_engine_config(Some("chrome.exe")).method, InputMethod::Telex);
}

#[test]
fn test_094_converter_nfd_to_nfc_vietnamese() {
    let nfd = "Tie\u{0302}\u{0301}ng Vie\u{0323}\u{0302}t d\u{0302}e\u{0323}p — Ngu\u{031b}o\u{031b}\u{0300}i Vie\u{0323}\u{0302}t";
    let nfc = nfd_to_nfc(nfd);
    assert!(nfc.contains("Tiếng Việt"));
    assert!(nfc.contains("Người Việt"));
}

#[test]
fn test_095_converter_tcvn3_roundtrip() {
    let sample = "tiếng việt được người giữ gìn bản sắc dân tộc";
    let tcvn = unicode_to_tcvn3(sample);
    assert_ne!(tcvn, sample);
    assert_eq!(tcvn3_to_unicode(&tcvn), sample);
}

#[test]
fn test_096_converter_vni_windows_roundtrip() {
    let sample = "Tiếng Việt Được Người Giữ Gìn Bản Sắc Dân Tộc";
    let vni_s = unicode_to_vni_windows(sample);
    assert_ne!(vni_s, sample);
    assert_eq!(vni_windows_to_unicode(&vni_s), sample);
}

#[test]
fn test_097_converter_viqr_strip_title_and_invert_case() {
    assert_eq!(viqr_to_unicode("Tie^'ng Vie^.t DDo^'c La^.p"), "Tiếng Việt Đốc Lập");
    assert_eq!(strip_vietnamese_diacritics("Tiếng Việt Đẹp"), "Tieng Viet Dep");
    assert_eq!(to_title_case("tiếng việt đẹp"), "Tiếng Việt Đẹp");
    assert_eq!(invert_case("tIẾNG vIỆT"), "Tiếng Việt");
}

#[test]
fn test_098_converter_rtf_preserves_markup_and_converts_legacy() {
    let vni_word = unicode_to_vni_windows("Tiếng Việt");
    let rtf = format!(r"{{\rtf1\ansi {{\fonttbl{{\f0 VNI-Times;}}}} \f0 {vni_word}\par}}");
    let (enc, converted) = convert_rtf_to_unicode(&rtf);
    assert_eq!(enc, ultikey_core::converter::LegacyEncoding::VniWindows);
    assert!(converted.contains(r"\rtf1"));
    assert!(converted.contains(r"\par"));
    assert!(converted.contains("Times New Roman"));
}

#[test]
fn test_099_disabled_engine_and_auto_restore_off() {
    let mut off = TypingEngine::new(EngineConfig {
        enabled: false,
        ..Default::default()
    });
    assert_eq!(type_stream(&mut off, "Tieengs Vieetj dduwowcj"), "Tieengs Vieetj dduwowcj");

    let mut no_restore = TypingEngine::new(EngineConfig {
        auto_restore_english: false,
        english_dict_override: false,
        ..Default::default()
    });
    assert_eq!(type_stream(&mut no_restore, "tieengs telex"), "tiếng tễl");
}

#[test]
fn test_100_end_to_end_long_bilingual_special_stream() {
    let mut e = telex();
    let input = concat!(
        "Hoom nay (26/12/2026), team dev ddax refactor UltiKey sang core hook ddoocj laapj ",
        "khoong caanf Windows TSF: test treen Notepad + Explorer (01_Duwj_ans), ",
        "suwar 100% looix giwx/giwax/suees/ngoefo ngoafo/vieetjz, ",
        "baor veej usize, loop, password, foo_bar, 0xDEAD_BEEF, ",
        "C:\\ProgramData\\UltiKey\\config.json, https://github.com/ultikey ",
        "vaf mail dev@ultikey.dev — QUAS TUYEETJ VOWIF! dduwowcj\x08c."
    );
    let expected = concat!(
        "Hôm nay (26/12/2026), team dev đã refactor UltiKey sang core hook độc lập ",
        "không cần Windows TSF: test trên Notepad + Explorer (01_Duwj_ans), ",
        "sửa 100% lỗi giữ/giữa/suế/ngoèo ngoào/viêt, ",
        "bảo vệ usize, loop, password, foo_bar, 0xDEAD_BEEF, ",
        "C:\\ProgramData\\UltiKey\\config.json, https://github.com/ultikey ",
        "và mail dev@ultikey.dev — QUÁ TUYỆT VỜI! được."
    );
    assert_eq!(type_stream(&mut e, input), expected);
}
