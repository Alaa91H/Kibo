//! XKB keymap handling for injection.
//!
//! Two keymaps are needed:
//! * a temporary text keymap that maps spare evdev keys to arbitrary Unicode
//!   code points the active layout cannot produce (Emoji, `ß`, ...),
//! * a layout keymap (e.g. `us`) to send control keys such as Backspace and
//!   Return through `zwp_virtual_keyboard_v1`.

use anyhow::{Result, anyhow, bail};
use xkbcommon::xkb::{self, Context as XkbContext, Keymap};

/// Maximum number of code points in one generated text keymap.
/// Evdev key codes 2..=101 are used (KEY_1..KEY_SLASH): these exist on every
/// keyboard and map to XKB key codes 10..=109.
pub const MAX_TEXT_SLOTS: usize = 100;
const FIRST_EVDEV_CODE: u16 = 2;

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

/// Compile a system XKB layout and return its keymap text (for control keys).
pub fn layout_keymap_text(layout: &str, variant: &str) -> Result<String> {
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
    Ok(keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1))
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
    fn us_layout_keymap_compiles() {
        let text = layout_keymap_text("us", "").expect("us keymap");
        assert!(text.contains("xkb_keymap"));
    }

    #[test]
    fn us_layout_keymap_modifier_keys_update_state() {
        let text = layout_keymap_text("us", "").expect("us keymap");
        let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .expect("keymap parses");
        for (evdev, name) in [
            (29u16, "Control"),
            (56, "Mod1"),
            (42, "Shift"),
            (125, "Mod4"),
        ] {
            let mut state = xkb::State::new(&keymap);
            let code = xkb::Keycode::new(u32::from(evdev) + XKB_EVDEV_OFFSET);
            let _ = state.update_key(code, xkb::KeyDirection::Down);
            assert!(
                state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE),
                "evdev {evdev} must set modifier {name}"
            );
        }
    }

    #[test]
    fn us_layout_keymap_produces_control_keysyms() {
        let text = layout_keymap_text("us", "").expect("us keymap");
        let context = XkbContext::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .expect("keymap parses");
        let state = xkb::State::new(&keymap);
        for (evdev, name) in [
            (14u16, "BackSpace"),
            (15, "Tab"),
            (28, "Return"),
            (105, "Left"),
            (106, "Right"),
            (111, "Delete"),
            (103, "Up"),
            (108, "Down"),
            (102, "Home"),
            (107, "End"),
            (104, "Prior"),
            (109, "Next"),
            (1, "Escape"),
            (59, "F1"),
            (68, "F10"),
            (87, "F11"),
            (88, "F12"),
            (30, "a"),
            (46, "c"),
            (47, "v"),
            (45, "x"),
            (21, "y"),
            (44, "z"),
            (29, "Control_L"),
            (56, "Alt_L"),
            (42, "Shift_L"),
            (125, "Super_L"),
        ] {
            let code = xkb::Keycode::new(u32::from(evdev) + XKB_EVDEV_OFFSET);
            let sym = state.key_get_one_sym(code);
            let want = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
            assert_eq!(sym, want, "evdev {evdev} must produce keysym {name}");
        }
    }
}
