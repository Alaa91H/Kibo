//! XKB keymap handling for injection.
//!
//! Two keymaps are needed (prompt section 3.1, KB-02):
//! * a layout keymap compiled from the system XKB configuration (`us`, `ara`, ...),
//! * a temporary text keymap that maps spare keycodes to arbitrary Unicode
//!   code points that the active layout cannot produce.

use anyhow::{Result, anyhow, bail};
use xkbcommon::xkb::{
    self, Context as XkbContext, Keycode, Keymap, Keysym, LayoutIndex, ModMask, State,
};

/// Maximum number of code points in one generated text keymap.
///
/// Linux evdev key codes 2..=101 are used (KEY_1..KEY_SLASH): these exist on
/// every keyboard and map to XKB key codes 10..=109.
pub const MAX_TEXT_SLOTS: usize = 100;
const FIRST_EVDEV_CODE: u16 = 2;
const SHIFT_MASK: ModMask = 1 << 0;
const MIN_XKB_KEYCODE: u32 = 8;
const MAX_XKB_KEYCODE: u32 = 255;

/// XKB key code = Linux evdev key code + 8 (for the evdev rules).
pub const XKB_EVDEV_OFFSET: u32 = 8;

#[derive(Debug)]
pub struct TextKeymap {
    /// Keymap text ready to upload to `zwp_virtual_keyboard_v1.keymap`.
    pub text: String,
    /// `(character, evdev key code)` for each slot, in slot order.
    pub slots: Vec<(char, u16)>,
}

/// Key name of a Unicode code point as accepted by xkbcommon (`U0645`, `U1F469`).
pub fn unicode_keysym_name(ch: char) -> String {
    format!("U{:04X}", ch as u32)
}

/// Build and validate a keymap that produces each character in `chars` on its
/// own evdev key code.
pub fn build_text_keymap(chars: &[char]) -> Result<TextKeymap> {
    if chars.is_empty() {
        bail!("no characters to map");
    }
    if chars.len() > MAX_TEXT_SLOTS {
        bail!(
            "too many distinct characters for one keymap: {}",
            chars.len()
        );
    }
    for &ch in chars {
        if ch.is_control() {
            bail!(
                "control character U+{:04X} is not injected as text",
                ch as u32
            );
        }
    }

    let mut keycodes =
        String::from("xkb_keycodes \"kibo_text\" {\n  minimum = 8;\n  maximum = 255;\n");
    let mut symbols = String::from("xkb_symbols \"kibo_text\" {\n");
    let mut slots = Vec::with_capacity(chars.len());

    for (index, &ch) in chars.iter().enumerate() {
        let evdev = FIRST_EVDEV_CODE + index as u16;
        let xkb_keycode = evdev as u32 + XKB_EVDEV_OFFSET;
        keycodes.push_str(&format!("  <K{evdev:03}> = {xkb_keycode};\n"));
        symbols.push_str(&format!(
            "  key <K{evdev:03}> {{ [ {} ] }};\n",
            unicode_keysym_name(ch)
        ));
        slots.push((ch, evdev));
    }
    keycodes.push_str("};\n");
    symbols.push_str("};\n");

    let raw = format!(
        "xkb_keymap {{\n  {keycodes}  xkb_types \"kibo_text\" {{ include \"complete\" }};\n  \
         xkb_compatibility \"kibo_text\" {{ include \"complete\" }};\n  {symbols}}};\n"
    );

    let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = Keymap::new_from_string(
        &context,
        raw.clone(),
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .ok_or_else(|| anyhow!("xkbcommon rejected the generated text keymap"))?;

    let text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    Ok(TextKeymap { text, slots })
}

/// A keymap compiled from the installed xkeyboard-config data (KB-01).
pub struct LayoutKeymap {
    keymap: Keymap,
    /// Keymap text ready to upload to `zwp_virtual_keyboard_v1.keymap`.
    pub text: String,
}

impl LayoutKeymap {
    pub fn load(layout: &str, variant: &str) -> Result<Self> {
        let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = Keymap::new_from_names(
            &context,
            "",
            "pc105",
            layout,
            variant,
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or_else(|| anyhow!("cannot compile XKB layout '{layout}' (variant '{variant}')"))?;
        let text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
        Ok(Self { keymap, text })
    }

    /// Find an XKB key code that produces `keysym` at the given shift level.
    pub fn find_key(&self, keysym: Keysym, shift: bool) -> Option<u32> {
        let mut state = State::new(&self.keymap);
        state.update_mask(
            if shift { SHIFT_MASK } else { 0 },
            0,
            0,
            0,
            0 as LayoutIndex,
            0,
        );
        ((MIN_XKB_KEYCODE + 1)..=MAX_XKB_KEYCODE)
            .find(|&xkb_keycode| state.key_get_one_sym(Keycode::new(xkb_keycode)) == keysym)
    }

    /// Find the key that produces `keysym` by symbolic name (e.g. `a`,
    /// `Arabic_lam_alef`, `Arabic_fathatan`).
    pub fn find_keysym_name(&self, name: &str, shift: bool) -> Option<(Keysym, u32)> {
        let keysym = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
        if keysym == Keysym::new(0) {
            return None;
        }
        self.find_key(keysym, shift).map(|kc| (keysym, kc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_keymap_has_one_slot_per_character() {
        let chars: Vec<char> = "aب👩".chars().collect();
        let km = build_text_keymap(&chars).expect("keymap compiles");
        assert_eq!(km.slots.len(), 3);
        assert_eq!(km.slots[0], ('a', 2));
        assert_eq!(km.slots[2], ('👩', 4));
        assert!(km.text.contains("kibo_text"));
        assert!(km.text.to_lowercase().contains("1f469"));
    }

    #[test]
    fn text_keymap_rejects_control_characters() {
        let err = build_text_keymap(&['a', '\n']).unwrap_err().to_string();
        assert!(err.contains("control character"));
    }

    #[test]
    fn layout_keymap_finds_latin_and_arabic_keys() {
        let us = LayoutKeymap::load("us", "").expect("us layout loads");
        let (_, kc) = us.find_keysym_name("a", false).expect("'a' exists in us");
        assert!(kc > MIN_XKB_KEYCODE && kc <= MAX_XKB_KEYCODE);

        let ara = LayoutKeymap::load("ara", "").expect("ara layout loads");
        let (lam_alef, _) = ara
            .find_keysym_name("UFEFB", false)
            .expect("lam-alef key exists in ara");
        assert_eq!(lam_alef.raw(), 0x0100_FEFB);
    }
}
