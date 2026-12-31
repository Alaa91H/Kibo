//! Color emoji font resolution (Noto Color Emoji, SIL OFL 1.1).
//!
//! The keyboard ships `data/fonts/ColorEmojiFont-Regular.ttf` (Noto Color
//! Emoji 2.055, SIL OFL 1.1, with the font family renamed to
//! `Color Emoji Font` to keep it distinct from system fonts) and registers it
//! with fontconfig before GTK creates its first font map. GTK on Windows uses
//! Pango's DirectWrite backend, which ignores fontconfig application fonts, so
//! resolution falls back to the platform color emoji family there (`Segoe UI
//! Emoji`, `Apple Color Emoji`, `Noto Color Emoji`). Emoji keys, tabs, toolbar
//! chips, popup choices and suggestions then resolve to real color emoji
//! glyphs on every supported platform. `emoji_ui::keep_supported` only removes
//! emoji the resolved font cannot draw.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gtk4::prelude::{ButtonExt as _, Cast as _, FontExt as _, IsA, WidgetExt as _};

/// Font family name used by the bundled font and the emoji CSS rules.
pub(crate) const EMOJI_FONT_FAMILY: &str = "Color Emoji Font";
/// Path of the bundled font relative to a Kibo data directory.
pub(crate) const FONT_RELATIVE_PATH: &str = "fonts/ColorEmojiFont-Regular.ttf";

/// Color emoji families in resolution order: the bundled font first, then the
/// platform emoji font when the toolkit ignores application fonts.
fn candidate_families() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[EMOJI_FONT_FAMILY, "Segoe UI Emoji"]
    }
    #[cfg(target_os = "macos")]
    {
        &[EMOJI_FONT_FAMILY, "Apple Color Emoji"]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        &[EMOJI_FONT_FAMILY, "Noto Color Emoji"]
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        &[EMOJI_FONT_FAMILY]
    }
}

/// Candidate data directories in lookup order: explicit data directory,
/// user data, XDG system data, standard prefixes, the executable's bundle
/// and the working directory.
fn data_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::var_os("KIBO_DATA_DIR").filter(|value| !value.is_empty()) {
        roots.push(PathBuf::from(dir));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        roots.push(PathBuf::from(data).join("kibo").join("data"));
    }
    let home = std::env::var_os("HOME").filter(|value| !value.is_empty());
    #[cfg(target_os = "windows")]
    let home = home.or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()));
    if let Some(home) = home {
        roots.push(PathBuf::from(home).join(".local/share/kibo/data"));
    }
    if let Some(dirs) = std::env::var_os("XDG_DATA_DIRS").filter(|value| !value.is_empty()) {
        for dir in std::env::split_paths(&dirs) {
            if !dir.as_os_str().is_empty() {
                roots.push(dir.join("kibo").join("data"));
            }
        }
    }
    roots.push(PathBuf::from("/usr/share/kibo/data"));
    roots.push(PathBuf::from("/usr/local/share/kibo/data"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        roots.push(dir.join("data"));
        roots.push(dir.join("../share/kibo/data"));
    }
    roots.push(PathBuf::from("data"));
    roots
}

fn find_font_in(roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .map(|root| root.join(FONT_RELATIVE_PATH))
        .find(|path| path.is_file())
}

/// First existing bundled emoji font, cached after the first lookup.
pub(crate) fn font_path() -> Option<&'static Path> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| find_font_in(&data_roots())).as_deref()
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod fontconfig {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    use std::path::Path;

    #[link(name = "fontconfig")]
    unsafe extern "C" {
        fn FcConfigAppFontAddFile(config: *mut c_void, file: *const c_char) -> c_int;
    }

    pub(super) fn add_file(path: &Path) -> bool {
        let text = path.to_string_lossy().into_owned();
        #[cfg(target_os = "windows")]
        // Fontconfig on Windows expects forward slashes in file names.
        let text = text.replace('\\', "/");
        let Ok(cpath) = CString::new(text) else {
            return false;
        };
        // SAFETY: `FcConfigAppFontAddFile` accepts a NULL config (the current
        // fontconfig configuration) and a NUL-terminated path; it copies the
        // data it needs and returns 0 when the file cannot be loaded.
        unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), cpath.as_ptr()) != 0 }
    }
}

fn family_description(family: &str) -> gtk4::pango::FontDescription {
    let mut desc = gtk4::pango::FontDescription::new();
    desc.set_family(family);
    desc.set_absolute_size(24.0 * f64::from(gtk4::pango::SCALE));
    desc
}

/// Pick the first color emoji family available to the widget's Pango context.
/// Cached for the life of the process: the font map does not change at run
/// time, and rebuilding the emoji grid must not probe every family per key.
fn resolve_family(widget: &impl IsA<gtk4::Widget>) -> Option<&'static str> {
    if !gtk4::is_initialized() {
        return None;
    }
    static FAMILY: OnceLock<Option<&'static str>> = OnceLock::new();
    *FAMILY.get_or_init(|| {
        let context = widget.create_pango_context();
        for &family in candidate_families() {
            let desc = family_description(family);
            if let Some(font) = context.load_font(&desc)
                && font
                    .describe()
                    .family()
                    .is_some_and(|found| found.as_str() == family)
            {
                return Some(family);
            }
        }
        None
    })
}

/// Pango attributes that force a color emoji family on a label.
/// GTK CSS font-family rules were not applied by the Pango layout here, so
/// emoji labels set the family directly through Pango attributes as well.
/// The language `und-zsye` (Unicode emoji language) tells Pango to pick the
/// emoji font ahead of text fallbacks such as DejaVu, which would otherwise
/// win for emoji they cover and draw them as monochrome symbols.
fn emoji_attributes_for(family: &str) -> gtk4::pango::AttrList {
    let attrs = gtk4::pango::AttrList::new();
    attrs.insert(gtk4::pango::AttrString::new_family(family));
    attrs.insert(gtk4::pango::AttrLanguage::new(
        &gtk4::pango::Language::from_string("und-zsye"),
    ));
    attrs
}

/// Coverage check against the resolved color emoji font loaded on one
/// widget's Pango context. Emoji labels must use the emoji family and the
/// `und-zsye` language (see `emoji_attributes_for`) so Pango resolves them to
/// the color font, never to a text fallback font.
pub(crate) struct Checker {
    family: &'static str,
    font: gtk4::pango::Font,
    layout: gtk4::pango::Layout,
}

impl Checker {
    pub(crate) fn new(widget: &impl IsA<gtk4::Widget>) -> Option<Self> {
        let family = resolve_family(widget)?;
        let context = widget.create_pango_context();
        let desc = family_description(family);
        let font = context.load_font(&desc)?;
        let family_matches = font
            .describe()
            .family()
            .is_some_and(|found| found.as_str() == family);
        if !family_matches {
            return None;
        }
        let layout = gtk4::pango::Layout::new(&context);
        layout.set_font_description(Some(&desc));
        layout.set_attributes(Some(&emoji_attributes_for(family)));
        Some(Self {
            family,
            font,
            layout,
        })
    }

    pub(crate) fn supports(&self, glyph: &str) -> bool {
        if !domain::emoji_ext::glyph_supported_text(glyph, |ch| self.font.has_char(ch)) {
            return false;
        }
        self.layout.set_text(glyph);
        self.layout.unknown_glyphs_count() == 0
    }
}

/// True when the resolved color emoji font can draw every visible character
/// of `glyph` without falling back to text fonts. When no color emoji family
/// is available the glyph is kept so the page still shows emoji through the
/// toolkit's fallback instead of going empty. Outside a running GTK session
/// (unit tests) it returns true so layout data stays intact.
pub(crate) fn glyph_supported(widget: &impl IsA<gtk4::Widget>, glyph: &str) -> bool {
    if !gtk4::is_initialized() {
        return true;
    }
    Checker::new(widget).is_none_or(|checker| checker.supports(glyph))
}

/// True when the default UI font stack can draw every visible character of
/// `text` without missing-glyph boxes. Kaomoji use text fonts, not the color
/// emoji font, so they are checked this way instead of with `glyph_supported`.
pub(crate) fn text_supported(widget: &impl IsA<gtk4::Widget>, text: &str) -> bool {
    if !gtk4::is_initialized() {
        return true;
    }
    let context = widget.create_pango_context();
    let layout = gtk4::pango::Layout::new(&context);
    layout.set_text(text);
    layout.unknown_glyphs_count() == 0
}

/// Byte ranges of emoji clusters inside mixed text (for example clipboard
/// badges followed by a summary). ZWJ sequences, variation selectors, keycap
/// marks and skin-tone modifiers stay in one cluster; adjacent emoji are
/// separate clusters.
pub(crate) fn emoji_ranges(text: &str) -> Vec<(usize, usize)> {
    fn is_core(ch: char) -> bool {
        matches!(ch as u32, 0x1f1e6..=0x1f1ff | 0x20e3)
            || crate::emoji_ui::is_emoji_glyph(&ch.to_string())
    }
    fn is_extender(ch: char) -> bool {
        matches!(
            ch,
            '\u{fe0f}' | '\u{fe0e}' | '\u{200d}' | '\u{1f3fb}'..='\u{1f3ff}'
        )
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut ranges = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        let (start, ch) = chars[index];
        if !is_core(ch) {
            index += 1;
            continue;
        }
        let mut end = start + ch.len_utf8();
        index += 1;
        while index < chars.len() {
            let (next_start, next) = chars[index];
            if !is_extender(next) {
                break;
            }
            end = next_start + next.len_utf8();
            index += 1;
            if next == '\u{200d}' && index < chars.len() {
                let (joined_start, joined) = chars[index];
                if is_core(joined) || is_extender(joined) {
                    end = joined_start + joined.len_utf8();
                    index += 1;
                }
            }
        }
        ranges.push((start, end));
    }
    ranges
}

fn attr_list_for_ranges(
    ranges: &[(usize, usize)],
    emoji_family: &str,
) -> Option<gtk4::pango::AttrList> {
    if ranges.is_empty() {
        return None;
    }
    let attrs = gtk4::pango::AttrList::new();
    let language = gtk4::pango::Language::from_string("und-zsye");
    for &(start, end) in ranges {
        let mut family: gtk4::pango::Attribute =
            gtk4::pango::AttrString::new_family(emoji_family).into();
        family.set_start_index(start as u32);
        family.set_end_index(end as u32);
        attrs.insert(family);
        let mut lang: gtk4::pango::Attribute = gtk4::pango::AttrLanguage::new(&language).into();
        lang.set_start_index(start as u32);
        lang.set_end_index(end as u32);
        attrs.insert(lang);
    }
    Some(attrs)
}

/// Remove emoji clusters that the bundled color font cannot draw from mixed
/// text (so no unsupported symbol or tofu stays behind) and return the cleaned
/// text plus Pango attributes that force the color emoji font on the remaining
/// emoji clusters only. Normal text keeps the keyboard font.
pub(crate) fn sanitize_mixed_emoji(
    widget: &impl IsA<gtk4::Widget>,
    text: &str,
) -> (String, Option<gtk4::pango::AttrList>) {
    let ranges = emoji_ranges(text);
    if ranges.is_empty() {
        return (text.to_string(), None);
    }
    let initialized = gtk4::is_initialized();
    let checker = if initialized {
        Checker::new(widget)
    } else {
        None
    };
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (start, end) in ranges {
        out.push_str(&text[cursor..start]);
        let cluster = &text[start..end];
        let supported = if initialized {
            checker
                .as_ref()
                .is_none_or(|checker| checker.supports(cluster))
        } else {
            true
        };
        if supported {
            out.push_str(cluster);
        }
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    let cleaned = out.trim().to_string();
    let attrs = checker
        .as_ref()
        .and_then(|checker| attr_list_for_ranges(&emoji_ranges(&cleaned), checker.family));
    (cleaned, attrs)
}

/// Style mixed text on a button: emoji clusters use the bundled color emoji
/// font, unsupported emoji clusters are removed and normal text stays in the
/// keyboard font.
pub(crate) fn apply_mixed_button_emoji(button: &gtk4::Button, text: &str) {
    if emoji_ranges(text).is_empty() {
        return;
    }
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk4::Label>().ok())
    {
        let (cleaned, attrs) = sanitize_mixed_emoji(button, text);
        if cleaned != text {
            label.set_label(&cleaned);
        }
        label.set_attributes(attrs.as_ref());
    }
}

/// Force the resolved color emoji font on a button's child label.
pub(crate) fn apply_button_font(button: &gtk4::Button) {
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk4::Label>().ok())
    {
        match resolve_family(button) {
            Some(family) => label.set_attributes(Some(&emoji_attributes_for(family))),
            None => label.set_attributes(None),
        }
    }
}

/// Remove the forced emoji font from a reused button label.
pub(crate) fn clear_button_font(button: &gtk4::Button) {
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<gtk4::Label>().ok())
    {
        label.set_attributes(None);
    }
}

/// Register the bundled emoji font with fontconfig once, before GTK starts.
/// Returns true when the file was found and fontconfig loaded it. Callers do
/// not fail when registration is unavailable: `emoji_ui::keep_supported`
/// keeps the grid free of unsupported glyphs either way.
pub(crate) fn register() -> bool {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let Some(path) = font_path() else {
        return false;
    };
    let ok = *REGISTERED.get_or_init(|| {
        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        {
            fontconfig::add_file(path)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let _ = path;
            false
        }
    });
    // Windows Pango uses DirectWrite and ignores fontconfig fonts; register
    // the bundled file with the default Pango font map once GTK is up so
    // regional-indicator flags render from the bundled Noto Color Emoji.
    #[cfg(target_os = "windows")]
    if gtk4::is_initialized() {
        let context = gtk4::pango::Context::new();
        if let Some(map) = context.font_map() {
            use gtk4::pango::prelude::FontMapExt as _;
            if map.add_font_file(path).is_ok() {
                return true;
            }
        }
    }
    ok
}

#[cfg(test)]
mod tests;
