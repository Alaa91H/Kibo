//! XTest key injection for X11.
//!
//! Layout keys are sent directly. Characters outside the layout are sent by
//! temporarily mapping a spare key code to the Unicode keysym (the same
//! technique xdotool uses), then restoring the original mapping.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::keymap_text::XKB_EVDEV_OFFSET;

/// X11 key code to XTest `detail` are the same XKB key codes.
pub struct Xtest {
    conn: RustConnection,
    root: xproto::Window,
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
        Ok(Self { conn, root })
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

    /// Inject arbitrary text, one Unicode keysym per character.
    pub fn type_text(&mut self, text: &str, delay: Duration) -> Result<()> {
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

        let spare = self.find_spare_keycode()?;
        let (orig_per, orig_keysyms) = self.keyboard_mapping(spare)?;

        let result = (|| -> Result<()> {
            for ch in text.chars() {
                let keysym = 0x0100_0000u32 | ch as u32;
                self.conn.change_keyboard_mapping(1, spare, 1, &[keysym])?;
                self.sync()?;
                // Give focused clients time to process MappingNotify.
                sleep(delay);
                self.tap_keycode(spare)?;
                sleep(delay);
            }
            Ok(())
        })();

        // Always restore the original mapping, even when injection failed.
        let _ = self
            .conn
            .change_keyboard_mapping(1, spare, orig_per, &orig_keysyms);
        let _ = self.conn.sync();
        result
    }
}
