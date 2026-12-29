// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Deterministic property tests for the core rules (quality item Q3):
//! Latin digits, input/output cleaning, chunking and word tracking.
//!
//! The generator is a small fixed-seed linear congruential generator, so a
//! failure always reproduces with the same inputs and no extra dependency is
//! needed.

use crate::digits::{has_forbidden_digit, latin_digits};
use crate::translate::{clean_input, clean_output, split_chunks};
use crate::typing::TypingAid;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        // Numerical Recipes LCG constants.
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() >> 33) as usize % bound.max(1)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const ITERATIONS: usize = 300;

#[test]
fn latin_digits_is_idempotent_and_never_leaves_forbidden_digits() {
    let alphabet: Vec<char> = "0123456789٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹abcXYZ .,-_/"
        .chars()
        .collect();
    let mut rng = Rng::new(0x51A7_0001);
    for _ in 0..ITERATIONS {
        let len = rng.below(24);
        let text: String = (0..len).map(|_| *rng.pick(&alphabet)).collect();
        let once = latin_digits(&text);
        let twice = latin_digits(&once);
        assert_eq!(once, twice, "not idempotent for {text:?}");
        assert!(!has_forbidden_digit(&once), "forbidden digit in {once:?}");
        assert_eq!(once.chars().count(), text.chars().count());
        for (before, after) in text.chars().zip(once.chars()) {
            if crate::digits::is_forbidden_digit(before) {
                let latin = latin_digits(&before.to_string());
                assert_eq!(after.to_string(), latin);
            } else {
                assert_eq!(before, after);
            }
        }
    }
}

#[test]
fn latin_digits_maps_each_arabic_digit_by_its_value() {
    let pairs = [
        ('٠', '0'),
        ('١', '1'),
        ('٢', '2'),
        ('٣', '3'),
        ('٤', '4'),
        ('٥', '5'),
        ('٦', '6'),
        ('٧', '7'),
        ('٨', '8'),
        ('٩', '9'),
        ('۰', '0'),
        ('۱', '1'),
        ('۲', '2'),
        ('۳', '3'),
        ('۴', '4'),
        ('۵', '5'),
        ('۶', '6'),
        ('۷', '7'),
        ('۸', '8'),
        ('۹', '9'),
    ];
    for (from, to) in pairs {
        let text = format!("سعر {from} ريال");
        assert_eq!(latin_digits(&text), format!("سعر {to} ريال"));
    }
}

#[test]
fn clean_input_and_output_keep_their_invariants() {
    let alphabet: Vec<char> = "abc مرحبا\t\r\n\u{0007}\u{200f}٠١٢٣ !؟.,".chars().collect();
    let mut rng = Rng::new(0x51A7_0002);
    for _ in 0..ITERATIONS {
        let len = rng.below(40);
        let text: String = (0..len).map(|_| *rng.pick(&alphabet)).collect();
        let cleaned = clean_input(&text);
        assert_eq!(cleaned, cleaned.trim(), "clean_input not trimmed");
        assert_eq!(clean_input(&cleaned), cleaned, "clean_input not idempotent");
        assert!(!cleaned.contains('\r') && !cleaned.contains('\t'));
        assert!(!cleaned.chars().any(|c| c.is_control() && c != '\n'));
        assert!(!has_forbidden_digit(&cleaned));

        let max = rng.below(20);
        let output = clean_output(&text, max);
        assert!(
            output.chars().count() <= max,
            "clean_output over limit: {output:?}"
        );
        assert!(!output.contains("  "), "double space in {output:?}");
        assert_eq!(output, output.trim(), "clean_output not trimmed");
        assert!(
            !output.chars().any(|c| c.is_control()),
            "control in {output:?}"
        );
        assert!(!has_forbidden_digit(&output));
        if max == 0 {
            assert!(output.is_empty());
        }
    }
}

#[test]
fn split_chunks_never_splits_characters_or_drops_content() {
    let words = [
        "hello",
        "world",
        "مرحبا",
        "بالعالم",
        "a",
        "مرحبا\nبالعالم",
        "x",
    ];
    let mut rng = Rng::new(0x51A7_0003);
    for _ in 0..ITERATIONS {
        let count = rng.below(12);
        let parts: Vec<&str> = (0..count).map(|_| *rng.pick(&words)).collect();
        let text = parts.join(" ");
        let max = 1 + rng.below(24);
        let chunks = split_chunks(&text, max);
        assert!(chunks.iter().all(|c| !c.is_empty()), "{chunks:?}");
        for chunk in &chunks {
            let first_char_len = chunk.chars().next().map_or(1, char::len_utf8);
            assert!(
                chunk.len() <= max.max(first_char_len),
                "chunk {chunk:?} exceeds {max} bytes"
            );
            assert_eq!(*chunk, chunk.trim(), "chunk not trimmed");
        }
        assert_eq!(split_chunks(&text, 0).len(), 0);
        if !text.is_empty() && text.len() <= max {
            assert_eq!(chunks, vec![text.as_str()]);
        }
        // Non-whitespace characters are preserved in order.
        let strip = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
        let joined: String = chunks.iter().map(|c| strip(c)).collect();
        assert_eq!(joined, strip(&text), "content lost for max={max}");
    }
}

#[test]
fn word_tracking_roundtrips_text_and_backspace() {
    let alphabet: Vec<char> = "abcXYZمرحبا 01.!?؟-_".chars().collect();
    let mut rng = Rng::new(0x51A7_0004);
    for _ in 0..ITERATIONS {
        let mut aid = TypingAid::new();
        let len = rng.below(16);
        let text: String = (0..len).map(|_| *rng.pick(&alphabet)).collect();
        aid.on_text(&text);
        // After typing the same number of backspaces the tracker is back at
        // the initial state.
        for _ in 0..text.chars().count() {
            aid.on_backspace();
        }
        assert!(!aid.trailing_space(), "text {text:?}");
        assert!(aid.sentence_start(), "text {text:?}");
        assert!(!aid.auto_space(), "text {text:?}");
    }
}

#[test]
fn word_tracking_flags_sentence_starts_and_spaces() {
    let letters: Vec<char> = "abcXYZمرحبت".chars().collect();
    let mut rng = Rng::new(0x51A7_0005);
    for _ in 0..ITERATIONS {
        let len = 1 + rng.below(10);
        let word: String = (0..len).map(|_| *rng.pick(&letters)).collect();
        let mut aid = TypingAid::new();
        assert!(aid.sentence_start());
        aid.on_text(&word);
        assert!(!aid.sentence_start(), "word {word:?}");
        assert!(!aid.trailing_space(), "word {word:?}");
        let ender = *rng.pick(&['.', '!', '?', '؟']);
        aid.on_text(&ender.to_string());
        assert!(aid.sentence_start(), "ender {ender}");
        assert!(!aid.trailing_space());
        aid.on_text(" ");
        assert!(!aid.trailing_space(), "space after ender");
        aid.on_text(&word);
        aid.on_text(" ");
        assert!(aid.trailing_space(), "space after word {word:?}");
        aid.on_text(&word);
        assert!(!aid.trailing_space());
    }
}
