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
    /// xkeyboard-config layout name, e.g. `us`, `ara`, `de`.
    pub name: String,
}

impl LayoutId {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    pub fn us() -> Self {
        Self { name: "us".into() }
    }

    /// Map a system layout display name (Sway "English (US)", XKB group
    /// "Arabic") to an xkeyboard-config layout name.
    ///
    /// This is a heuristic over the names desktops publish; unknown names fall
    /// back to `None` (callers decide what to do).
    pub fn from_system_name(display_name: &str) -> Option<Self> {
        let lower = display_name.trim().to_lowercase();
        if lower.is_empty() {
            return None;
        }
        let mapped = if lower.contains("arabic") || display_name.contains("العربية") {
            Some("ara")
        } else if lower.contains("english (us)")
            || lower.contains("english (usa)")
            || lower == "us"
            || lower == "usa"
            || lower == "english"
        {
            Some("us")
        } else if lower.contains("english (uk)") || lower == "gb" {
            Some("gb")
        } else if lower.contains("german") || lower == "de" {
            Some("de")
        } else if lower.contains("french") || lower == "fr" {
            Some("fr")
        } else if lower.contains("spanish") || lower == "es" {
            Some("es")
        } else if lower.contains("russian") || lower == "ru" {
            Some("ru")
        } else if lower.contains("turkish") || lower == "tr" {
            Some("tr")
        } else if lower.contains("persian") || lower.contains("farsi") || lower == "fa" {
            Some("fa")
        } else if lower.contains("urdu") || lower == "ur" {
            Some("ur")
        } else if lower.contains("hebrew") || lower == "il" {
            Some("il")
        } else if (2..=4).contains(&lower.len()) && lower.chars().all(|c| c.is_ascii_lowercase()) {
            // Already an xkeyboard-config layout id such as "ara" or "us".
            return Some(Self::new(lower));
        } else {
            None
        };
        mapped.map(Self::new)
    }

    /// Short badge shown on the toolbar/tray: AR, EN, DE...
    pub fn short_label(&self) -> String {
        match self.name.as_str() {
            "ara" => "AR".into(),
            "us" | "gb" => "EN".into(),
            "de" => "DE".into(),
            "fr" => "FR".into(),
            "es" => "ES".into(),
            "ru" => "RU".into(),
            "tr" => "TR".into(),
            "fa" => "FA".into(),
            "ur" => "UR".into(),
            "il" => "HE".into(),
            other => other.chars().take(2).collect::<String>().to_uppercase(),
        }
    }
}

/// A compiled XKB layout plus the physical rows Kibo shows (prompt §6.1).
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
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or_else(|| anyhow!("cannot compile XKB layout '{}'", id.name))?;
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
    fn arabic_rows_match_the_compact_layout_in_the_prompt() {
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
}
