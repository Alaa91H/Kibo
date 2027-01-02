//! Kibo spike tray item: StatusNotifierItem via `ksni`.
//!
//! The icon is a 22x22 ARGB pixmap with a two-letter source code drawn from a
//! built-in 5x7 bitmap font. Real Kibo will render the source symbol (AR, EN,
//! DE, 中) with Pango/cairo; this spike only proves the SNI transport.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Category, Icon, MenuItem, Status, ToolTip, Tray};

pub struct Source {
    pub code: &'static str,
    pub name: &'static str,
    pub layout: &'static str,
    pub ime: &'static str,
}

/// Spike data standing in for the system input-source list (IN-01..IN-06 are
/// not part of S8). The layout codes are real xkeyboard-config layout names.
pub const SOURCES: [Source; 4] = [
    Source {
        code: "AR",
        name: "العربية",
        layout: "ara",
        ime: "—",
    },
    Source {
        code: "EN",
        name: "English",
        layout: "us",
        ime: "—",
    },
    Source {
        code: "DE",
        name: "Deutsch",
        layout: "de",
        ime: "—",
    },
    Source {
        code: "ZH",
        name: "中文",
        layout: "pinyin",
        ime: "Pinyin",
    },
];

pub struct SpikeTray {
    pub source_idx: usize,
    pub visible: bool,
    pub full_mode: bool,
    quit: Arc<AtomicBool>,
    event_log: Option<PathBuf>,
}

impl SpikeTray {
    pub fn new(quit: Arc<AtomicBool>, event_log: Option<PathBuf>) -> Self {
        Self {
            source_idx: 0,
            visible: true,
            full_mode: false,
            quit,
            event_log,
        }
    }

    fn source(&self) -> &Source {
        &SOURCES[self.source_idx]
    }

    fn log_event(&self, kind: &str, detail: &str) {
        let line = format!("event kind={kind} {detail}");
        eprintln!("{line}");
        if let Some(path) = &self.event_log {
            match std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                Ok(mut file) => {
                    if let Err(err) = writeln!(file, "{line}") {
                        eprintln!("event-log: write failed: {err}");
                    }
                }
                Err(err) => eprintln!("event-log: open {} failed: {err}", path.display()),
            }
        }
    }
}

impl Tray for SpikeTray {
    fn id(&self) -> String {
        "overlay-spike".into()
    }

    fn title(&self) -> String {
        let base = format!("Keyboard — {} ({})", self.source().name, self.source().layout);
        if self.visible {
            base
        } else {
            format!("{base} · مخفي")
        }
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn icon_name(&self) -> String {
        // Fallback when a host prefers themed icons over the pixmap.
        "input-keyboard-symbolic".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![render_code_icon(self.source().code)]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: String::new(),
            icon_pixmap: Vec::new(),
            title: self.title(),
            description: format!(
                "لوحة مفاتيح ذكية · التخطيط: {} · محرك الإدخال: {}",
                self.source().layout,
                self.source().ime
            ),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.visible = !self.visible;
        let detail = format!("visible={}", self.visible);
        self.log_event("activate", &detail);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.log_event("secondary_activate", "");
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = Vec::new();
        items.push(
            StandardItem {
                label: if self.visible {
                    "إخفاء لوحة المفاتيح".into()
                } else {
                    "إظهار لوحة المفاتيح".into()
                },
                activate: Box::new(|tray: &mut Self, _| {
                    tray.visible = !tray.visible;
                    let detail = format!("visible={}", tray.visible);
                    tray.log_event("show_hide", &detail);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: format!(
                    "الوضع: {}",
                    if self.full_mode {
                        "كامل"
                    } else {
                        "مصغّر"
                    }
                ),
                activate: Box::new(|tray: &mut Self, _| {
                    tray.full_mode = !tray.full_mode;
                    let detail = format!("full_mode={}", tray.full_mode);
                    tray.log_event("mode", &detail);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        for (idx, source) in SOURCES.iter().enumerate() {
            items.push(
                CheckmarkItem {
                    label: format!("{} — {}", source.code, source.name),
                    checked: idx == self.source_idx,
                    activate: Box::new(move |tray: &mut Self, _| {
                        tray.source_idx = idx;
                        let detail = format!("source={}", SOURCES[idx].code);
                        tray.log_event("select_source", &detail);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            StandardItem {
                label: "المصدر التالي".into(),
                activate: Box::new(|tray: &mut Self, _| {
                    let next = (tray.source_idx + 1) % SOURCES.len();
                    tray.source_idx = next;
                    let detail = format!("source={}", SOURCES[next].code);
                    tray.log_event("next_source", &detail);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "الإعدادات…".into(),
                icon_name: "preferences-system-symbolic".into(),
                activate: Box::new(|tray: &mut Self, _| tray.log_event("settings", "")),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "خروج".into(),
                icon_name: "application-exit-symbolic".into(),
                activate: Box::new(|tray: &mut Self, _| {
                    tray.log_event("quit", "");
                    tray.quit.store(true, Ordering::Relaxed);
                }),
                ..Default::default()
            }
            .into(),
        );
        items
    }

    fn tray_unavailable(&self, reason: ksni::Error) -> bool {
        self.log_event("unavailable", &format!("reason={reason}"));
        true
    }

    fn tray_available(&self) {
        self.log_event("available", "");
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
        'H' => Some([
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ]),
        'N' => Some([
            0b10001, 0b11001, 0b10101, 0b10101, 0b10011, 0b10001, 0b10001,
        ]),
        'R' => Some([
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ]),
        'Z' => Some([
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ]),
        _ => None,
    }
}

/// Render a two-letter source code into a 22x22 ARGB32 (network byte order)
/// icon: accent background rounded by one transparent corner pixel, white
/// glyphs. Hosts scale the pixmap to their panel size.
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
        assert!(
            icon.data
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px == &[0xFF, 0x1E, 0x88, 0xE5])
        );
    }

    #[test]
    fn tooltip_names_layout_and_ime() {
        let tray = SpikeTray::new(Arc::new(AtomicBool::new(false)), None);
        let tip = tray.tool_tip();
        assert!(tip.title.contains("Keyboard"));
        assert!(tip.description.contains("ara"));
        assert_eq!(tray.icon_pixmap().len(), 1);
    }
}
