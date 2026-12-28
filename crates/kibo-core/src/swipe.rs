// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Swipe typing decoder (completion plan Phase 9, KBoard port K4).
//!
//! A swipe is a list of pointer samples across the letter keys. The decoder
//! maps the samples to the nearest key centres, collapses repeated keys into
//! a key path, and ranks dictionary words whose own key-centre path has the
//! same first and last key and a similar shape. Paths are compared after
//! uniform arc-length resampling, so the score does not depend on speed or
//! sample count; distances are normalised by the mean key spacing, so the
//! same thresholds work for English and Arabic layouts and any key size.
//!
//! The decoder is pure geometry and deterministic: the UI collects the
//! points and calls [`decode`], and the unit tests drive it with synthetic
//! swipes over QWERTY and Arabic key grids.

/// Centre of one letter key in window coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyPoint {
    /// Lower-case letter (or key text) printed on the key.
    pub text: String,
    pub x: f64,
    pub y: f64,
}

/// One pointer sample of a swipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipePoint {
    pub x: f64,
    pub y: f64,
    pub time_ms: u64,
}

/// Number of points both paths are resampled to before comparison.
const SAMPLES: usize = 24;
/// Maximum accepted mean distance between the swipe and a word path, in
/// units of mean key spacing.
const MATCH_THRESHOLD: f64 = 0.95;
/// Penalty per letter of length difference (in key-spacing units), capped so
/// a long diagonal that crosses extra keys does not reject a real word.
const LENGTH_PENALTY: f64 = 0.03;
/// Swipes with less total movement than this (in key spacings) are taps.
const MIN_SWIPE_SPACINGS: f64 = 1.2;

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn nearest_key(point: SwipePoint, keys: &[KeyPoint]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, key) in keys.iter().enumerate() {
        let d = distance((point.x, point.y), (key.x, key.y));
        if best.is_none_or(|(_, top)| d < top) {
            best = Some((index, d));
        }
    }
    best.map(|(index, _)| index)
}

/// Mean distance from each key centre to its nearest other key centre. Used
/// to normalise distances; returns 1.0 for fewer than two keys.
pub fn key_spacing(keys: &[KeyPoint]) -> f64 {
    if keys.len() < 2 {
        return 1.0;
    }
    let mut total = 0.0;
    for (i, a) in keys.iter().enumerate() {
        let mut nearest = f64::INFINITY;
        for (j, b) in keys.iter().enumerate() {
            if i != j {
                nearest = nearest.min(distance((a.x, a.y), (b.x, b.y)));
            }
        }
        total += nearest;
    }
    let mean = total / keys.len() as f64;
    if mean.is_finite() && mean > 0.0 {
        mean
    } else {
        1.0
    }
}

/// Total length of a polyline.
fn path_length(points: &[(f64, f64)]) -> f64 {
    points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// Resample a polyline to exactly `SAMPLES` points evenly spaced by arc
/// length. A zero-length path repeats its first point.
fn resample(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if points.is_empty() {
        return vec![(0.0, 0.0); SAMPLES];
    }
    let total = path_length(points);
    if total <= f64::EPSILON || points.len() < 2 {
        return vec![points[0]; SAMPLES];
    }
    let mut out = Vec::with_capacity(SAMPLES);
    let step = total / (SAMPLES - 1) as f64;
    let mut segment = 0usize;
    let mut seg_start = 0.0;
    let mut seg_len = distance(points[0], points[1]);
    for index in 0..SAMPLES {
        let target = step * index as f64;
        while segment + 2 < points.len() && target > seg_start + seg_len + f64::EPSILON {
            seg_start += seg_len;
            segment += 1;
            seg_len = distance(points[segment], points[segment + 1]);
        }
        let t = if seg_len > f64::EPSILON {
            ((target - seg_start) / seg_len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = points[segment];
        let b = points[(segment + 1).min(points.len() - 1)];
        out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
    }
    out
}

fn mean_distance(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let total: f64 = a.iter().zip(b.iter()).map(|(p, q)| distance(*p, *q)).sum();
    total / a.len().max(1) as f64
}

/// Key indices visited by the swipe, with consecutive repeats removed. A
/// swipe that never reaches another key yields a single index.
pub fn key_sequence(points: &[SwipePoint], keys: &[KeyPoint]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for point in points {
        if let Some(index) = nearest_key(*point, keys)
            && out.last() != Some(&index)
        {
            out.push(index);
        }
    }
    out
}

/// Map each character of `word` to the key that prints it (case-insensitive).
fn word_keys(word: &str, keys: &[KeyPoint]) -> Option<Vec<usize>> {
    let mut out = Vec::with_capacity(word.chars().count());
    for ch in word.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let found = keys.iter().position(|key| {
            let mut chars = key.text.chars();
            chars
                .next()
                .is_some_and(|first| first.to_lowercase().eq([lower]))
                && chars.next().is_none()
        })?;
        out.push(found);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Decode a swipe into up to `limit` candidate words, best first.
///
/// `lexicon` is in preference order (most frequent words first); equal
/// scores keep that order. Words containing characters without a key are
/// ignored, and candidates must start and end on the swipe's first and last
/// keys and have a matching shape; a small capped penalty prefers words
/// whose letter count is close to the swiped key count.
pub fn decode(
    points: &[SwipePoint],
    keys: &[KeyPoint],
    lexicon: &[String],
    limit: usize,
) -> Vec<String> {
    if limit == 0 || points.len() < 2 || keys.len() < 2 {
        return Vec::new();
    }
    let spacing = key_spacing(keys);
    let raw: Vec<(f64, f64)> = points.iter().map(|p| (p.x, p.y)).collect();
    // A swipe shorter than a little over one key spacing is a tap or a wobble.
    if path_length(&raw) < spacing * MIN_SWIPE_SPACINGS {
        return Vec::new();
    }
    let sequence = key_sequence(points, keys);
    if sequence.len() < 2 {
        return Vec::new();
    }
    let first_key = sequence[0];
    let last_key = sequence[sequence.len() - 1];
    let swiped = resample(&raw);
    let mut scored: Vec<(f64, usize, String)> = Vec::new();
    for (rank, word) in lexicon.iter().enumerate() {
        let Some(indices) = word_keys(word, keys) else {
            continue;
        };
        if indices[0] != first_key || indices[indices.len() - 1] != last_key {
            continue;
        }
        let len_diff = indices.len().abs_diff(sequence.len()).min(8);
        let word_path: Vec<(f64, f64)> = indices
            .iter()
            .map(|index| (keys[*index].x, keys[*index].y))
            .collect();
        // Repeated letters (for example the "ll" in "hello") put the same
        // point next to itself; resampling keeps the shape comparable.
        let reshaped = resample(&word_path);
        let score = mean_distance(&swiped, &reshaped) / spacing + len_diff as f64 * LENGTH_PENALTY;
        if score <= MATCH_THRESHOLD {
            scored.push((score, rank, word.clone()));
        }
    }
    scored.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, word)| word)
        .collect()
}

#[cfg(test)]
mod tests {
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
}
