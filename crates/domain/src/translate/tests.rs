use super::*;

#[test]
fn detect_separates_arabic_and_latin() {
    assert_eq!(detect("مرحبا بالعالم").map(|l| l.code), Some("ar"));
    assert_eq!(detect("Hello world").map(|l| l.code), Some("en"));
    assert_eq!(detect("مرحبا hello").map(|l| l.code), Some("ar"));
    assert_eq!(detect("hello مرحبا مرحبا").map(|l| l.code), Some("ar"));
    assert_eq!(detect("hello world مرحبا").map(|l| l.code), Some("en"));
    assert_eq!(detect("hi مرحبا").map(|l| l.code), Some("ar"));
    assert_eq!(detect("café naïve").map(|l| l.code), Some("en"));
    assert_eq!(detect("Bonjour le monde").map(|l| l.code), Some("fr"));
    assert_eq!(detect("Hola mundo, gracias").map(|l| l.code), Some("es"));
    assert_eq!(
        detect("Guten Morgen, wie geht es Ihnen?").map(|l| l.code),
        Some("de")
    );
    assert_eq!(detect("Olá, tudo bem?").map(|l| l.code), Some("pt"));
    assert_eq!(detect("Merhaba dünya").map(|l| l.code), Some("tr"));
    assert_eq!(detect("Xin chào thế giới").map(|l| l.code), Some("vi"));
    assert_eq!(detect("繁體中文").map(|l| l.code), Some("zh-tw"));
    assert_eq!(detect("这是键盘设置").map(|l| l.code), Some("zh"));
}

#[test]
fn detect_recognizes_world_scripts_and_ignores_non_letters() {
    assert_eq!(detect("Привет мир").map(|l| l.code), Some("ru"));
    assert_eq!(detect("Привіт світ").map(|l| l.code), Some("uk"));
    assert_eq!(detect("Γεια σου").map(|l| l.code), Some("el"));
    assert_eq!(detect("שלום עולם").map(|l| l.code), Some("he"));
    assert_eq!(detect("नमस्ते दुनिया").map(|l| l.code), Some("hi"));
    assert_eq!(detect("こんにちは世界").map(|l| l.code), Some("ja"));
    assert_eq!(detect("你好世界").map(|l| l.code), Some("zh"));
    assert_eq!(detect("안녕하세요").map(|l| l.code), Some("ko"));
    assert_eq!(detect("สวัสดีชาวโลก").map(|l| l.code), Some("th"));
    assert_eq!(detect("سلام دنیا").map(|l| l.code), Some("fa"));
    assert_eq!(detect("ہیلو دنیا").map(|l| l.code), Some("ur"));
    assert_eq!(detect("ښه ورځ").map(|l| l.code), Some("ps"));
    assert_eq!(detect("12345 !!!"), None);
    assert_eq!(detect("😀😀"), None);
    assert_eq!(detect(""), None);
}

#[test]
fn language_lookup_is_case_insensitive_and_rejects_unknown() {
    assert_eq!(language("ar").map(|l| l.name_en), Some("Arabic"));
    assert_eq!(language("EN").map(|l| l.name_ar), Some("الإنجليزية"));
    assert_eq!(language("  Fr ").map(|l| l.code), Some("fr"));
    assert_eq!(language("xx"), None);
    assert_eq!(language(""), None);
}

#[test]
fn clean_input_and_output_use_latin_digits_only() {
    assert_eq!(clean_input("  الساعة ١٢:٣٠ و ۴۵ "), "الساعة 12:30 و 45");
    assert_eq!(
        clean_output("العدد ٠١٢٣٤٥٦٧٨٩ و ۰۱۲", 100),
        "العدد 0123456789 و 012"
    );
    assert!(!crate::digits::has_forbidden_digit(&clean_input("٠٩")));
}

#[test]
fn clean_input_normalizes_controls() {
    assert_eq!(clean_input("  a\r\nb\tc\u{0007}  "), "a\nb c");
    assert_eq!(clean_input("\t\n"), "");
    assert_eq!(clean_input("مرحبا"), "مرحبا");
}

#[test]
fn clean_output_turns_newlines_into_spaces_and_truncates() {
    assert_eq!(
        clean_output("  line1\nline2\r\nline3  ", 100),
        "line1 line2 line3"
    );
    assert_eq!(clean_output("a\u{0007}b\tc", 100), "ab c");
    assert_eq!(clean_output("abcdef", 4), "abcd");
    assert_eq!(clean_output("abc   ", 10), "abc");
    assert_eq!(clean_output("\n\n", 10), "");
}

#[test]
fn split_chunks_respects_byte_limits_and_char_boundaries() {
    let text = "مرحبا بالعالم هذا نص طويل للاختبار ".repeat(4);
    let chunks = split_chunks(&text, 40);
    assert!(chunks.len() > 1);
    for chunk in &chunks {
        assert!(chunk.len() <= 40, "chunk too large: {} bytes", chunk.len());
        assert_eq!(
            chunk.len(),
            chunk.chars().map(char::len_utf8).sum::<usize>()
        );
        assert_eq!(chunk.trim(), *chunk);
    }
    let strip = |value: &str| {
        value
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };
    assert_eq!(strip(&chunks.concat()), strip(&text));
}

#[test]
fn split_chunks_prefers_whole_words() {
    let chunks = split_chunks("hello world foo", 11);
    assert_eq!(chunks, vec!["hello", "world foo"]);
    let chunks = split_chunks("one two three four", 12);
    for chunk in &chunks {
        assert!(chunk.len() <= 12);
    }
    assert_eq!(chunks.join(" "), "one two three four");
}

#[test]
fn split_chunks_cuts_long_words_and_handles_tiny_limits() {
    assert_eq!(split_chunks("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
    let chunks = split_chunks("مرحبا", 1);
    assert_eq!(chunks, vec!["م", "ر", "ح", "ب", "ا"]);
    assert!(split_chunks("   ", 10).is_empty());
    assert!(split_chunks("abc", 0).is_empty());
}

#[test]
fn swap_direction_uses_detected_text_for_auto_source() {
    let plan = swap_direction("auto", "fr", "hello").expect("swap");
    assert_eq!(plan.source, "fr");
    assert_eq!(plan.target, "en");
    let plan = swap_direction("auto", "en", "مرحبا").expect("swap");
    assert_eq!(plan.source, "en");
    assert_eq!(plan.target, "ar");
}

#[test]
fn swap_direction_prefers_explicit_source_and_reports_failures() {
    let plan = swap_direction("en", "fr", "مرحبا").expect("swap");
    assert_eq!(plan.source, "fr");
    assert_eq!(plan.target, "en");
    assert_eq!(
        swap_direction("auto", "fr", "").unwrap_err().reason(),
        "source unknown"
    );
    assert_eq!(
        swap_direction("auto", "fr", "123").unwrap_err().reason(),
        "source unknown"
    );
    assert_eq!(
        swap_direction("auto", "en", "hello").unwrap_err(),
        SwapError::SameLanguage
    );
    assert_eq!(
        swap_direction("fr", "fr", "hello").unwrap_err().reason(),
        "same language"
    );
    assert_eq!(
        swap_direction("en", "xx", "hello").unwrap_err(),
        SwapError::UnsupportedTarget
    );
}

#[test]
fn error_messages_name_the_cause() {
    let consent = TranslateError::Consent {
        provider: "mymemory".into(),
    };
    assert!(consent.to_string().contains("mymemory"));
    assert!(consent.to_string().contains("--allow-network"));
    let http = TranslateError::Http {
        status: 429,
        message: "quota".into(),
    };
    assert!(http.to_string().contains("429"));
    assert!(http.to_string().contains("quota"));
    assert!(
        TranslateError::UnknownLanguage("xx".into())
            .to_string()
            .contains("xx")
    );
}
