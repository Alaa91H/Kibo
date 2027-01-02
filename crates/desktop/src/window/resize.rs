use super::*;

/// Content size of the keyboard for the current expanded state. Expanded uses
/// the full monitor width (small margins) and at most 40% of the screen height.
pub(crate) fn target_content_size(st: &KeyboardApp) -> (u32, u32) {
    if st.expanded {
        let monitor = monitor_rect();
        let w = (monitor.width - 16).max(320) as u32;
        // Content height: the outer window plus the root's own margins add
        // up to 16 px, so reserve that to keep the whole window within 40%
        // of the screen height.
        let margin = crate::window_metrics::WINDOW_MARGIN * 4;
        let max_h = (((f64::from(monitor.height) * 0.40).floor() as i32) - margin).max(160);
        let h = max_h.min(monitor.height.max(160)) as u32;
        (w, h)
    } else {
        (
            st.config.keyboard.window_width.max(1),
            st.config.keyboard.window_height.max(1),
        )
    }
}

/// Key height used by rows for the current expanded state: expanded rows fill
/// the fixed keyboard height (rows + toolbar + spacing), never smaller than
/// the configured key height and capped so buttons stay usable.
pub(crate) fn effective_key_height(st: &KeyboardApp, rows: i32) -> i32 {
    if !st.expanded {
        return st.config.keyboard.key_height as i32;
    }
    let (_, h) = target_content_size(st);
    let spacing = st.config.keyboard.key_spacing as i32;
    let rows = rows.clamp(1, 8);
    // Toolbar plus root margins/gaps; keeps the natural row stack inside `h`
    // so the expanded window cannot grow past 40% of the screen.
    let toolbar = 60;
    let avail = h as i32 - toolbar - (rows - 1) * spacing;
    // Expanded mode ignores the configured minimum key height: the rows must
    // shrink to fit the fixed 40% height instead of pushing the window taller.
    (avail / rows).clamp(16, 120)
}

/// Top-left for an in-place resize of the keyboard (font or size setting
/// change) that keeps the current placement rule: expanded keeps its bottom
/// centre, free mode keeps its bottom edge and clamped left edge, and fixed
/// modes recompute from the configured pin or centre.
pub(crate) fn resize_top_left(
    config: &domain::config::KeyboardConfig,
    expanded: bool,
    placed: bool,
    old: (i32, i32, i32, i32),
    new_size: (i32, i32),
    monitor: MonitorRect,
    bottom_margin: i32,
) -> (i32, i32) {
    let (old_x, old_y, old_w, old_h) = old;
    let (old_w, old_h) = (old_w.max(1), old_h.max(1));
    let (new_w, new_h) = (new_size.0.max(1), new_size.1.max(1));
    let desired = || {
        domain::placement::compute(
            &config.position_mode,
            config.position_x,
            config.position_y,
            new_w,
            new_h,
            monitor,
            bottom_margin,
        )
    };
    if !placed || old_w < 4 || old_h < 4 {
        return desired();
    }
    let left = monitor.x;
    let right = monitor.x + monitor.width;
    let top = monitor.y;
    let bottom = monitor.y + monitor.height;
    if expanded {
        let center_x = old_x + old_w / 2;
        let bottom_y = old_y + old_h;
        let x = (center_x - new_w / 2).clamp(left, (right - new_w).max(left));
        let y = (bottom_y - new_h).clamp(top, (bottom - new_h).max(top));
        return (x, y);
    }
    if config.position_mode == domain::config::POSITION_FREE {
        let bottom_edge = (bottom - bottom_margin.max(0)).max(top);
        let x = clamped_x(old_x, new_w, left, right);
        let lowest = (bottom_edge - new_h).max(top);
        let y = if old_y + old_h >= bottom_edge - 4 {
            (bottom_edge - new_h).clamp(top, lowest)
        } else {
            anchored_y(old_y, old_h, new_h, top, bottom_edge)
        };
        return (x, y);
    }
    desired()
}

/// Apply a content size to the widgets and the native window, keeping the
/// bottom-center anchor on screen. Used by the expand toggle and the corner
/// drag handles.
pub(crate) fn apply_content_size(state: &Rc<RefCell<KeyboardApp>>, width: u32, height: u32) {
    apply_content_size_at(state, width, height, None);
}

/// Apply a content size at an explicit top-left when one is given (used to
/// return a collapsed keyboard to the position it had before expanding).
pub(crate) fn apply_content_size_at(
    state: &Rc<RefCell<KeyboardApp>>,
    width: u32,
    height: u32,
    explicit: Option<(i32, i32)>,
) {
    let width_i = width.max(1) as i32;
    let height_i = height.max(1) as i32;
    let (outer_w, outer_h) = crate::window_metrics::window_outer_size(width.max(1), height.max(1));
    let (bottom, center, monitor) = {
        let st = state.borrow();
        st.root.set_size_request(width_i, height_i);
        st.translate_root.set_size_request(width_i, -1);
        let placed = st.x11_placed;
        let (x, y) = st.x11_pos;
        let old_w = st.window.width().max(1);
        let old_h = st.window.height().max(1);
        let monitor = work_rect(st.config.keyboard.above_taskbar);
        // Fixed keyboard modes (free and center) always grow from the
        // centered bottom anchor directly above the taskbar, so expanding
        // lands full width above it even after a page changed the height.
        // Custom pins keep the bottom-center of their saved position.
        let anchor = if placed
            && old_w > 1
            && old_h > 1
            && st.config.keyboard.position_mode == domain::config::POSITION_CUSTOM
        {
            (y + old_h, x + old_w / 2)
        } else {
            (
                monitor.y + monitor.height - effective_bottom_margin(&st.config.keyboard).max(0),
                monitor.x + monitor.width / 2,
            )
        };
        (anchor.0, anchor.1, monitor)
    };
    let (x, y) = if let Some((anchor_x, anchor_y)) = explicit {
        clamp_top_left(anchor_x, anchor_y, outer_w, outer_h, monitor)
    } else {
        let x = (center - outer_w / 2).clamp(
            monitor.x,
            (monitor.x + monitor.width - outer_w).max(monitor.x),
        );
        let y = (bottom - outer_h).clamp(
            monitor.y,
            (monitor.y + monitor.height - outer_h).max(monitor.y),
        );
        (x, y)
    };
    state.borrow().window.set_default_size(outer_w, outer_h);
    #[cfg(target_os = "linux")]
    {
        let mut st = state.borrow_mut();
        match st.backend {
            BackendKind::X11Xtest => {
                if let Some(xid) = st.xid {
                    let _ = x11::place_x11(xid, x, y);
                }
                st.x11_pos = (x, y);
                st.x11_placed = true;
            }
            BackendKind::WaylandVkbd => {
                let side = (x - monitor.x).max(0);
                let bottom_m = (monitor.y + monitor.height - (y + outer_h)).max(0);
                st.wayland_side = side;
                st.wayland_bottom = bottom_m;
                st.window.set_margin(Edge::Left, side);
                st.window.set_margin(Edge::Bottom, bottom_m);
            }
        }
        st.placement_serial = st.placement_serial.wrapping_add(1);
        crate::translator::sync_bar(&mut st);
        crate::suggest_window::sync_position(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut st = state.borrow_mut();
        let above = st.config.keyboard.always_on_top;
        crate::desktop::place_window(&st.window, x, y, outer_w, outer_h, above);
        st.x11_pos = (x, y);
        st.x11_placed = true;
        st.placement_serial = st.placement_serial.wrapping_add(1);
        crate::translator::sync_bar(&mut st);
        crate::suggest_window::sync_position(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    }
}

fn in_place_top_left(st: &KeyboardApp, outer_w: i32, outer_h: i32) -> (i32, i32) {
    #[cfg(target_os = "linux")]
    if st.backend == BackendKind::WaylandVkbd
        && (st.expanded || st.config.keyboard.position_mode == POSITION_FREE)
    {
        // Free and expanded Wayland keyboards are anchored by their layer-shell
        // margins; keep those margins when the size changes.
        let monitor = monitor_rect();
        let x = monitor.x + st.wayland_side;
        let y = monitor.y + monitor.height - st.wayland_bottom - outer_h;
        return clamp_top_left(x, y, outer_w, outer_h, monitor);
    }
    let monitor = work_rect(st.config.keyboard.above_taskbar);
    let old = (
        st.x11_pos.0,
        st.x11_pos.1,
        st.window.width().max(1),
        st.window.height().max(1),
    );
    resize_top_left(
        &st.config.keyboard,
        st.expanded,
        st.x11_placed,
        old,
        (outer_w, outer_h),
        monitor,
        effective_bottom_margin(&st.config.keyboard),
    )
}

#[cfg(target_os = "windows")]
fn window_actual_size(window: &gtk::ApplicationWindow) -> (i32, i32) {
    crate::desktop::native_outer_size(window).unwrap_or_else(|| (window.width(), window.height()))
}

/// True when the content's own minimum fits inside the target outer
/// rectangle; remapping cannot shrink a window whose content still needs
/// more room.
#[cfg(target_os = "windows")]
fn content_min_fits(st: &KeyboardApp, outer_w: i32, outer_h: i32) -> bool {
    let (min_w, _, _, _) = st.overlay.measure(gtk::Orientation::Horizontal, -1);
    let (min_h, _, _, _) = st.overlay.measure(gtk::Orientation::Vertical, -1);
    min_w <= outer_w + 2 && min_h <= outer_h + 2
}

/// Hide and show the window so GTK/Windows drop a stale larger minimum size,
/// then place it at the exact target rectangle.
#[cfg(target_os = "windows")]
fn remap_to_rect(state: &Rc<RefCell<KeyboardApp>>, x: i32, y: i32, outer_w: i32, outer_h: i32) {
    let (window, above) = {
        let st = state.borrow();
        (st.window.clone(), st.config.keyboard.always_on_top)
    };
    window.set_default_size(outer_w, outer_h);
    window.set_visible(false);
    crate::desktop::show_no_focus(&window, above);
    crate::desktop::place_window(&window, x, y, outer_w, outer_h, above);
    let mut st = state.borrow_mut();
    st.x11_pos = (x, y);
    st.x11_placed = true;
    st.placement_serial = st.placement_serial.wrapping_add(1);
    crate::translator::sync_bar(&mut st);
    crate::suggest_window::sync_position(&mut st);
    crate::clip_edit_panel::sync_panel(&st);
}

/// Place the keyboard at an exact content size and top-left, then check the
/// native window. Returns true when a remap was needed.
#[cfg(not(target_os = "linux"))]
fn fit_rect(
    state: &Rc<RefCell<KeyboardApp>>,
    width: u32,
    height: u32,
    pos: (i32, i32),
    allow_remap: bool,
) -> bool {
    if !state.borrow().window.is_visible() {
        return false;
    }
    apply_content_size_at(state, width, height, Some(pos));
    let _ = allow_remap;
    #[cfg(target_os = "windows")]
    {
        let (outer_w, outer_h) =
            crate::window_metrics::window_outer_size(width.max(1), height.max(1));
        let st = state.borrow();
        let (actual_w, actual_h) = window_actual_size(&st.window);
        if (actual_w > outer_w + 2 || actual_h > outer_h + 2)
            && allow_remap
            && content_min_fits(&st, outer_w, outer_h)
        {
            let (x, y) = st.x11_pos;
            drop(st);
            remap_to_rect(state, x, y, outer_w, outer_h);
            return true;
        }
    }
    false
}

/// Fit the live keyboard to its target compact or expanded size and keep its
/// position rule. Used after settings changes, drag release and reset/undo.
pub(crate) fn schedule_fit_to_target(state: &Rc<RefCell<KeyboardApp>>) {
    let generation = {
        let mut st = state.borrow_mut();
        st.size_fit_serial = st.size_fit_serial.wrapping_add(1);
        st.size_fit_serial
    };
    let deferred = Rc::clone(state);
    glib::timeout_add_local_once(Duration::from_millis(90), move || {
        if deferred.borrow().size_fit_serial != generation {
            return;
        }
        let (w, h, pos) = {
            let st = deferred.borrow();
            if st.window.width() < 4 || st.window.height() < 4 {
                return;
            }
            let (w, h) = target_content_size(&st);
            let (outer_w, outer_h) = crate::window_metrics::window_outer_size(w.max(1), h.max(1));
            let pos = in_place_top_left(&st, outer_w, outer_h);
            (w, h, pos)
        };
        #[cfg(target_os = "linux")]
        {
            apply_content_size_at(&deferred, w, h, Some(pos));
            let again = Rc::clone(&deferred);
            glib::timeout_add_local_once(Duration::from_millis(70), move || {
                {
                    let st = again.borrow();
                    if st.size_fit_serial != generation || !st.window.is_visible() {
                        return;
                    }
                }
                apply_content_size_at(&again, w, h, Some(pos));
            });
        }
        #[cfg(not(target_os = "linux"))]
        {
            let remapped = fit_rect(&deferred, w, h, pos, true);
            if remapped {
                // Re-apply the same rectangle once after the remap/map event
                // settles; the generation check drops stale passes.
                let again = Rc::clone(&deferred);
                glib::timeout_add_local_once(Duration::from_millis(70), move || {
                    if again.borrow().size_fit_serial != generation {
                        return;
                    }
                    fit_rect(&again, w, h, pos, false);
                });
            }
        }
    });
}

pub(crate) fn refresh_expand_button(st: &KeyboardApp) {
    let (icon, tip) = if st.expanded {
        (
            crate::toolbar_icons::ToolbarIcon::Collapse,
            st.strings.window_collapse,
        )
    } else {
        (
            crate::toolbar_icons::ToolbarIcon::Expand,
            st.strings.window_expand,
        )
    };
    st.expand_button
        .set_child(Some(&crate::toolbar_icons::icon_sized(icon, 24)));
    st.expand_button.set_tooltip_text(Some(tip));
    st.expand_button
        .update_property(&[gtk4::accessible::Property::Label(tip)]);
    if st.expanded {
        st.expand_button.add_css_class("vk-chip-active");
    } else {
        st.expand_button.remove_css_class("vk-chip-active");
    }
}

/// Toggle the full-width large keyboard: full monitor width and at most 40%
/// of the screen height, anchored above the configured bottom margin.
pub(crate) fn toggle_expanded(state: &Rc<RefCell<KeyboardApp>>) {
    let expanded = {
        let mut st = state.borrow_mut();
        st.size_fit_serial = st.size_fit_serial.wrapping_add(1);
        if !st.expanded {
            // Remember where the compact keyboard was so collapsing returns
            // to the same place, including a dragged free-mode position.
            st.pre_expand_pos = st.x11_placed.then_some(st.x11_pos);
            #[cfg(target_os = "linux")]
            {
                st.pre_expand_wayland = (st.backend == BackendKind::WaylandVkbd)
                    .then_some((st.wayland_side, st.wayland_bottom));
            }
        }
        st.expanded = !st.expanded;
        st.expanded
    };
    let fit_generation = state.borrow().size_fit_serial;
    let target = {
        let st = state.borrow();
        let (w, h) = target_content_size(&st);
        (w, h)
    };
    {
        let st = state.borrow();
        refresh_expand_button(&st);
    }
    if expanded {
        // Grow first, then rebuild rows at the expanded key height.
        apply_content_size(state, target.0, target.1);
        crate::rows::rebuild_rows(state);
        crate::window::schedule_fit_to_target(state);
    } else {
        // Rebuild the compact rows first so the window's natural minimum drops
        // back to the configured size, then resize and re-anchor after GTK has
        // processed the new minimum (an immediate SetWindowPos is overridden
        // by the old expanded minimum and leaves the window oversized).
        crate::rows::rebuild_rows(state);
        let deferred = Rc::clone(state);
        glib::timeout_add_local_once(std::time::Duration::from_millis(90), move || {
            {
                let st = deferred.borrow();
                // A setting change during the collapse delay bumps the fit
                // serial; still restore a saved pre-expand position, but skip
                // when another interaction (corner drag) cleared it.
                if st.expanded
                    || (st.size_fit_serial != fit_generation && st.pre_expand_pos.is_none())
                {
                    return;
                }
            }
            let (w, h, anchor, wayland_restore) = {
                let st = deferred.borrow();
                let (w, h) = target_content_size(&st);
                #[cfg(target_os = "linux")]
                let wayland_restore = (st.backend == BackendKind::WaylandVkbd)
                    .then_some(st.pre_expand_wayland)
                    .flatten();
                #[cfg(not(target_os = "linux"))]
                let wayland_restore: Option<(i32, i32)> = None;
                #[cfg(target_os = "linux")]
                let anchor = if st.backend == BackendKind::WaylandVkbd {
                    None
                } else {
                    st.pre_expand_pos
                };
                #[cfg(not(target_os = "linux"))]
                let anchor = st.pre_expand_pos;
                (w, h, anchor, wayland_restore)
            };
            apply_content_size_at(&deferred, w, h, anchor);
            #[cfg(target_os = "linux")]
            if let Some((side, bottom)) = wayland_restore {
                let mut st = deferred.borrow_mut();
                st.wayland_side = side;
                st.wayland_bottom = bottom;
                st.window.set_margin(Edge::Left, side);
                st.window.set_margin(Edge::Bottom, bottom);
                st.placement_serial = st.placement_serial.wrapping_add(1);
                crate::translator::sync_bar(&mut st);
                crate::suggest_window::sync_position(&mut st);
                crate::clip_edit_panel::sync_panel(&st);
            }
            #[cfg(not(target_os = "linux"))]
            let _ = wayland_restore;
            {
                let mut st = deferred.borrow_mut();
                st.pre_expand_pos = None;
                st.pre_expand_wayland = None;
            }
            #[cfg(not(target_os = "linux"))]
            {
                // Restore the exact pre-expand position, then verify the
                // native frame: GTK on Windows can keep the old larger minimum
                // after the rows shrink, so remap once if needed and place the
                // restored rectangle again after the map event.
                let pos = deferred.borrow().x11_pos;
                if fit_rect(&deferred, w, h, pos, true) {
                    let again = Rc::clone(&deferred);
                    glib::timeout_add_local_once(std::time::Duration::from_millis(70), move || {
                        {
                            let st = again.borrow();
                            if st.expanded || st.size_fit_serial != fit_generation {
                                return;
                            }
                        }
                        fit_rect(&again, w, h, pos, false);
                    });
                }
            }
        });
    }
    // After the expanded / collapsed layout settles, re-place the translation
    // input bar and the clipboard edit card directly above the keyboard so
    // typed text stays fully visible in the expanded window.
    let deferred = Rc::clone(state);
    glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
        let mut st = deferred.borrow_mut();
        crate::translator::sync_bar(&mut st);
        crate::clip_edit_panel::sync_panel(&st);
    });
    let st = state.borrow();
    println!(
        "VKBD keyboard expanded={} width={} height={}",
        u8::from(st.expanded),
        st.window.width(),
        st.window.height()
    );
}

/// Transparent drag handles on the two top corners: dragging outward grows the
/// keyboard around the bottom-center anchor (width and height together), capped
/// at the full monitor width and 40% of its height. Releasing saves the new
/// configured size.
pub(crate) fn wire_resize(state: &Rc<RefCell<KeyboardApp>>) {
    let overlay = state.borrow().overlay.clone();
    for left in [true, false] {
        let handle = gtk::DrawingArea::new();
        // A thin strip at the very top corner keeps the toolbar buttons below
        // it clickable while the corner stays easy to grab.
        handle.set_content_width(30);
        handle.set_content_height(12);
        handle.set_halign(if left {
            gtk::Align::Start
        } else {
            gtk::Align::End
        });
        handle.set_valign(gtk::Align::Start);
        handle.set_cursor_from_name(Some(if left { "nwse-resize" } else { "nesw-resize" }));
        handle.add_css_class("vk-resize-handle");
        overlay.add_overlay(&handle);
        let gesture = gtk::GestureDrag::new();
        gesture.set_button(1);
        let st = Rc::clone(state);
        let start = Rc::new(std::cell::Cell::new((0i32, 0i32)));
        let live = Rc::new(std::cell::Cell::new((0u32, 0u32)));
        let begin_st = Rc::clone(&st);
        let start_c = Rc::clone(&start);
        let live_begin = Rc::clone(&live);
        gesture.connect_drag_begin(move |_, _, _| {
            // A drag from expanded mode starts from the compact configured
            // size instead of saving the full-screen expanded dimensions.
            let (w, h) = {
                let mut st = begin_st.borrow_mut();
                st.size_fit_serial = st.size_fit_serial.wrapping_add(1);
                if st.expanded {
                    st.expanded = false;
                    refresh_expand_button(&st);
                }
                // A corner drag chooses its own size and position; do not reuse
                // a saved pre-expand position later.
                st.pre_expand_pos = None;
                st.pre_expand_wayland = None;
                let (w, h) = target_content_size(&st);
                (w as i32, h as i32)
            };
            start_c.set((w, h));
            live_begin.set((w.max(1) as u32, h.max(1) as u32));
        });
        let update_st = Rc::clone(&st);
        let start_c = Rc::clone(&start);
        let live_update = Rc::clone(&live);
        gesture.connect_drag_update(move |_, dx, dy| {
            let (start_w, start_h) = start_c.get();
            let monitor = monitor_rect();
            let max_w = (monitor.width - 8).max(320);
            let margin = crate::window_metrics::WINDOW_MARGIN * 2;
            // Same lower bound as the `window_height` setting, so a dragged
            // size always persists; on short screens allow the 40% cap itself
            // to become the minimum.
            let max_h = (((f64::from(monitor.height) * 0.40).floor() as i32) - margin)
                .max(domain::config::WINDOW_HEIGHT_MIN as i32);
            let min_h = domain::config::WINDOW_HEIGHT_MIN.min(max_h as u32) as i32;
            let raw_w = if left {
                start_w as f64 - 2.0 * dx
            } else {
                start_w as f64 + 2.0 * dx
            };
            let raw_h = start_h as f64 - dy;
            let new_w = (raw_w.round() as i32).clamp(320, max_w) as u32;
            let new_h = (raw_h.round() as i32).clamp(min_h, max_h) as u32;
            live_update.set((new_w, new_h));
            update_st.borrow_mut().expanded = false;
            apply_content_size(&update_st, new_w, new_h);
        });
        let end_st = Rc::clone(&st);
        let live_end = Rc::clone(&live);
        gesture.connect_drag_end(move |_, _, _| {
            let (w, h) = live_end.get();
            if w == 0 || h == 0 {
                return;
            }
            let _ = crate::settings::apply_setting(&end_st, "window_width", &w.to_string());
            let _ = crate::settings::apply_setting(&end_st, "window_height", &h.to_string());
            refresh_expand_button(&end_st.borrow());
            crate::rows::rebuild_rows(&end_st);
            crate::window::schedule_fit_to_target(&end_st);
        });
        handle.add_controller(gesture);
    }
}
