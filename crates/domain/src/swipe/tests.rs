use super::*;

fn qwerty_keys() -> Vec<KeyPoint> {
    let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let mut keys = Vec::new();
    for (row, letters) in rows.iter().enumerate() {
        for (col, ch) in letters.chars().enumerate() {
            let x = 60.0 + col as f64 * 70.0 + row as f64 * 20.0;
            let y = 40.0 + row as f64 * 90.0;
            keys.push(KeyPoint {
                text: ch.to_string(),
                x,
                y,
            });
        }
    }
    keys
}

fn arabic_keys() -> Vec<KeyPoint> {
    // Simplified Arabic 11-key row grid, enough letters for the tests.
    let rows = ["ضصثقفغعهخح", "شسيبلاتنمك", "ئءؤرلاىةوزظ"];
    let mut keys = Vec::new();
    for (row, letters) in rows.iter().enumerate() {
        for (col, ch) in letters.chars().enumerate() {
            keys.push(KeyPoint {
                text: ch.to_string(),
                x: 60.0 + col as f64 * 70.0,
                y: 40.0 + row as f64 * 90.0,
            });
        }
    }
    keys
}

/// Follow the straight segments between the letters of `word`.
fn swipe_word(word: &str, keys: &[KeyPoint]) -> Vec<SwipePoint> {
    let indices = word_keys(word, keys).expect("letters exist on keys");
    let mut points = Vec::new();
    let mut time = 0u64;
    for pair in indices.windows(2) {
        let a = (keys[pair[0]].x, keys[pair[0]].y);
        let b = (keys[pair[1]].x, keys[pair[1]].y);
        for step in 0..8 {
            let t = step as f64 / 8.0;
            points.push(SwipePoint {
                x: a.0 + (b.0 - a.0) * t,
                y: a.1 + (b.1 - a.1) * t,
                time_ms: time,
            });
            time += 16;
        }
    }
    let last = &keys[*indices.last().expect("word")];
    points.push(SwipePoint {
        x: last.x,
        y: last.y,
        time_ms: time,
    });
    points
}

#[test]
fn key_spacing_and_sequence_are_sane() {
    let keys = qwerty_keys();
    let spacing = key_spacing(&keys);
    assert!((spacing - 70.0).abs() < 12.0, "spacing {spacing}");
    let word = swipe_word("hello", &keys);
    let seq = key_sequence(&word, &keys);
    let texts: Vec<&str> = seq.iter().map(|i| keys[*i].text.as_str()).collect();
    assert_eq!(texts.first(), Some(&"h"));
    assert_eq!(texts.last(), Some(&"o"));
    assert!(texts.contains(&"e"));
    assert!(texts.contains(&"l"));
    // A tap is one key.
    let tap = [SwipePoint {
        x: keys[4].x + 3.0,
        y: keys[4].y - 2.0,
        time_ms: 0,
    }];
    assert_eq!(key_sequence(&tap, &keys).len(), 1);
}

#[test]
fn english_swipe_decodes_the_intended_word() {
    let keys = qwerty_keys();
    let lexicon: Vec<String> = [
        "help", "hero", "yellow", "hallo", "world", "hello", "heel", "hell", "held",
    ]
    .iter()
    .map(|w| w.to_string())
    .collect();
    let swipe = swipe_word("hello", &keys);
    let out = decode(&swipe, &keys, &lexicon, 3);
    assert_eq!(out.first().map(String::as_str), Some("hello"), "{out:?}");
    // Another shape: "world" shares no first/last key with "hello".
    let swipe = swipe_word("world", &keys);
    let out = decode(&swipe, &keys, &lexicon, 3);
    assert_eq!(out.first().map(String::as_str), Some("world"), "{out:?}");
    // "help" starts on h and ends on p, so an "o"-ending swipe rejects it.
    let swipe = swipe_word("hero", &keys);
    let out = decode(&swipe, &keys, &lexicon, 5);
    assert!(out.contains(&"hero".to_string()), "{out:?}");
    assert!(!out.contains(&"help".to_string()), "{out:?}");
}

#[test]
fn arabic_swipe_decodes_the_intended_word() {
    let keys = arabic_keys();
    let lexicon: Vec<String> = ["سلام", "سليم", "كتاب", "كلام", "سلامة", "مدرسة"]
        .iter()
        .map(|w| w.to_string())
        .collect();
    let swipe = swipe_word("سلام", &keys);
    let out = decode(&swipe, &keys, &lexicon, 3);
    assert_eq!(out.first().map(String::as_str), Some("سلام"), "{out:?}");
    let swipe = swipe_word("كتاب", &keys);
    let out = decode(&swipe, &keys, &lexicon, 3);
    assert_eq!(out.first().map(String::as_str), Some("كتاب"), "{out:?}");
}

#[test]
fn short_or_empty_swipes_and_limits_are_ignored() {
    let keys = qwerty_keys();
    let lexicon: Vec<String> = ["hello", "world"].iter().map(|w| w.to_string()).collect();
    assert!(decode(&[], &keys, &lexicon, 3).is_empty());
    let tap = [SwipePoint {
        x: keys[0].x,
        y: keys[0].y,
        time_ms: 0,
    }];
    assert!(decode(&tap, &keys, &lexicon, 3).is_empty());
    let tiny = [
        tap[0],
        SwipePoint {
            x: keys[0].x + 5.0,
            y: keys[0].y + 2.0,
            time_ms: 10,
        },
    ];
    assert!(decode(&tiny, &keys, &lexicon, 3).is_empty());
    let swipe = swipe_word("hello", &keys);
    assert!(decode(&swipe, &keys, &lexicon, 0).is_empty());
    assert!(decode(&swipe, &[], &lexicon, 3).is_empty());
    // Words with characters that have no key are ignored.
    let odd = vec!["h3llo".to_string(), "hello!".to_string()];
    assert!(decode(&swipe, &keys, &odd, 3).is_empty());
}
