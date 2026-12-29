//! Embedded JSON catalogs for every interface language (75 locales, 238
//! strings each) with a once-per-language cache and English fallback.

use std::sync::OnceLock;

use crate::i18n::Lang;
use crate::i18n_strings::Strings;

mod entries_a;
mod entries_b;

const fn concat_catalogs(
    first: &[(&'static str, &'static str)],
    second: &[(&'static str, &'static str)],
) -> [(&'static str, &'static str); 75] {
    let mut all = [("", ""); 75];
    let mut index = 0;
    while index < first.len() {
        all[index] = first[index];
        index += 1;
    }
    let mut offset = 0;
    while offset < second.len() {
        all[index] = second[offset];
        index += 1;
        offset += 1;
    }
    all
}

const CATALOGS: [(&str, &str); 75] = concat_catalogs(entries_a::ENTRIES, entries_b::ENTRIES);

/// `(language code, embedded JSON)` in settings order.
pub fn catalogs() -> &'static [(&'static str, &'static str)] {
    &CATALOGS
}

static CACHE: [OnceLock<Option<Strings>>; 75] = [const { OnceLock::new() }; 75];

/// JSON text of the catalog for `code`, if embedded.
pub fn catalog_json(code: &str) -> Option<&'static str> {
    catalogs()
        .iter()
        .find(|(candidate, _)| *candidate == code)
        .map(|(_, json)| *json)
}

fn parse_cached(lang: Lang) -> Option<Strings> {
    let slot = CACHE.get(lang.index())?;
    let cached = slot.get_or_init(|| {
        let Some(json) = catalog_json(lang.code()) else {
            eprintln!("vkbd: no embedded interface catalog for '{}'", lang.code());
            return None;
        };
        match Strings::from_catalog_json(json) {
            Ok(strings) => Some(strings),
            Err(err) => {
                eprintln!("vkbd: interface catalog '{}' failed: {err}", lang.code());
                None
            }
        }
    });
    *cached
}

/// Load the strings for `lang`; missing or broken catalog data falls back to
/// English and finally to an empty record (never panics).
pub fn load(lang: Lang) -> Strings {
    if let Some(strings) = parse_cached(lang) {
        return strings;
    }
    if lang != Lang::En
        && let Some(strings) = parse_cached(Lang::En)
    {
        return strings;
    }
    Strings::empty()
}

#[cfg(test)]
mod tests;
