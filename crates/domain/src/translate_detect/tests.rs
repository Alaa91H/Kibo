use super::*;

#[test]
fn latin_hints_recognize_major_languages() {
    let table = latin_words();
    assert_eq!(table.len(), 35);
    for (index, (code, words)) in table.iter().enumerate() {
        assert!(!words.is_empty(), "{code} has no words");
        assert!(
            table[..index].iter().all(|(earlier, _)| earlier != code),
            "duplicate code {code}"
        );
    }
    assert_eq!(detect_latin("Bonjour le monde"), "fr");
    assert_eq!(detect_latin("Hola mundo, gracias"), "es");
    assert_eq!(detect_latin("Olá, tudo bem?"), "pt");
    assert_eq!(detect_latin("Guten Morgen, wie geht es Ihnen?"), "de");
    assert_eq!(detect_latin("Ciao come stai"), "it");
    assert_eq!(detect_latin("Hallo wereld hoe gaat het"), "nl");
    assert_eq!(detect_latin("Merhaba dünya"), "tr");
    assert_eq!(detect_latin("Halo dunia apa kabar"), "id");
    assert_eq!(detect_latin("Xin chào thế giới"), "vi");
    assert_eq!(detect_latin("Dzień dobry, dziękuję"), "pl");
    assert_eq!(detect_latin("Hej världen tack"), "sv");
    assert_eq!(detect_latin("Hei verden takk"), "no");
    assert_eq!(detect_latin("Tere maailm aitäh"), "et");
    assert_eq!(detect_latin("Sveiki pasaule paldies"), "lv");
    assert_eq!(detect_latin("Labas pasauli ačiū"), "lt");
    assert_eq!(detect_latin("¿Cómo estás?"), "es");
    assert_eq!(detect_latin("Hello world"), "en");
    assert_eq!(detect_latin("café naïve"), "en");
    assert_eq!(detect_latin("12345"), "en");
    assert_eq!(detect_latin("a"), "en");
    assert_eq!(detect_latin("no"), "en");
    assert_eq!(detect_latin("is"), "en");
    assert_eq!(detect_latin("die"), "en");
    assert_eq!(detect_latin("the"), "en");
    assert_eq!(detect_latin("bonjour"), "fr");
    assert_eq!(detect_latin("Die Katze ist da"), "de");
}

#[test]
fn han_hints_separate_simplified_and_traditional() {
    assert_eq!(detect_han("你好世界"), "zh");
    assert_eq!(detect_han("简体中文"), "zh");
    assert_eq!(detect_han("这是键盘设置"), "zh");
    assert_eq!(detect_han("繁體中文"), "zh-tw");
    assert_eq!(detect_han("這是鍵盤設定"), "zh-tw");
    assert_eq!(detect_han("中文（繁體）"), "zh-tw");
}
