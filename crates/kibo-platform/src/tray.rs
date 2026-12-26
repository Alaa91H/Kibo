//! System tray icon through `StatusNotifierItem` (`ksni`, TR-01).

use std::sync::mpsc;

use ksni::blocking::TrayMethods as _;
use ksni::menu::StandardItem;
use ksni::{Category, Icon, MenuItem, Status, ToolTip, Tray};

/// Commands sent from the tray to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Toggle,
    Quit,
}

pub struct KiboTray {
    tx: mpsc::Sender<TrayCommand>,
    code: String,
}

impl Tray for KiboTray {
    fn id(&self) -> String {
        "io.github.alaa91h.Kibo".into()
    }

    fn title(&self) -> String {
        "Kibo".into()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn icon_name(&self) -> String {
        "input-keyboard-symbolic".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![render_code_icon(&self.code)]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: "input-keyboard-symbolic".into(),
            icon_pixmap: vec![render_code_icon(&self.code)],
            title: "Kibo".into(),
            description: "لوحة مفاتيح ذكية · Kibo virtual keyboard".into(),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        let _ = self.tx.send(TrayCommand::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "إظهار / إخفاء Kibo".into(),
                activate: Box::new(|tray: &mut Self, _| {
                    let _ = tray.tx.send(TrayCommand::Toggle);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "خروج".into(),
                icon_name: "application-exit-symbolic".into(),
                activate: Box::new(|tray: &mut Self, _| {
                    let _ = tray.tx.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Register the tray item. Returns `false` when no StatusNotifierWatcher or
/// host is available (the caller shows this state, TR-05).
pub fn spawn(tx: mpsc::Sender<TrayCommand>, code: String) -> bool {
    match (KiboTray { tx, code }).spawn() {
        Ok(handle) => {
            // The tray lives for the whole process lifetime.
            std::mem::forget(handle);
            true
        }
        Err(ksni::Error::NoWatcher) | Err(ksni::Error::NoHost) => false,
        Err(err) => {
            eprintln!("kibo: tray unavailable: {err}");
            false
        }
    }
}

const GLYPH_W: usize = 5;
const GLYPH_H: usize = 7;

// 5x7 glyphs, one bit per pixel, MSB = leftmost column.
fn glyph(ch: char) -> Option<[u8; GLYPH_H]> {
    match ch {
        'A' => Some([
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ]),
        'D' => Some([
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ]),
        'E' => Some([
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ]),
        'F' => Some([
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ]),
        'H' => Some([
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ]),
        'N' => Some([
            0b10001, 0b11001, 0b10101, 0b10101, 0b10011, 0b10001, 0b10001,
        ]),
        'R' => Some([
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ]),
        'S' => Some([
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ]),
        'Z' => Some([
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ]),
        _ => None,
    }
}

/// Render a two-letter layout code into a 22x22 ARGB32 icon.
pub fn render_code_icon(code: &str) -> Icon {
    const SIZE: usize = 22;
    const ACCENT: [u8; 4] = [0xFF, 0x1E, 0x88, 0xE5];
    const GLYPH: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    const CLEAR: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

    let mut pixels = vec![CLEAR; SIZE * SIZE];
    let (rows, _) = pixels.as_chunks_mut::<SIZE>();
    for (y, row) in rows.iter_mut().enumerate() {
        for (x, px) in row.iter_mut().enumerate() {
            let corner = (x == 0 || x == SIZE - 1) && (y == 0 || y == SIZE - 1);
            if !corner {
                *px = ACCENT;
            }
        }
    }

    let chars: Vec<char> = code.chars().take(2).collect();
    let total_w = chars.len() * GLYPH_W + (chars.len().saturating_sub(1)) * 2;
    let start_x = (SIZE - total_w) / 2;
    let start_y = (SIZE - GLYPH_H) / 2;
    for (i, ch) in chars.iter().enumerate() {
        let Some(bits) = glyph(ch.to_ascii_uppercase()) else {
            continue;
        };
        let ox = start_x + i * (GLYPH_W + 2);
        for (gy, row_bits) in bits.iter().enumerate() {
            for gx in 0..GLYPH_W {
                if row_bits & (1 << (GLYPH_W - 1 - gx)) != 0 {
                    pixels[(start_y + gy) * SIZE + ox + gx] = GLYPH;
                }
            }
        }
    }

    let data = pixels.into_iter().flatten().collect();
    Icon {
        width: SIZE as i32,
        height: SIZE as i32,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_argb_pixmap_of_expected_size() {
        let icon = render_code_icon("AR");
        assert_eq!(icon.width, 22);
        assert_eq!(icon.height, 22);
        assert_eq!(icon.data.len(), 22 * 22 * 4);
        assert!(
            icon.data
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px == &[0xFF, 0xFF, 0xFF, 0xFF])
        );
    }
}
