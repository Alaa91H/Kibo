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
        ("emoji", &st.emoji_button),
        ("clip", &st.clip_button),
        ("fn", &st.fn_button),
        ("edit", &st.edit_button),
        ("phone", &st.phone_button),
        ("tr", &st.translate_button),
        ("settings", &st.settings_button),
    ];
    if st.lang_button.get_visible() {
        buttons.push(("lang", &st.lang_button));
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
        buttons.push(("tr_target", &st.translate_target));
        buttons.push(("tr_source", &st.translate_source));
        buttons.push(("tr_swap", &st.translate_swap));
        buttons.push(("tr_run", &st.translate_run));
        buttons.push(("tr_close", &st.translate_close));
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

/// Side keys (Shift, Backspace) take 1.5 key units on a Gboard-style row.
pub(crate) const SIDE_KEY_RATIO: f32 = 1.5;
/// Width of the punctuation and period keys in the bottom row.
pub(crate) const PUNCT_KEY_WIDTH: i32 = 62;
/// Width of the Enter key in the bottom row.
pub(crate) const ENTER_KEY_WIDTH: i32 = 82;

/// Content width of the window (768 px minus the two 8 px side margins).
pub(crate) const ROW_WIDTH_PX: f32 = 752.0;

/// How one key row is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowStyle {
    /// Gboard bottom row: punctuation, wide space bar, period, Enter.
    Bottom,
    /// Gboard letter row with Shift and/or Backspace at the ends.
    Sided { left: bool, right: bool },
    /// Gboard equal-width key grid that fills the window width.
    Grid,
    /// Natural-width keys centered in the row (emoji, clipboard, panels).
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
    // Clipboard controls (including the page controls) use their natural
    // widths instead of an equal-width grid: seven equal keys with long
    // labels would otherwise push the keyboard wider than the screen.
    if gboard
        && row.iter().any(|key| {
            matches!(
                key.kind,
                KeyKind::ClipPause
                    | KeyKind::ClipClear
                    | KeyKind::ClipManage
                    | KeyKind::ClipFilter
                    | KeyKind::ClipPagePrev
                    | KeyKind::ClipPageIndicator
                    | KeyKind::ClipPageNext
            )
        })
    {
        return RowStyle::Centered;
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

/// True when `row` is the staggered second letter row: all plain text keys and
/// one key shorter than a plain previous row. Returns the inset in pixels.
pub(crate) fn stagger_inset(row: &[KeySpec], prev: Option<&[KeySpec]>) -> Option<i32> {
    let plain = |keys: &[KeySpec]| {
        !keys.is_empty()
            && keys
                .iter()
                .all(|key| matches!(key.kind, KeyKind::Text(_)) && key.label != " ")
    };
    if !plain(row) {
        return None;
    }
    let prev = prev?;
    if !plain(prev) || prev.len() != row.len() + 1 {
        return None;
    }
    Some((ROW_WIDTH_PX / prev.len() as f32 / 2.0).round() as i32)
}

pub(crate) fn split_gap() -> gtk::Box {
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_size_request(SPLIT_GAP_PX, 1);
    gap
}

/// Equal-width cells that share the width they are given.
pub(crate) fn filled_cells(cells: &[gtk::Widget], key_spacing: i32) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
    row.set_homogeneous(true);
    for cell in cells {
        cell.set_hexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        row.append(cell);
    }
    row
}

/// Two clusters around the split-keyboard center gap.
pub(crate) fn split_fill(cells: &[gtk::Widget], split: usize, key_spacing: i32) -> gtk::Widget {
    let left = filled_cells(&cells[..split], key_spacing);
    let right = filled_cells(&cells[split..], key_spacing);
    left.set_hexpand(true);
    right.set_hexpand(true);
    let outer = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
    outer.set_halign(gtk::Align::Fill);
    outer.set_hexpand(true);
    outer.append(&left);
    outer.append(&split_gap());
    outer.append(&right);
    outer.upcast()
}

/// Cells that fill the available width; with a split keyboard they form two
/// equal halves around the center gap.
pub(crate) fn fill_area(
    cells: &[gtk::Widget],
    key_spacing: i32,
    split_keyboard: bool,
) -> gtk::Widget {
    if split_keyboard && cells.len() >= 4 {
        split_fill(cells, cells.len() / 2, key_spacing)
    } else {
        filled_cells(cells, key_spacing).upcast()
    }
}

/// Build one key row in the style chosen by [`row_style`].
pub(crate) fn assemble_row(
    row: &[KeySpec],
    cells: &[gtk::Widget],
    style: RowStyle,
    key_spacing: i32,
    split_keyboard: bool,
) -> gtk::Widget {
    match style {
        RowStyle::Centered => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Center);
            let split = (split_keyboard && cells.len() >= 4).then_some(cells.len() / 2);
            for (index, cell) in cells.iter().enumerate() {
                if split == Some(index) {
                    row_box.append(&split_gap());
                }
                row_box.append(cell);
            }
            row_box.upcast()
        }
        RowStyle::Grid => fill_area(cells, key_spacing, split_keyboard),
        RowStyle::Bottom => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Fill);
            row_box.set_hexpand(true);
            let space = row
                .iter()
                .position(|key| matches!(&key.kind, KeyKind::Text(text) if text == " "));
            for (index, cell) in cells.iter().enumerate() {
                if Some(index) == space {
                    cell.set_hexpand(true);
                    cell.set_halign(gtk::Align::Fill);
                }
                row_box.append(cell);
            }
            row_box.upcast()
        }
        RowStyle::Sided { left, right } => {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, key_spacing);
            row_box.set_halign(gtk::Align::Fill);
            row_box.set_hexpand(true);
            let start = usize::from(left);
            let end = cells.len().saturating_sub(usize::from(right));
            if left && let Some(cell) = cells.first() {
                cell.set_valign(gtk::Align::Fill);
                row_box.append(cell);
            }
            let inner = cells.get(start..end).unwrap_or(&[]);
            if !inner.is_empty() {
                let middle = fill_area(inner, key_spacing, split_keyboard);
                middle.set_hexpand(true);
                row_box.append(&middle);
            }
            if right && let Some(cell) = cells.last() {
                cell.set_valign(gtk::Align::Fill);
                row_box.append(cell);
            }
            row_box.upcast()
        }
    }
}

/// Width available to the keys of one row after the gaps between them.
pub(crate) fn row_budget(total_keys: usize, key_spacing: i32) -> f32 {
    ROW_WIDTH_PX - total_keys.saturating_sub(1) as f32 * key_spacing as f32
}

/// Width of one side key (Shift/Backspace), solved from the row budget so
/// side keys take 1.5 key units and the inner keys share the remainder. The
/// two side keys of the 13-key Arabic home row and of the 9-key English row
/// both leave the inner keys above the 48 px minimum key width.
pub(crate) fn side_key_width(total_keys: usize, sides: usize, key_spacing: i32) -> i32 {
    if sides == 0 || total_keys <= sides {
        return 0;
    }
    let inner = (total_keys - sides) as f32;
    let width = row_budget(total_keys, key_spacing) * SIDE_KEY_RATIO
        / (inner + SIDE_KEY_RATIO * sides as f32);
    width.floor().max(0.0) as i32
}

/// Width of a Gboard-style key, or `None` when the row layout decides.
pub(crate) fn gboard_width(
    spec: &KeySpec,
    col: usize,
    row: &[KeySpec],
    style: RowStyle,
    key_spacing: i32,
) -> Option<i32> {
    match style {
        RowStyle::Bottom => match &spec.kind {
            KeyKind::Control(ControlKey::Enter) => Some(ENTER_KEY_WIDTH),
            KeyKind::Text(text) if text == " " => None,
            _ => Some(PUNCT_KEY_WIDTH),
        },
        RowStyle::Sided { left, right } => {
            let sides = usize::from(left) + usize::from(right);
            let side = side_key_width(row.len(), sides, key_spacing);
            let left_key = col == 0 && matches!(spec.kind, KeyKind::Shift);
            let right_key = col + 1 == row.len()
                && matches!(spec.kind, KeyKind::Control(ControlKey::Backspace));
            (left_key || right_key).then_some(side)
        }
        RowStyle::Grid | RowStyle::Centered => None,
    }
}
