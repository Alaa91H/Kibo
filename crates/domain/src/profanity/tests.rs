use super::*;
use crate::worddata::{arabic_words, english_words};

#[test]
fn blocks_english_and_arabic_variants() {
    for word in [
        "fuck",
        "FUCK",
        "fuckhead",
        "fuckheads",
        "fucking",
        "Fucker",
        "motherfucker",
        "shit",
        "shitty",
        "shitting",
        "bitch",
        "bitches",
        "asshole",
        "assholes",
        "cunt",
        "whore",
        "whores",
        "bastard",
        "porn",
        "pussy",
        "pussies",
        "slut",
        "dickhead",
        "shithead",
        "bullshitter",
        "fuckش",
        "شرموطa",
    ] {
        assert!(is_blocked(word), "{word}");
    }
    for word in [
        "شرموطة",
        "شرموط",
        "شراميط",
        "عرص",
        "قحبة",
        "قحبه",
        "قَحْبَة",
        "قحبات",
        "عاهرة",
        "زانية",
        "خراء",
        "طيز",
        "نيك",
    ] {
        assert!(is_blocked(word), "{word}");
    }
}

#[test]
fn ordinary_words_stay_allowed() {
    for word in [
        "class",
        "assassin",
        "hello",
        "the",
        "dictionary",
        "kitchen",
        "pissar",
        "pissarro",
        "puss",
        "slumber",
        "dicker",
    ] {
        assert!(!is_blocked(word), "{word}");
    }
    for word in [
        "كتاب",
        "زبون",
        "مرحبا",
        "جملة",
        "ديك",
        "دولة",
        "شركة",
        "علي",
        "خارج",
    ] {
        assert!(!is_blocked(word), "{word}");
    }
}

#[test]
fn built_in_lists_pass_the_filter() {
    for word in english_words().iter().chain(arabic_words().iter()) {
        assert!(!is_blocked(word), "built-in word filtered: {word}");
    }
}
