//! XTest key injection for X11.
//!
//! Characters present in the active keyboard layout are sent directly with
//! their key code (plus Shift when the character is on the shifted level).
//! Characters outside the layout are sent by temporarily mapping a spare key
//! code to the Unicode keysym (the same technique xdotool uses), then
//! restoring the original mapping.

use std::collections::HashMap;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use xkbcommon::xkb::{Keysym, keysym_to_utf32};

use crate::keymap_text::XKB_EVDEV_OFFSET;

/// Default Shift_L key code used if it cannot be found in the mapping.
const DEFAULT_SHIFT_KEYCODE: u8 = 50;
/// X11 keysym for Shift_L.
const XK_SHIFT_L: u32 = 0xffe1;
/// Direct key events are flushed at least this often so the focused app gets
/// long text while it is being typed and a cancel request takes effect quickly.
const DIRECT_SYNC_EVERY: usize = 32;
/// X11 key code to XTest `detail` are the same XKB key codes.
pub struct Xtest {
    conn: RustConnection,
    root: xproto::Window,
    /// True when the XKB extension answered `UseExtension`. XKB state and
    /// map queries need it to find the active group's key symbols; without
    /// it the core mapping is read as a single group.
    xkb: bool,
}

/// Level 0 and level 1 keysyms of `group` from one XKB key symbol map.
///
/// XKB stores the keysyms of every group one after another, `width` entries
/// per group (the width is the number of levels used by the key, so it can
/// differ between keys). Out-of-range entries read as 0 (NoSymbol).
fn group_levels(syms: &[u32], width: usize, group: usize) -> (u32, u32) {
    if width == 0 {
        return (0, 0);
    }
    let offset = group.saturating_mul(width);
    let level0 = syms.get(offset).copied().unwrap_or(0);
    let level1 = syms.get(offset + 1).copied().unwrap_or(0);
    (level0, level1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayoutKey {
    keycode: u8,
    shift: bool,
}

/// Unicode code point produced by an XKB keysym (0 when the keysym is a
/// modifier, dead key, function key or other non-character key).
///
/// Layouts can use legacy keysyms (Arabic letters are `0x05d0..0x05ea`, not
/// their Unicode values), so layout symbols are matched by the text they
/// produce, not by their raw keysym value.
fn sym_codepoint(sym: u32) -> u32 {
    keysym_to_utf32(Keysym::from(sym))
}

impl Xtest {
    pub fn connect() -> Result<Self> {
        let (conn, screen_num) =
            x11rb::connect(None).context("cannot connect to the X11 display (check DISPLAY)")?;
        conn.xtest_get_version(2, 2)
            .context("cannot query XTest extension")?
            .reply()
            .map_err(|_| anyhow!("XTest extension is not available on this X server"))?;
        let root = conn
            .setup()
            .roots
            .get(screen_num)
            .ok_or_else(|| anyhow!("X screen {screen_num} does not exist"))?
            .root;
        let xkb = conn
            .xkb_use_extension(1, 0)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|reply| reply.supported);
        Ok(Self { conn, root, xkb })
    }

    fn sync(&self) -> Result<()> {
        self.conn.sync().context("X11 sync failed")?;
        Ok(())
    }

    fn fake_key(&self, press: bool, keycode: u8) -> Result<()> {
        let event = if press {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(event, keycode, 0, self.root, 0, 0, 0)?
            .check()
            .context("XTest key event failed")?;
        self.sync()
    }

    fn tap_keycode(&mut self, keycode: u8) -> Result<()> {
        self.fake_key(true, keycode)?;
        self.fake_key(false, keycode)?;
        Ok(())
    }

    /// Queue one XTest key press/release without waiting for a round trip.
    fn queue_key(&self, press: bool, keycode: u8) -> Result<()> {
        let event = if press {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(event, keycode, 0, self.root, 0, 0, 0)
            .context("XTest key event failed")?;
        Ok(())
    }

    fn queue_tap(&self, keycode: u8, shift: bool, shift_keycode: u8) -> Result<()> {
        if shift {
            self.queue_key(true, shift_keycode)?;
        }
        self.queue_key(true, keycode)?;
        self.queue_key(false, keycode)?;
        if shift {
            self.queue_key(false, shift_keycode)?;
        }
        Ok(())
    }

    /// Map every character the active XKB group can produce at level 0 or 1
    /// (Shift) to its key code, plus the Shift_L key code.
    ///
    /// The XKB key symbol map is used when the extension is available because
    /// its per-key group width is exact; the core keyboard mapping is the
    /// single-group fallback.
    fn layout_map(&self) -> Result<(HashMap<u32, LayoutKey>, u8)> {
        if self.xkb
            && let Some(map) = self.xkb_layout_map()?
        {
            return Ok(map);
        }
        self.core_layout_map()
    }

    /// Active group symbols from `XkbGetMap`; `Ok(None)` when the reply has no
    /// symbol map so the caller can use the core mapping.
    fn xkb_layout_map(&self) -> Result<Option<(HashMap<u32, LayoutKey>, u8)>> {
        let spec: xkb::DeviceSpec = xkb::ID::USE_CORE_KBD.into();
        let mut group = 0usize;
        let mut num_groups = 1usize;
        if let Ok(cookie) = self.conn.xkb_get_state(spec)
            && let Ok(state) = cookie.reply()
        {
            group = usize::from(u8::from(state.group));
        }
        if let Ok(cookie) = self.conn.xkb_get_controls(spec)
            && let Ok(controls) = cookie.reply()
        {
            num_groups = usize::from(controls.num_groups.max(1));
        }
        let reply = self
            .conn
            .xkb_get_map(
                spec,
                xkb::MapPart::KEY_SYMS,
                xkb::MapPart::from(0u16),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                xkb::VMod::from(0u16),
                0,
                0,
                0,
                0,
                0,
                0,
            )?
            .reply()
            .context("cannot read XKB key map")?;
        let Some(syms) = &reply.map.syms_rtrn else {
            return Ok(None);
        };
        let group = group.min(num_groups.saturating_sub(1));
        let mut map: HashMap<u32, LayoutKey> = HashMap::new();
        let mut shift_keycode = DEFAULT_SHIFT_KEYCODE;
        for (index, key) in syms.iter().enumerate() {
            let Ok(keycode) = u8::try_from(u16::from(reply.first_key_sym) + index as u16) else {
                continue;
            };
            let width = usize::from(key.width);
            // Shift_L is level 0 in its group; find it in any group of the key.
            let groups = key.syms.len().checked_div(width).unwrap_or(0);
            for g in 0..groups {
                if key.syms.get(g * width).copied() == Some(XK_SHIFT_L) {
                    shift_keycode = keycode;
                }
            }
            let (level0, level1) = group_levels(&key.syms, width, group);
            for (sym, shift) in [(level0, false), (level1, true)] {
                let codepoint = sym_codepoint(sym);
                if codepoint != 0 && sym != XK_SHIFT_L {
                    map.entry(codepoint).or_insert(LayoutKey { keycode, shift });
                }
            }
        }
        Ok(Some((map, shift_keycode)))
    }

    /// Single-group symbols from the core keyboard mapping (used when XKB is
    /// not available).
    fn core_layout_map(&self) -> Result<(HashMap<u32, LayoutKey>, u8)> {
        let setup = self.conn.setup();
        let min = setup.min_keycode;
        let max = setup.max_keycode;
        let count = max.saturating_sub(min).saturating_add(1);
        let reply = self
            .conn
            .get_keyboard_mapping(min, count)?
            .reply()
            .context("cannot read keyboard mapping")?;
        let per = usize::from(reply.keysyms_per_keycode);
        let mut map: HashMap<u32, LayoutKey> = HashMap::new();
        let mut shift_keycode = DEFAULT_SHIFT_KEYCODE;
        if per == 0 {
            return Ok((map, shift_keycode));
        }
        for index in 0..usize::from(count) {
            let Ok(keycode) = u8::try_from(u16::from(min) + index as u16) else {
                continue;
            };
            let base = index * per;
            if reply.keysyms.get(base).copied() == Some(XK_SHIFT_L) {
                shift_keycode = keycode;
            }
            for (level, shift) in [(0usize, false), (1usize, true)] {
                let sym = reply.keysyms.get(base + level).copied().unwrap_or(0);
                let codepoint = sym_codepoint(sym);
                if codepoint != 0 && sym != XK_SHIFT_L {
                    map.entry(codepoint).or_insert(LayoutKey { keycode, shift });
                }
            }
        }
        Ok((map, shift_keycode))
    }

    fn keyboard_mapping(&mut self, keycode: u8) -> Result<(u8, Vec<u32>)> {
        let reply = self
            .conn
            .get_keyboard_mapping(keycode, 1)?
            .reply()
            .context("cannot read keyboard mapping")?;
        Ok((reply.keysyms_per_keycode, reply.keysyms))
    }

    /// Find a key code with no symbols on any level.
    fn find_spare_keycode(&mut self) -> Result<u8> {
        let setup = self.conn.setup();
        let max = setup.max_keycode;
        let min = setup.min_keycode.max(8);
        for keycode in (min..=max).rev() {
            let (_, keysyms) = self.keyboard_mapping(keycode)?;
            if keysyms.iter().all(|sym| *sym == 0) {
                return Ok(keycode);
            }
        }
        bail!("no unused key code found for text injection");
    }

    /// Tap a raw key by evdev code (Backspace = 14, Return = 28 ...).
    pub fn tap_evdev(&mut self, evdev: u16, delay: Duration) -> Result<()> {
        let keycode = u32::from(evdev) + XKB_EVDEV_OFFSET;
        let keycode =
            u8::try_from(keycode).map_err(|_| anyhow!("key code {keycode} out of range"))?;
        sleep(delay);
        self.tap_keycode(keycode)?;
        sleep(delay);
        Ok(())
    }

    /// Hold modifiers around one key tap (Ctrl+C, Shift+Left, ...).
    pub fn tap_chord(&mut self, mods: &[crate::inject::Modifier], evdev: u16) -> Result<()> {
        let delay = Duration::from_millis(8);
        let keycode_of = |code: u16| -> Result<u8> {
            let xcode = u32::from(code) + XKB_EVDEV_OFFSET;
            u8::try_from(xcode).map_err(|_| anyhow!("key code {xcode} out of range"))
        };
        if evdev == 0 || evdev > 127 {
            bail!("evdev key code {evdev} is outside the supported range");
        }
        let key = keycode_of(evdev)?;
        let mut pressed: Vec<u8> = Vec::with_capacity(mods.len());
        for modifier in mods {
            let code = keycode_of(modifier.evdev())?;
            sleep(delay);
            self.fake_key(true, code)?;
            pressed.push(code);
        }
        sleep(delay);
        self.tap_keycode(key)?;
        for code in pressed.into_iter().rev() {
            self.fake_key(false, code)?;
        }
        sleep(delay);
        Ok(())
    }

    /// Type text with XTest.
    ///
    /// Characters the active layout already produces are sent directly with
    /// queued XTest events, flushed every `DIRECT_SYNC_EVERY` key taps so the
    /// focused app receives long text while it is typed, without remapping a
    /// key code per character. Other characters fall back to remapping a spare
    /// key code to their Unicode keysym with `delay` around the change so
    /// clients can process the mapping notice. `cancelled` is checked between
    /// key events; when it returns true the events already queued are flushed,
    /// the spare key mapping is restored and the call fails with `cancelled`.
    pub fn type_text<F: Fn() -> bool>(
        &mut self,
        text: &str,
        delay: Duration,
        cancelled: &F,
    ) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        for ch in text.chars() {
            if ch.is_control() {
                bail!(
                    "text contains control character U+{:04X}; not injected",
                    ch as u32
                );
            }
        }
        if cancelled() {
            bail!("cancelled");
        }

        let (layout, shift_keycode) = self.layout_map()?;
        let mut spare: Option<(u8, u8, Vec<u32>)> = None;

        let result = (|| -> Result<()> {
            let mut direct_pending = false;
            let mut queued_since_sync = 0usize;
            for ch in text.chars() {
                if cancelled() {
                    if direct_pending {
                        self.sync()?;
                    }
                    bail!("cancelled");
                }
                if let Some(key) = layout.get(&(ch as u32)) {
                    self.queue_tap(key.keycode, key.shift, shift_keycode)?;
                    direct_pending = true;
                    queued_since_sync += 1;
                    if queued_since_sync >= DIRECT_SYNC_EVERY {
                        self.sync()?;
                        direct_pending = false;
                        queued_since_sync = 0;
                    }
                    continue;
                }
                if direct_pending {
                    self.sync()?;
                    direct_pending = false;
                    queued_since_sync = 0;
                }
                if spare.is_none() {
                    let keycode = self.find_spare_keycode()?;
                    let (per, keysyms) = self.keyboard_mapping(keycode)?;
                    spare = Some((keycode, per, keysyms));
                }
                let (spare_code, _, _) = spare
                    .as_ref()
                    .ok_or_else(|| anyhow!("no spare key code for text injection"))?;
                let keysym = 0x0100_0000u32 | ch as u32;
                self.conn
                    .change_keyboard_mapping(1, *spare_code, 1, &[keysym])?;
                self.sync()?;
                // Give focused clients time to process MappingNotify.
                sleep(delay);
                if cancelled() {
                    bail!("cancelled");
                }
                self.queue_tap(*spare_code, false, shift_keycode)?;
                self.sync()?;
                sleep(delay);
            }
            if direct_pending {
                self.sync()?;
            }
            Ok(())
        })();

        // Always restore the original mapping, even when injection failed.
        if let Some((keycode, per, keysyms)) = spare {
            let _ = self.conn.change_keyboard_mapping(1, keycode, per, &keysyms);
            let _ = self.conn.sync();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sym_codepoint_converts_unicode_and_legacy_keysyms() {
        assert_eq!(sym_codepoint(0x61), 0x61);
        assert_eq!(sym_codepoint(0x0100_0627), 0x0627);
        assert_eq!(sym_codepoint(0x0101_F600), 0x1F600);
        // Arabic layouts use the legacy keysym range: Arabic_meem is U+0645.
        assert_eq!(sym_codepoint(0x05e5), 0x0645);
        assert_eq!(sym_codepoint(0x05d3), 0x0633);
        // Shift_L and dead keys produce no character.
        assert_eq!(sym_codepoint(XK_SHIFT_L), 0);
        assert_eq!(sym_codepoint(0), 0);
    }

    #[test]
    fn group_levels_read_the_active_group() {
        // XKB key symbol map: width 4, group 0 = us (a, A), group 1 = ara (ش, fatha).
        let syms = [0x61, 0x41, 0, 0, 0x5d4, 0x5f0, 0, 0];
        assert_eq!(group_levels(&syms, 4, 0), (0x61, 0x41));
        assert_eq!(group_levels(&syms, 4, 1), (0x5d4, 0x5f0));
        // A 2-level key: width 2, group 0 only.
        assert_eq!(group_levels(&[0x71, 0x51], 2, 0), (0x71, 0x51));
        // Missing groups and missing levels read as NoSymbol (0).
        assert_eq!(group_levels(&[0x71, 0x51], 2, 1), (0, 0));
        assert_eq!(group_levels(&[0x71], 2, 0), (0x71, 0));
        assert_eq!(group_levels(&[], 0, 0), (0, 0));
    }
}
