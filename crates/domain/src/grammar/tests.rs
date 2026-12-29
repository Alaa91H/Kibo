use super::*;

#[test]
fn every_grammar_entry_is_reachable_and_changes_the_text() {
    for (found, suggestion) in GRAMMAR_HINTS {
        assert_ne!(found, suggestion, "entry {found} must change the text");
        let hint = if found.contains(' ') {
            let tail = format!("I said {found}");
            hint_for(&tail)
        } else {
            hint_for(&format!("{found} "))
        };
        let hint = hint.unwrap_or_else(|| panic!("no hint for {found}"));
        assert_eq!(hint.found, *found);
        assert_eq!(hint.suggestion, *suggestion);
        let expected = if found.contains(' ') {
            HintKind::Grammar
        } else {
            HintKind::Spelling
        };
        assert_eq!(hint.kind, expected);
    }
}

#[test]
fn word_hints_ignore_case_and_blocks_of_unknown_words() {
    let hint = word_hint("Recieve").expect("recieve");
    assert_eq!(hint.found, "recieve");
    assert_eq!(hint.suggestion, "receive");
    assert_eq!(hint.kind, HintKind::Spelling);
    assert!(word_hint("DOESNT").is_some());
    assert!(word_hint("receive").is_none());
    assert!(word_hint("definitely").is_none());
    assert!(word_hint("could").is_none());
    assert!(word_hint("").is_none());
    assert!(hint_for("hello world").is_none());
    assert!(hint_for("   ").is_none());
}

#[test]
fn phrase_hints_match_only_whole_phrases_at_the_end() {
    let hint = phrase_hint("I could of").expect("could of");
    assert_eq!(hint.suggestion, "could have");
    assert_eq!(hint.kind, HintKind::Grammar);
    assert!(phrase_hint("could of course").is_none());
    assert!(hint_for("we should of ").is_some());
    assert!(hint_for("scould of").is_none());
    assert!(hint_for("I could of course").is_none());
    assert_eq!(
        hint_for("He said: could of").map(|h| h.suggestion),
        Some("could have")
    );
}

#[test]
fn arabic_entries_match_folded_spellings() {
    let hint = hint_for("ان شاء الله").expect("arabic phrase");
    assert_eq!(hint.suggestion, "إن شاء الله");
    let hint = hint_for("هَاذا").expect("folded word with harakat");
    assert_eq!(hint.found, "هاذا");
    assert_eq!(hint.suggestion, "هذا");
    assert!(word_hint("انشاء الله").is_none());
    let hint = word_hint("هاذا").expect("folded Arabic spelling");
    assert_eq!(hint.suggestion, "هذا");
}

#[test]
fn tashkeel_is_offered_once_and_only_for_curated_words() {
    for (plain, diacritized) in TASHKEEL_HINTS {
        assert!(has_tashkeel(diacritized), "{diacritized} needs diacritics");
        assert!(!has_tashkeel(plain), "{plain} must be plain");
        assert_eq!(tashkeel_for(plain), Some(*diacritized));
        assert_eq!(tashkeel_for(diacritized), None);
    }
    let hint = tashkeel_for("كلمه").expect("folded teh marbuta");
    assert_eq!(hint, "كَلِمَة");
    let hint = hint_for("هذه كلمة").expect("last word");
    assert_eq!(hint.kind, HintKind::Tashkeel);
    assert_eq!(hint.suggestion, "كَلِمَة");
    assert!(tashkeel_for("غيرموجود").is_none());
    assert!(tashkeel_for("hello").is_none());
    assert!(!has_tashkeel("كلمة"));
}

#[test]
fn case_is_kept_for_latin_suggestions() {
    assert_eq!(apply_hint_case("Recieve", "receive"), "Receive");
    assert_eq!(apply_hint_case("RECIEVE", "receive"), "RECEIVE");
    assert_eq!(apply_hint_case("recieve", "receive"), "receive");
    assert_eq!(apply_hint_case("IM", "I'm"), "I'M");
    assert_eq!(apply_hint_case("Im", "I'm"), "I'm");
    assert_eq!(apply_hint_case("لاكن", "لكن"), "لكن");
    assert_eq!(apply_hint_case("123", "a lot"), "a lot");
}

#[test]
fn tail_window_keeps_the_end_of_long_text() {
    let long = format!("{}could of", "x ".repeat(200));
    let hint = hint_for(&long).expect("phrase at the end");
    assert_eq!(hint.suggestion, "could have");
    let window = tail_window("abcdef");
    assert_eq!(window, "abcdef");
    let long = "a".repeat(MAX_TAIL_CHARS + 10);
    assert_eq!(tail_window(&long).chars().count(), MAX_TAIL_CHARS);
}

#[test]
fn hint_kind_labels_are_stable() {
    assert_eq!(HintKind::Spelling.label(), "spelling");
    assert_eq!(HintKind::Grammar.label(), "grammar");
    assert_eq!(HintKind::Tashkeel.label(), "tashkeel");
}
