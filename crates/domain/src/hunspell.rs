// SPDX-License-Identifier: GPL-3.0-only
// SPDX-FileCopyrightText: Kibo contributors
//! Hunspell spelling dictionaries for English and Arabic (completion plan
//! Phase 5, KBoard port K2).
//!
//! Kibo reads the standard Hunspell `.aff`/`.dic` format for two bundled
//! dictionaries in `data/hunspell/`:
//!
//! * `en_US.aff`/`en_US.dic` (SCOWL en_US, tri-licensed GPL-2.0/LGPL-2.1/MPL-1.1);
//! * `ar.aff`/`ar.dic` (Ayaspell Arabic dictionary, AGPL-3.0/GPL-3.0/MPL-1.1/LGPL-2.1).
//!
//! The check is done by affix analysis (no full expansion): a word is known
//! when it is a dictionary stem or a stem plus a prefix, suffix or
//! prefix+suffix pair whose flags, strip/add strings and conditions match.
//! Flags can be single characters, `FLAG long` pairs or `FLAG num` numbers;
//! `AF` alias tables and continuation flags (`add/FLAGS`) are supported so
//! the Arabic dictionary's definite-article prefixes resolve. Compound rules
//! (`COMPOUNDRULE`) and suggestion `REP` tables are read past and ignored.
//!
//! The pure helpers have unit tests; the dictionaries are embedded so the
//! check works without a data directory, and misspelled input never panics.

use std::collections::HashMap;
use std::sync::OnceLock;

const EN_AFF: &str = include_str!("../../../data/hunspell/en_US.aff");
const EN_DIC: &str = include_str!("../../../data/hunspell/en_US.dic");
const AR_AFF: &str = include_str!("../../../data/hunspell/ar.aff");
const AR_DIC: &str = include_str!("../../../data/hunspell/ar.dic");

/// Minimum English coverage required on the bundled test text.
pub const COVERAGE_EN_MIN_PERCENT: f64 = 98.0;
/// Minimum Arabic coverage required on the bundled test text.
pub const COVERAGE_AR_MIN_PERCENT: f64 = 95.0;

mod dictionary;
mod parse;

pub use dictionary::{
    arabic, coverage, coverage_percent, english, is_known, is_known_or_frequency, is_known_word,
};
#[allow(unused_imports)]
pub(crate) use dictionary::{arabic_dict, english_dict};
#[allow(unused_imports)]
pub(crate) use parse::{
    AffBuilder, AffixKind, CondPart, FlagMode, Rule, chars_to_string, condition_matches,
    parse_affix_tokens, parse_condition, parse_dictionary, reverse_rule, strip_arabic_marks,
    strip_comment,
};
pub use parse::{Dictionary, SpellLang};

#[cfg(test)]
mod tests;
