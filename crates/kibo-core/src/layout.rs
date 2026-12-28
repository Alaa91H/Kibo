//! Keyboard rows built from the system XKB layout (KB-01, KB-02, S3).

use anyhow::{Result, anyhow};
use xkbcommon::xkb::{
    self, Context as XkbContext, Keycode, Keymap, Keysym, LayoutIndex, ModMask, State,
};

use crate::keys::{ROW_AB, ROW_AC, ROW_AD, XKB_EVDEV_OFFSET, text_for_keysym};

const SHIFT_MASK: ModMask = 1 << 0;

/// An XKB layout from the installed xkeyboard-config data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutId {
    /// xkeyboard-config layout name, e.g. `us`, `ara`, `in`, `ir`.
    pub name: String,
    /// xkeyboard-config variant, e.g. `mal`, `swa`; empty for the default.
    pub variant: String,
    /// Input-layout code from `kibo_core::input_layouts` when this layout came
    /// from the picker (`ara`, `us`, `fa`, `ur`, `mal`, ...); it keeps the
    /// toolbar badge and the input-language metadata stable even when the XKB
    /// layout name differs (`fa` loads `ir`).
    pub input_code: Option<String>,
}

impl LayoutId {
    /// Parse a literal XKB spec: `name` or `name+variant` (for example `us`,
    /// `ara`, `in+mal`).
    pub fn new(spec: impl Into<String>) -> Self {
        let spec = spec.into();
        let (name, variant) = match spec.split_once('+') {
            Some((name, variant)) => (name.to_string(), variant.to_string()),
            None => (spec, String::new()),
        };
        Self {
            name,
            variant,
            input_code: None,
        }
    }

    pub fn us() -> Self {
        Self {
            name: "us".into(),
            variant: String::new(),
            input_code: Some("us".into()),
        }
    }

    /// Resolve an input-layout code from `kibo_core::input_layouts` to its
    /// XKB layout and variant while keeping the picker code for the badge.
    pub fn from_input_code(code: &str) -> Option<Self> {
        let spec = crate::input_layouts::spec(code)?;
        Some(Self {
            name: spec.xkb_layout.to_string(),
            variant: spec.xkb_variant.to_string(),
            input_code: Some(spec.code.to_string()),
        })
    }

    /// Picker code (`ara`, `fa`, `us`, `in`, ...) or the XKB layout name for
    /// layouts that did not come from the input picker.
    pub fn input_code(&self) -> &str {
        self.input_code.as_deref().unwrap_or(&self.name)
    }

    /// XKB layout names whose primary letters are Arabic-script.
    const ARABIC_SCRIPT_XKB_LAYOUTS: &'static [&'static str] = &["ara", "ir", "pk", "af", "iq"];

    /// True for layouts that type Arabic-script letters; the digit-style
    /// option (`keyboard.digit_style`) applies to these. Picker codes are
    /// resolved through the shared input-layout registry, so adding a new
    /// Arabic-script layout only needs a registry entry.
    pub fn is_arabic_script(&self) -> bool {
        let xkb = crate::input_layouts::spec(self.input_code())
            .map_or(self.name.as_str(), |spec| spec.xkb_layout);
        Self::ARABIC_SCRIPT_XKB_LAYOUTS.contains(&xkb)
    }

    /// Map a system layout display name (Sway "English (US)", XKB group
    /// "Arabic", locale "fr") to a layout.
    ///
    /// This is a heuristic over the names desktops publish; unknown names fall
    /// back to `None` (callers decide what to do).
    pub fn from_system_name(display_name: &str) -> Option<Self> {
        let lower = display_name.trim().to_lowercase();
        if lower.is_empty() {
            return None;
        }
        if lower.contains("english (uk)") || lower.contains("british") || lower == "gb" {
            return Self::from_input_code("gb");
        }
        if lower.contains("traditional")
            || lower.contains("taiwan")
            || lower.contains("hong kong")
            || lower.contains("macau")
            || lower.contains("macao")
        {
            return Self::from_input_code("zh-tw");
        }
        if lower.contains("simplified") || lower == "chinese" {
            return Self::from_input_code("zh");
        }
        if lower.contains("chinese") {
            return Self::from_input_code("zh");
        }
        if lower.contains("kurdish") || lower.contains("sorani") {
            return Self::from_input_code("ckb");
        }
        if lower == "farsi" {
            return Self::from_input_code("fa");
        }
        if lower == "usa" || lower == "us" || lower == "english (us)" || lower == "english" {
            return Self::from_input_code("us");
        }
        // Match the English language names from the language table, longest
        // first so "Malayalam" wins over "Malay".
        let mut names: Vec<(String, &str)> = crate::translate::LANGUAGES
            .iter()
            .filter(|lang| !lang.code.is_empty())
            .map(|lang| (lang.name_en.to_lowercase(), lang.code))
            .collect();
        names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        for (name, lang_code) in &names {
            if lower.contains(name.as_str()) {
                if *lang_code == "en" {
                    return Self::from_input_code("us");
                }
                if let Some(spec) = crate::input_layouts::INPUT_LAYOUT_SPECS
                    .iter()
                    .find(|layout| layout.language == *lang_code)
                {
                    return Self::from_input_code(spec.code);
                }
            }
        }
        if (2..=8).contains(&lower.len())
            && lower.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '_')
            })
        {
            // Already an input-layout code (`ara`, `fa`, `zh-tw`, `in+mal`)
            // or an xkeyboard-config layout/variant spec (`us`, `ir`, `pk`).
            if let Some(id) = Self::from_input_code(&lower) {
                return Some(id);
            }
            return Some(Self::new(lower));
        }
        None
    }

    /// Short badge shown on the toolbar/tray: AR, EN, DE...
    pub fn short_label(&self) -> String {
        match self.input_code() {
            "ara" => "AR".into(),
            "us" | "gb" => "EN".into(),
            "il" => "HE".into(),
            "fa" => "FA".into(),
            "ur" => "UR".into(),
            "fil" => "FIL".into(),
            "ckb" => "CKB".into(),
            code => code
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric())
                .take(2)
                .collect::<String>()
                .to_uppercase(),
        }
    }
}

/// A compiled XKB layout plus the physical rows Kibo shows.
pub struct KeyboardLayout {
    id: LayoutId,
    keymap: Keymap,
}

impl KeyboardLayout {
    pub fn load(id: LayoutId) -> Result<Self> {
        let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = Keymap::new_from_names(
            &context,
            "",
            "pc105",
            &id.name,
            &id.variant,
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or_else(|| {
            if id.variant.is_empty() {
                anyhow!("cannot compile XKB layout '{}'", id.name)
            } else {
                anyhow!("cannot compile XKB layout '{}+{}'", id.name, id.variant)
            }
        })?;
        Ok(Self { id, keymap })
    }

    pub fn id(&self) -> &LayoutId {
        &self.id
    }

    fn state(&self, shift: bool) -> State {
        let mut state = State::new(&self.keymap);
        state.update_mask(
            if shift { SHIFT_MASK } else { 0 },
            0,
            0,
            0,
            0 as LayoutIndex,
            0,
        );
        state
    }

    /// Keysym produced by a physical key (evdev code) at the given shift level.
    pub fn keysym(&self, evdev: u32, shift: bool) -> Keysym {
        let state = self.state(shift);
        state.key_get_one_sym(Keycode::new(evdev + XKB_EVDEV_OFFSET))
    }

    /// Text inserted by a physical key (evdev code) at the given shift level.
    pub fn key_text(&self, evdev: u32, shift: bool) -> Option<String> {
        text_for_keysym(self.keysym(evdev, shift))
    }

    /// Text labels for the three physical letter rows.
    pub fn row_texts(&self, shift: bool) -> [Vec<String>; 3] {
        let map_row = |keys: &[u32]| -> Vec<String> {
            keys.iter()
                .map(|evdev| {
                    self.key_text(*evdev, shift)
                        .unwrap_or_else(|| "?".to_string())
                })
                .collect()
        };
        [map_row(ROW_AD), map_row(ROW_AC), map_row(ROW_AB)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_rows_match_the_compact_layout() {
        let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
        let rows = ara.row_texts(false);
        assert_eq!(
            rows[0],
            ["ض", "ص", "ث", "ق", "ف", "غ", "ع", "ه", "خ", "ح", "ج", "د"]
        );
        assert_eq!(
            rows[1],
            ["ش", "س", "ي", "ب", "ل", "ا", "ت", "ن", "م", "ك", "ط"]
        );
        assert_eq!(
            rows[2],
            ["ذ", "ئ", "ء", "ؤ", "ر", "لا", "ى", "ة", "و", "ز", "ظ"]
        );
    }

    #[test]
    fn lam_alef_key_is_two_code_points_and_shift_is_lam_alef_madda() {
        let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
        let lam_alef = ara.key_text(48, false).expect("lam-alef key has text");
        assert_eq!(
            lam_alef.chars().map(|c| c as u32).collect::<Vec<_>>(),
            vec![0x0644, 0x0627]
        );
        let shifted = ara.key_text(48, true).expect("shift level has text");
        assert_eq!(
            shifted.chars().map(|c| c as u32).collect::<Vec<_>>(),
            vec![0x0644, 0x0622]
        );
    }

    #[test]
    fn arabic_shift_level_carries_diacritics() {
        let ara = KeyboardLayout::load(LayoutId::new("ara")).expect("ara layout compiles");
        let fatha = ara.key_text(16, true).expect("shift level of AD01");
        assert_eq!(fatha, "\u{064E}");
        // Across the rows there are several harakat (U+064B..U+0652).
        let rows = ara.row_texts(true);
        let marks = rows
            .iter()
            .flatten()
            .flat_map(|text| text.chars())
            .filter(|ch| (0x064B..=0x0652).contains(&(*ch as u32)))
            .count();
        assert!(marks >= 5, "expected harakat on shift level, found {marks}");
    }

    #[test]
    fn us_layout_letters_and_shift() {
        let us = KeyboardLayout::load(LayoutId::us()).expect("us layout compiles");
        assert_eq!(us.key_text(16, false).as_deref(), Some("q"));
        assert_eq!(us.key_text(16, true).as_deref(), Some("Q"));
        assert_eq!(us.key_text(30, false).as_deref(), Some("a"));
        assert_eq!(us.key_text(31, false).as_deref(), Some("s"));
    }

    #[test]
    fn system_layout_names_map_to_xkb_layouts() {
        assert_eq!(
            LayoutId::from_system_name("English (US)")
                .as_ref()
                .map(|l| l.name.as_str()),
            Some("us")
        );
        assert_eq!(
            LayoutId::from_system_name("Arabic")
                .as_ref()
                .map(|l| l.name.as_str()),
            Some("ara")
        );
        assert_eq!(
            LayoutId::from_system_name("ara")
                .as_ref()
                .map(|l| l.name.as_str()),
            Some("ara")
        );
        assert_eq!(LayoutId::from_system_name(""), None);
        assert_eq!(
            LayoutId::from_system_name("USA")
                .as_ref()
                .map(|l| l.name.as_str()),
            Some("us")
        );
    }

    #[test]
    fn short_labels() {
        assert_eq!(LayoutId::new("ara").short_label(), "AR");
        assert_eq!(LayoutId::new("us").short_label(), "EN");
        assert_eq!(LayoutId::new("de").short_label(), "DE");
    }
    #[test]
    fn input_codes_map_to_compilable_xkb_layouts() {
        for layout in crate::input_layouts::INPUT_LAYOUT_SPECS {
            let id = LayoutId::from_input_code(layout.code)
                .unwrap_or_else(|| panic!("no spec for {}", layout.code));
            let loaded = KeyboardLayout::load(id);
            assert!(
                loaded.is_ok(),
                "layout {} should compile: {:?}",
                layout.code,
                loaded.err()
            );
            assert_eq!(
                loaded.map(|l| l.id().input_code().to_string()).ok(),
                Some(layout.code.to_string())
            );
        }
        assert_eq!(
            LayoutId::from_input_code("fa").map(|id| id.name),
            Some("ir".to_string())
        );
        assert_eq!(
            LayoutId::from_input_code("ur").map(|id| id.name),
            Some("pk".to_string())
        );
        assert_eq!(
            LayoutId::from_input_code("ml").map(|id| (id.name, id.variant)),
            Some(("in".to_string(), "mal".to_string()))
        );
        assert!(!LayoutId::new("in+mal").is_arabic_script());
        assert!(LayoutId::from_input_code("fa").is_some_and(|id| id.is_arabic_script()));
        assert!(LayoutId::from_input_code("ara").is_some_and(|id| id.is_arabic_script()));
        assert!(LayoutId::from_input_code("ckb").is_some_and(|id| id.is_arabic_script()));
        assert!(LayoutId::from_input_code("sd").is_some_and(|id| id.is_arabic_script()));
        assert!(LayoutId::new("iq").is_arabic_script());
        assert!(!LayoutId::new("us").is_arabic_script());
        assert_eq!(
            LayoutId::from_input_code("fa").map(|id| id.short_label()),
            Some("FA".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("French").map(|id| id.input_code().to_string()),
            Some("fr".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("Persian").map(|id| id.input_code().to_string()),
            Some("fa".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("Chinese (Traditional)")
                .map(|id| id.input_code().to_string()),
            Some("zh-tw".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("Chinese").map(|id| id.input_code().to_string()),
            Some("zh".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("Chinese (Hong Kong)").map(|id| id.input_code().to_string()),
            Some("zh-tw".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("Kurdish (Sorani)").map(|id| id.input_code().to_string()),
            Some("ckb".to_string())
        );
        assert_eq!(
            LayoutId::from_system_name("in+mal").map(|id| (id.name, id.variant, id.input_code)),
            Some(("in".to_string(), "mal".to_string(), None))
        );
        assert_eq!(
            LayoutId::from_system_name("zh-tw").and_then(|id| id.input_code),
            Some("zh-tw".to_string())
        );
    }
}
