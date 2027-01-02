//! Submodule of the dynamic key rows.

use super::*;

pub(crate) fn schedule_geometry(state: &Rc<RefCell<KeyboardApp>>) {
    if !state.borrow().test_io {
        return;
    }
    let st = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(150), move || {
        emit_geometry(&st, 0, None)
    });
}

/// Snapshot of the allocated key geometry, or `None` while the layout is not
/// settled. Right after a rebuild the new buttons can still have stub
/// allocations (two rows at the same point) or the window may not have grown
/// yet, which would log wrong click points.
pub(crate) fn geometry_snapshot(st: &KeyboardApp) -> Option<String> {
    if st.window.width() < 2 || st.window.height() < 2 || st.key_widgets.is_empty() {
        return None;
    }
    let width = f32::from(u16::try_from(st.window.width()).unwrap_or(u16::MAX));
    let height = f32::from(u16::try_from(st.window.height()).unwrap_or(u16::MAX));
    let mut snapshot = format!("{}x{}", st.window.width(), st.window.height());
    let mut centers: Vec<(i32, i32)> = Vec::new();
    for key in &st.key_widgets {
        let bounds = key.button.compute_bounds(&st.window)?;
        if bounds.width() < 4.0
            || bounds.height() < 4.0
            || bounds.x() < -1.0
            || bounds.y() < -1.0
            || bounds.x() + bounds.width() > width + 1.0
            || bounds.y() + bounds.height() > height + 1.0
        {
            return None;
        }
        let cx = (bounds.x() + bounds.width() / 2.0).round() as i32;
        let cy = (bounds.y() + bounds.height() / 2.0).round() as i32;
        if centers.contains(&(cx, cy)) {
            return None;
        }
        centers.push((cx, cy));
        snapshot.push_str(&format!(";{}:{}:{cx},{cy}", key.row, key.col));
    }
    Some(snapshot)
}

pub(crate) fn emit_geometry(
    state: &Rc<RefCell<KeyboardApp>>,
    attempt: u32,
    previous: Option<String>,
) {
    let snapshot = {
        let st = state.borrow();
        if st.test_io {
            geometry_snapshot(&st)
        } else {
            None
        }
    };
    // Emit only after two consecutive checks see the same valid layout.
    if snapshot.is_none() || snapshot != previous {
        if attempt < 40 {
            let st = Rc::clone(state);
            glib::timeout_add_local_once(Duration::from_millis(100), move || {
                emit_geometry(&st, attempt + 1, snapshot);
            });
        }
        return;
    }
    let st = state.borrow();
    let window = &st.window;
    let mut lines = Vec::new();
    lines.push(format!(
        "VKBD keys_begin layout={} layout_name=\"{}\" shift={} size={}x{}",
        st.layout.id().name,
        escape(&st.layout_name),
        if st.shift_active() { 1 } else { 0 },
        window.width(),
        window.height()
    ));
    lines.push(format!("VKBD page name={}", st.page().name()));
    lines.push(format!(
        "VKBD edit mode select={} terminal={}",
        if st.edit_select_mode { 1 } else { 0 },
        if st.edit_terminal_mode { 1 } else { 0 }
    ));
    for key in &st.key_widgets {
        if let Some(bounds) = key.button.compute_bounds(window) {
            let x = bounds.x() + bounds.width() / 2.0;
            let y = bounds.y() + bounds.height() / 2.0;
            let hint = match &key.hint {
                Some(hint) => format!(" hint=\"{}\"", escape(hint)),
                None => String::new(),
            };
            lines.push(format!(
                "VKBD key_geom row={} col={} label=\"{}\" x={:.0} y={:.0}{hint}",
                key.row,
                key.col,
                escape(&key.label),
                x,
                y
            ));
        }
    }
    let mut extra = Vec::new();
    let mut buttons: Vec<(&str, &Button)> = vec![
        ("mode", &st.mode_button),
        ("expand", &st.expand_button),
        ("hide", &st.hide_button),
        ("emoji", &st.emoji_button),
        ("clip", &st.clip_button),
        ("fn", &st.fn_button),
        ("edit", &st.edit_button),
        ("phone", &st.phone_button),
        ("tr", &st.translate_button),
        ("settings", &st.settings_button),
    ];
    if st.private_button.get_visible() {
        buttons.push(("private", &st.private_button));
    }
    if st.lang_button.get_visible() {
        buttons.push(("lang", &st.lang_button));
    }
    if st.style_button.get_visible() {
        buttons.push(("style", &st.style_button));
    }
    if st.quick_button.get_visible() {
        buttons.push(("quick", &st.quick_button));
    }
    if st.quick_clear_button.get_visible() {
        buttons.push(("quick_clear", &st.quick_clear_button));
    }
    if st.bubble_visible
        && let Some(popover) = st.bubble_popover.as_ref()
        && let Some((origin_x, origin_y)) = popover_origin(popover)
    {
        // Popup options live in a separate popup surface, so their bounds are
        // measured against the popover and shifted by the popup origin to
        // report keyboard-window coordinates like every other geometry item.
        for (index, button) in st.bubble_buttons.iter().enumerate() {
            if let Some(bounds) = button.compute_bounds(popover) {
                let x = origin_x + f64::from(bounds.x()) + f64::from(bounds.width()) / 2.0;
                let y = origin_y + f64::from(bounds.y()) + f64::from(bounds.height()) / 2.0;
                extra.push(format!("VKBD button name=alt{index} x={x:.0} y={y:.0}"));
            }
        }
    }
    if st.translator_open {
        for (name, button) in [
            ("tr_target", &st.translate_target),
            ("tr_source", &st.translate_source),
            ("tr_swap", &st.translate_swap),
            ("tr_run", &st.translate_run),
            ("tr_close", &st.translate_close),
        ] {
            if let Some((x, y)) = crate::ui::translate_bar::button_point_in_keyboard(&st, button) {
                extra.push(format!("VKBD button name={name} x={x:.0} y={y:.0}"));
            }
        }
    }
    for (name, button) in buttons {
        if let Some(bounds) = button.compute_bounds(window) {
            extra.push(format!(
                "VKBD button name={name} x={:.0} y={:.0}",
                bounds.x() + bounds.width() / 2.0,
                bounds.y() + bounds.height() / 2.0
            ));
        }
    }
    for (index, button) in st.suggest_buttons.iter().enumerate() {
        if button.get_visible()
            && let Some((x, y)) = crate::suggest_window::button_point_in_keyboard(&st, button)
        {
            extra.push(format!("VKBD button name=sugg{index} x={x:.0} y={y:.0}"));
        }
    }
    if let Some(bounds) = st.toolbar.compute_bounds(window) {
        extra.push(format!(
            "VKBD button name=toolbar x={:.0} y={:.0}",
            bounds.x() + bounds.width() / 2.0,
            bounds.y() + bounds.height() / 2.0
        ));
    }
    lines.extend(extra);
    lines.push("VKBD keys_end".into());
    for line in lines {
        st.emit(&line);
    }
}

/// Root content width shared with the window metrics helper.
pub(crate) use crate::window_metrics::content_width;

/// Side keys (Shift, Backspace) take 1.5 key units on a key row.
pub(crate) const SIDE_KEY_RATIO: f32 = 1.5;
/// Bottom-row punctuation width as a fraction of the keyboard content width.
const PUNCT_RATIO: f32 = 62.0 / 752.0;
/// Bottom-row outer pills (?123 and Enter) are wider than normal keys.
const SIDE_PILL_RATIO: f32 = 98.0 / 752.0;
/// How one key row is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowStyle {
    /// Gboard bottom row: punctuation, wide space bar, period, Enter.
    Bottom,
    /// Gboard letter row with Shift and/or Backspace at the ends.
    Sided { left: bool, right: bool },
    /// Gboard equal-width key grid that fills the window width.
    Grid,
    /// Natural-width keys centered in the row (non-Gboard custom layouts).
    Centered,
}

pub(crate) fn row_style(row: &[KeySpec], gboard: bool) -> RowStyle {
    let has_space = row
        .iter()
        .any(|key| matches!(&key.kind, KeyKind::Text(text) if text == " "));
    let has_enter = row
        .iter()
        .any(|key| matches!(key.kind, KeyKind::Control(ControlKey::Enter)));
    if gboard && has_space && has_enter {
        return RowStyle::Bottom;
    }
    if gboard {
        let left = matches!(row.first().map(|key| &key.kind), Some(KeyKind::Shift));
        let right = matches!(
            row.last().map(|key| &key.kind),
            Some(KeyKind::Control(ControlKey::Backspace))
        );
        if left || right {
            return RowStyle::Sided { left, right };
        }
        return RowStyle::Grid;
    }
    RowStyle::Centered
}

/// Convert `keyboard.key_width` percent into a layout multiplier.
pub(crate) fn key_scale(percent: u32) -> f32 {
    percent as f32 / 100.0
}

/// Extra width reserved for the split-keyboard center gap on a row.
fn split_extra(split_keyboard: bool, total_keys: usize) -> f32 {
    if split_keyboard && total_keys >= 4 {
        super::SPLIT_GAP_PX as f32
    } else {
        0.0
    }
}

pub(crate) fn split_gap() -> gtk::Box {
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_size_request(super::SPLIT_GAP_PX, 1);
    gap
}

/// Build one key row in the style chosen by [`row_style`].
pub(crate) fn assemble_row(
    cells: &[gtk::Widget],
    _style: RowStyle,
    key_spacing: i32,
    split_keyboard: bool,
) -> gtk::Widget {
    let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
    // GTK reads the direction of the box itself when packing children; it does
    // not inherit the LTR direction set on `rows_box` or the window. Without
    // this, every key row is packed right-to-left under a right-to-left system
    // locale, which shows the whole keyboard mirrored.
    row_box.set_direction(gtk::TextDirection::Ltr);
    row_box.set_halign(gtk::Align::Center);
    row_box.set_valign(gtk::Align::Fill);
    row_box.set_vexpand(true);
    let split = (split_keyboard && cells.len() >= 4).then_some(cells.len() / 2);
    for (index, cell) in cells.iter().enumerate() {
        if split == Some(index) {
            row_box.append(&split_gap());
        }
        row_box.append(cell);
    }
    row_box.upcast()
}

/// Relative width of a page key inside a grid row (1.0 for every normal
/// key). Icons keep a small share, titles and the search bar expand.
fn grid_key_weight(spec: &KeySpec) -> f32 {
    use crate::emoji_ui::EmojiAction;
    match &spec.kind {
        KeyKind::ClipPause | KeyKind::ClipManage => 0.65,
        KeyKind::ClipFilter => 0.9,
        KeyKind::PageTitle => 1.8,
        KeyKind::ClipPagePrev | KeyKind::ClipPageNext => 0.5,
        KeyKind::Emoji(EmojiAction::Search) => 5.3,
        KeyKind::Emoji(EmojiAction::Recent) => 0.7,
        _ => 1.0,
    }
}

/// Width of one Gboard-style key for a row of `total_keys` keys.
///
/// `content_px` is the width inside the window margins, `scale` is the
/// `keyboard.key_width` multiplier and `split` reserves the split-keyboard
/// center gap. The row always fits the keyboard at 100%; smaller values make
/// smaller keys centered in the keyboard and larger values grow the window
/// (or push the row) as requested.
#[derive(Clone, Copy)]
pub(crate) struct RowMetrics {
    pub key_spacing: i32,
    pub content_px: f32,
    pub scale: f32,
    pub split_keyboard: bool,
}

pub(crate) fn gboard_width(
    spec: &KeySpec,
    col: usize,
    row: &[KeySpec],
    style: RowStyle,
    metrics: RowMetrics,
) -> Option<i32> {
    if style == RowStyle::Centered {
        return None;
    }
    let RowMetrics {
        key_spacing,
        content_px,
        scale,
        split_keyboard,
    } = metrics;
    let gaps = row.len().saturating_sub(1) as f32 * key_spacing as f32;
    let extra = split_extra(split_keyboard, row.len());
    let target = (content_px * scale - extra).max(1.0);
    match style {
        RowStyle::Bottom => {
            let punct = (((content_px * PUNCT_RATIO) * scale).round().max(1.0)) as i32;
            let side = (((content_px * SIDE_PILL_RATIO) * scale).round().max(1.0)) as i32;
            let is_side = |index: usize, key: &KeySpec| {
                index == 0 || matches!(key.kind, KeyKind::Control(ControlKey::Enter))
            };
            if matches!(&spec.kind, KeyKind::Text(text) if text == " ") {
                let budget = (target - gaps).floor().max(1.0) as i32;
                let fixed: i32 = row
                    .iter()
                    .enumerate()
                    .filter(|(_, key)| !matches!(&key.kind, KeyKind::Text(text) if text == " "))
                    .map(|(index, key)| if is_side(index, key) { side } else { punct })
                    .sum();
                Some((budget - fixed).max(1))
            } else if is_side(col, spec) {
                Some(side)
            } else {
                Some(punct)
            }
        }
        RowStyle::Sided { left, right } => {
            let sides = usize::from(left) + usize::from(right);
            let budget = (target - gaps).floor().max(1.0) as i32;
            if sides == 0 || row.len() <= sides {
                let base = budget / row.len().max(1) as i32;
                let rem = budget % row.len().max(1) as i32;
                return Some((base + i32::from((col as i32) < rem)).max(1));
            }
            let inner = (row.len() - sides) as f32;
            let unit = budget as f32 / (inner + SIDE_KEY_RATIO * sides as f32);
            let side_width = (unit * SIDE_KEY_RATIO).round().max(1.0) as i32;
            let is_side = (col == 0 && left)
                || (col + 1 == row.len()
                    && matches!(spec.kind, KeyKind::Control(ControlKey::Backspace)));
            if is_side {
                return Some(side_width);
            }
            // Distribute the remaining whole pixels across inner keys so the
            // complete row (with gaps) always fits the keyboard width exactly.
            let inner_count = row.len() - sides;
            let remaining = (budget - side_width * sides as i32).max(inner_count as i32);
            let base = remaining / inner_count as i32;
            let rem = remaining % inner_count as i32;
            let inner_index = col.saturating_sub(usize::from(left)) as i32;
            Some((base + i32::from(inner_index < rem)).max(1))
        }
        RowStyle::Grid => {
            let n = row.len().max(1) as i32;
            let budget = (target - gaps).floor().max(1.0) as i32;
            // Page rows (clipboard header, search bar, paging) give some keys
            // a fixed-ish share: icons stay small, titles and the search bar
            // take the remaining width. Every plain grid row keeps the exact
            // equal split below.
            let weighted = row
                .iter()
                .any(|spec| (grid_key_weight(spec) - 1.0).abs() > f32::EPSILON);
            if weighted && budget >= n {
                let total: f32 = row.iter().map(grid_key_weight).sum::<f32>().max(0.01);
                let mut widths: Vec<i32> = row
                    .iter()
                    .map(|spec| {
                        (((budget as f32) * grid_key_weight(spec) / total).round() as i32).max(1)
                    })
                    .collect();
                let sum: i32 = widths.iter().sum();
                let mut diff = budget - sum;
                let step = if diff > 0 { 1 } else { -1 };
                let mut index = 0usize;
                while diff != 0 && index < row.len() * 8 {
                    let slot = index % row.len();
                    if step < 0 && widths[slot] <= 1 {
                        index += 1;
                        continue;
                    }
                    widths[slot] += step;
                    diff -= step;
                    index += 1;
                }
                return Some(widths[col]);
            }
            let base = budget / n;
            let rem = budget % n;
            Some((base + i32::from((col as i32) < rem)).max(1))
        }
        RowStyle::Centered => None,
    }
}
