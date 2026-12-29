use super::*;

/// Widgets of the separate translation bar window shown above the keyboard.
pub(crate) struct TranslateBar {
    pub(crate) window: ApplicationWindow,
    pub(crate) source: Button,
    pub(crate) swap: Button,
    pub(crate) target: Button,
    pub(crate) consent: Button,
    pub(crate) entry: gtk::Entry,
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

/// Build the translation bar: one row of language and action controls and a
/// wide text box below it, styled like Gboard's translation bar. The window is
/// a separate, non-focusable window placed directly above the keyboard so the
/// focused app keeps focus and typed keys are captured by the keyboard.
pub(crate) fn build_translate_bar(application: &Application, strings: &Strings) -> TranslateBar {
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
    root.set_size_request(768, -1);

    let header = GtkBox::new(Orientation::Horizontal, 6);
    let source = Button::with_label(&format!("{} →", strings.language_auto));
    source.set_focus_on_click(false);
    source.set_can_focus(false);
    source.set_size_request(148, -1);
    source.add_css_class("vk-translate-target");
    source.set_tooltip_text(Some(strings.translate_source_tooltip));
    header.append(&source);
    let swap = Button::with_label("⇄");
    swap.set_focus_on_click(false);
    swap.set_can_focus(false);
    swap.add_css_class("vk-chip");
    swap.set_tooltip_text(Some(strings.translate_swap_tooltip));
    header.append(&swap);
    let target = Button::with_label("→ EN");
    target.set_focus_on_click(false);
    target.set_can_focus(false);
    target.set_size_request(92, -1);
    target.add_css_class("vk-translate-target");
    target.set_tooltip_text(Some(strings.translate_language_tooltip));
    header.append(&target);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let consent = Button::with_label(strings.translate_consent);
    consent.set_focus_on_click(false);
    consent.set_can_focus(false);
    consent.add_css_class("vk-chip");
    consent.add_css_class("vk-consent");
    consent.set_tooltip_text(Some(strings.translate_consent_hint));
    consent.set_visible(false);
    header.append(&consent);
    let run = Button::with_label(strings.translate_run);
    run.set_focus_on_click(false);
    run.set_can_focus(false);
    run.add_css_class("vk-chip");
    run.add_css_class("vk-translate-run");
    header.append(&run);
    let undo = Button::with_label("↶");
    undo.set_focus_on_click(false);
    undo.set_can_focus(false);
    undo.add_css_class("vk-chip");
    undo.set_tooltip_text(Some(strings.translate_undo_tooltip));
    header.append(&undo);
    let close = Button::with_label("✕");
    close.set_focus_on_click(false);
    close.set_can_focus(false);
    close.add_css_class("vk-chip");
    close.set_tooltip_text(Some(strings.translate_close));
    header.append(&close);
    root.append(&header);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(strings.translate_placeholder));
    entry.set_editable(false);
    entry.set_can_focus(false);
    entry.set_focus_on_click(false);
    entry.set_can_target(false);
    entry.set_hexpand(true);
    entry.add_css_class("vk-translate-entry");

    // Provider row: the text box keeps most of the width and a compact button
    // beside it opens the provider picker and availability check.
    let entry_row = GtkBox::new(Orientation::Horizontal, 6);
    entry_row.append(&entry);
    let provider = Button::with_label("MyMemory ▾");
    provider.set_focus_on_click(false);
    provider.set_can_focus(false);
    provider.set_size_request(128, -1);
    provider.add_css_class("vk-translate-target");
    provider.set_tooltip_text(Some(strings.translate_provider));
    let provider_popover = gtk::Popover::new();
    provider_popover.add_css_class("vk-provider-popover");
    // The bar window cannot take focus, so an autohiding popover would close
    // as soon as its grab is refused. It stays open until the user picks a
    // provider, presses the button again, or clicks another bar button.
    provider_popover.set_has_arrow(false);
    provider_popover.set_autohide(false);
    provider_popover.set_focusable(false);
    provider_popover.set_can_focus(false);
    provider_popover.set_position(gtk::PositionType::Bottom);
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
    // Two columns keep twelve providers compact enough to fit above the
    // keyboard together with the status line and check button.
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
    entry_row.append(&provider);
    root.append(&entry_row);
    window.set_child(Some(&root));
    TranslateBar {
        window,
        source,
        swap,
        target,
        consent,
        entry,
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
