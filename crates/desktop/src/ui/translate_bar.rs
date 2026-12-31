use super::*;

/// Widgets of the separate translation bar window shown above the keyboard.
pub(crate) struct TranslateBar {
    pub(crate) window: ApplicationWindow,
    pub(crate) root: GtkBox,
    pub(crate) source: Button,
    pub(crate) swap: Button,
    pub(crate) target: Button,
    pub(crate) consent: Button,
    pub(crate) input: TranslateInput,
    pub(crate) focus: Button,
    pub(crate) run: Button,
    pub(crate) undo: Button,
    pub(crate) close: Button,
    pub(crate) provider: Button,
    pub(crate) provider_popover: gtk::Popover,
    pub(crate) provider_title: Label,
    pub(crate) provider_rows: Vec<Button>,
    pub(crate) provider_status: Label,
    pub(crate) provider_check: Button,
}

/// Center of a bar button in the keyboard window's coordinate space, so test
/// geometry clicks (keyboard origin + point) reach the separate bar window.
pub(crate) fn button_point_in_keyboard(
    st: &crate::app::KeyboardApp,
    button: &Button,
) -> Option<(f64, f64)> {
    let bounds = button.compute_bounds(&st.translate_window)?;
    if bounds.width() < 4.0 || bounds.height() < 4.0 {
        return None;
    }
    let local_x = f64::from(bounds.x() + bounds.width() / 2.0);
    let local_y = f64::from(bounds.y() + bounds.height() / 2.0);
    #[cfg(target_os = "linux")]
    match st.backend {
        platform::inject::BackendKind::WaylandVkbd => {
            let keyboard_w = st.window.width().max(1);
            let bar_w = st.translate_window.width().max(1);
            let bar_h = st.translate_window.height().max(1);
            let x = f64::from((keyboard_w - bar_w).max(0) / 2) + local_x;
            let y = -f64::from(crate::suggest_window::GAP_PX + bar_h) + local_y;
            Some((x, y))
        }
        platform::inject::BackendKind::X11Xtest => {
            if st.translate_pos == (i32::MIN, i32::MIN) {
                return None;
            }
            Some((
                f64::from(st.translate_pos.0 - st.x11_pos.0) + local_x,
                f64::from(st.translate_pos.1 - st.x11_pos.1) + local_y,
            ))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        if !st.translate_placed && st.translate_pos == (i32::MIN, i32::MIN) {
            return None;
        }
        Some((
            f64::from(st.translate_pos.0 - st.x11_pos.0) + local_x,
            f64::from(st.translate_pos.1 - st.x11_pos.1) + local_y,
        ))
    }
}

fn fit_label(button: &Button, max_chars: i32) {
    if let Some(label) = button
        .child()
        .and_then(|child| child.downcast::<Label>().ok())
    {
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_max_width_chars(max_chars);
    }
}

fn compact_button(label: &str, css: &str, tooltip: &str) -> Button {
    let button = Button::with_label(label);
    button.set_focus_on_click(false);
    button.set_can_focus(false);
    button.add_css_class("vk-chip");
    button.add_css_class(css);
    button.set_tooltip_text(Some(tooltip));
    fit_label(&button, 4);
    button
}

/// Build the translation bar in the Gboard-style layout: a round send button
/// beside two language pills joined by a swap arrow, a full-width rounded text
/// field with a thin accent outline, and a compact row of secondary controls
/// (typing target, provider picker, undo and close). The window is a separate,
/// non-focusable window placed directly above the keyboard so the focused app
/// keeps focus while translation keys are captured. Network translation needs
/// no consent button: it is always available.
pub(crate) fn build_translate_bar(
    application: &Application,
    strings: &Strings,
    width: u32,
) -> TranslateBar {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Kibo translate")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("vk-window");
    window.add_css_class("vk-translate-window");
    window.set_can_focus(false);
    let root = GtkBox::new(Orientation::Vertical, 6);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);
    root.set_size_request(width as i32, -1);

    // Header: every control of the bar (send, languages, typing target,
    // provider, undo and close) sits in one single top row above the field.
    let header = GtkBox::new(Orientation::Horizontal, 4);
    header.set_valign(Align::Center);
    let run = Button::with_label("→");
    run.set_focus_on_click(false);
    run.set_can_focus(false);
    run.add_css_class("vk-translate-round");
    run.set_tooltip_text(Some(strings.translate_run));
    run.set_size_request(36, 36);
    run.update_property(&[gtk::accessible::Property::Label(strings.translate_run)]);
    header.append(&run);

    let lang_group = GtkBox::new(Orientation::Horizontal, 4);
    lang_group.set_valign(Align::Center);
    lang_group.set_halign(Align::Center);
    let source = Button::with_label(strings.language_auto);
    source.set_focus_on_click(false);
    source.set_can_focus(false);
    source.add_css_class("vk-translate-pill");
    source.set_tooltip_text(Some(strings.translate_source_tooltip));
    fit_label(&source, 10);
    lang_group.append(&source);
    let swap = Button::with_label("⇄");
    swap.set_focus_on_click(false);
    swap.set_can_focus(false);
    swap.add_css_class("vk-chip");
    swap.add_css_class("vk-translate-swap");
    swap.set_tooltip_text(Some(strings.translate_swap_tooltip));
    lang_group.append(&swap);
    let target = Button::with_label("English");
    target.set_focus_on_click(false);
    target.set_can_focus(false);
    target.add_css_class("vk-translate-pill");
    target.set_tooltip_text(Some(strings.translate_language_tooltip));
    fit_label(&target, 10);
    lang_group.append(&target);
    header.append(&lang_group);
    root.append(&header);

    // Consent widget stays constructed for wiring compatibility but is never
    // shown: translation works automatically without an approval prompt.
    let consent = Button::with_label(strings.translate_consent);
    consent.set_focus_on_click(false);
    consent.set_can_focus(false);
    consent.add_css_class("vk-consent");
    consent.set_tooltip_text(Some(strings.translate_consent_hint));
    consent.set_visible(false);

    // Full-width rounded text field (the custom caret-drawing input widget
    // draws its own outline and placeholder).
    let input = TranslateInput::new(strings.translate_placeholder);
    root.append(&input.area);

    // The remaining controls join the same top row (no second control row).
    let focus = compact_button(
        strings.translate_input_translation,
        "vk-translate-meta-chip",
        strings.translate_input_tooltip,
    );
    fit_label(&focus, 7);
    header.append(&focus);
    let provider = compact_button(
        "MyMemory ▾",
        "vk-translate-meta-chip",
        strings.translate_provider,
    );
    fit_label(&provider, 8);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let provider_popover = gtk::Popover::new();
    provider_popover.add_css_class("vk-provider-popover");
    // The bar window cannot take focus, so an autohiding popover would close
    // as soon as its grab is refused. It stays open until the user picks a
    // provider, presses the button again, or clicks another bar button.
    provider_popover.set_has_arrow(false);
    provider_popover.set_autohide(false);
    provider_popover.set_focusable(false);
    provider_popover.set_can_focus(false);
    provider_popover.set_position(gtk::PositionType::Top);
    provider_popover.set_parent(&provider);
    let provider_box = GtkBox::new(Orientation::Vertical, 1);
    provider_box.set_margin_top(2);
    provider_box.set_margin_bottom(2);
    provider_box.set_margin_start(2);
    provider_box.set_margin_end(2);
    let provider_title = Label::new(Some(strings.translate_provider));
    provider_title.add_css_class("vk-provider-title");
    provider_title.set_halign(Align::Start);
    provider_box.append(&provider_title);
    let provider_grid = gtk::Grid::new();
    provider_grid.set_column_spacing(2);
    provider_grid.set_row_spacing(1);
    provider_grid.set_column_homogeneous(true);
    provider_grid.set_hexpand(true);
    let mut provider_rows = Vec::new();
    for (index, info) in domain::translate::PROVIDERS.iter().enumerate() {
        let row = Button::with_label(info.name);
        row.set_focus_on_click(false);
        row.set_can_focus(false);
        row.add_css_class("vk-provider-row");
        row.set_halign(Align::Fill);
        provider_grid.attach(&row, (index % 2) as i32, (index / 2) as i32, 1, 1);
        provider_rows.push(row);
    }
    provider_box.append(&provider_grid);
    let provider_status = Label::new(Some(""));
    provider_status.add_css_class("vk-provider-status");
    provider_status.set_halign(Align::Start);
    provider_status.set_xalign(0.0);
    provider_status.set_wrap(true);
    provider_status.set_max_width_chars(36);
    provider_box.append(&provider_status);
    let provider_check = Button::with_label(strings.translate_provider_check);
    provider_check.set_focus_on_click(false);
    provider_check.set_can_focus(false);
    provider_check.add_css_class("vk-chip");
    provider_check.set_halign(Align::Start);
    provider_box.append(&provider_check);
    provider_popover.set_child(Some(&provider_box));
    header.append(&provider);
    let undo = compact_button("↶", "vk-translate-ghost", strings.translate_undo_tooltip);
    header.append(&undo);
    let close = compact_button("✕", "vk-translate-ghost", strings.translate_close);
    header.append(&close);

    window.set_child(Some(&root));
    TranslateBar {
        window,
        root,
        source,
        swap,
        target,
        consent,
        input,
        focus,
        run,
        undo,
        close,
        provider,
        provider_popover,
        provider_title,
        provider_rows,
        provider_status,
        provider_check,
    }
}
