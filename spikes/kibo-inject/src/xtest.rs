//! XTest key injection for X11 (S1/S2/S3 on Xfce, Cinnamon, ...).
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

use crate::keymap::{LayoutKeymap, XKB_EVDEV_OFFSET};

/// X11 key code to XTest `detail` are the same XKB key codes.
pub struct Xtest {
    conn: RustConnection,
    root: xproto::Window,
}

impl Xtest {
    pub fn connect() -> Result<Self> {
        let (conn, screen_num) =
            x11rb::connect(None).context("cannot connect to the X11 display (check DISPLAY)")?;
        let reply = conn
            .xtest_get_version(2, 2)
            .context("cannot query XTest extension")?
            .reply()
            .map_err(|_| anyhow!("XTest extension is not available on this X server"))?;
        println!(
            "inject backend=xtest version={}.{}",
            reply.major_version, reply.minor_version
        );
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
        if text.chars().count() > 60 {
            bail!("XTest text injection is limited to 60 characters in this spike");
        }

        let spare = self.find_spare_keycode()?;
        let (orig_per, orig_keysyms) = self.keyboard_mapping(spare)?;
        println!("xtest spare_keycode={spare} keysyms_per_keycode={orig_per}");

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

    /// Type the raw key that produces `keysym_name` on `layout`.
    pub fn type_layout_key(
        &mut self,
        layout: &str,
        variant: &str,
        keysym_name: &str,
        shift: bool,
    ) -> Result<u32> {
        let keymap = LayoutKeymap::load(layout, variant)?;
        let (keysym, xkb_keycode) = keymap
            .find_keysym_name(keysym_name, shift)
            .ok_or_else(|| anyhow!("keysym '{keysym_name}' is not on layout '{layout}'"))?;
        if xkb_keycode > u8::MAX as u32 || xkb_keycode <= XKB_EVDEV_OFFSET {
            bail!("key code {xkb_keycode} cannot be sent through XTest");
        }
        let shift_keycode = if shift {
            let us = LayoutKeymap::load("us", "")?;
            let (_, shift_kc) = us
                .find_keysym_name("Shift_L", false)
                .ok_or_else(|| anyhow!("Shift_L is not on the us layout"))?;
            let shift_kc =
                u8::try_from(shift_kc).map_err(|_| anyhow!("Shift_L key code out of range"))?;
            self.fake_key(true, shift_kc)?;
            sleep(Duration::from_millis(40));
            Some(shift_kc)
        } else {
            None
        };
        let tap_result = self.tap_keycode(xkb_keycode as u8);
        if let Some(shift_kc) = shift_keycode {
            sleep(Duration::from_millis(40));
            self.fake_key(false, shift_kc)?;
        }
        tap_result?;
        Ok(keysym.raw())
    }
}
