//! Snippet editor panel for the Typing settings page.
//!
//! Existing snippets show as `trigger → text` rows with a remove button. Two
//! entries and an Add snippet button (Enter in either entry submits) add or
//! replace a snippet. Persistence lives in `crate::settings::snippets`.

use super::*;

/// Build the snippet editor panel for the Typing settings page.
pub(super) fn snippet_panel(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
) -> GtkBox {
    let panel = GtkBox::new(Orientation::Vertical, 8);
    let status = inline_note("");
    let direction = {
        let st = state.borrow();
        crate::app::interface_direction(st.lang, st.config.keyboard.rtl_ui)
    };
    if config.typing.snippets.is_empty() {
        panel.append(&inline_note(strings.settings_snippets_empty));
    } else {
        for snippet in &config.typing.snippets {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            let label = Label::new(Some(&format!("{} → {}", snippet.trigger, snippet.text)));
            label.set_halign(Align::Start);
            label.set_xalign(0.0);
            label.set_hexpand(true);
            label.set_wrap(true);
            row.append(&label);
            let remove = Button::new();
            remove.add_css_class("vk-row-reset");
            remove.set_child(Some(&crate::toolbar_icons::icon_sized(
                crate::toolbar_icons::ToolbarIcon::Trash,
                16,
            )));
            remove.set_tooltip_text(Some(strings.settings_snippet_remove));
            remove.set_focus_on_click(false);
            let accessible = format!("{} {}", strings.settings_snippet_remove, snippet.trigger);
            remove.update_property(&[gtk4::accessible::Property::Label(&accessible)]);
            let st = Rc::clone(state);
            let trigger = snippet.trigger.clone();
            let status_done = status.clone();
            let status_error = status.clone();
            let strings_copy = *strings;
            remove.connect_clicked(
                move |_| match crate::settings::remove_snippet(&st, &trigger) {
                    Ok(()) => {
                        status_done.set_text("");
                        crate::settings_ui::reopen_on_page(&st, SettingsPage::Typing.name());
                    }
                    Err(err) => {
                        report_editor_error(
                            &st,
                            &status_error,
                            &strings_copy,
                            "snippet",
                            "remove",
                            &err,
                        );
                    }
                },
            );
            row.append(&remove);
            panel.append(&row);
        }
    }
    let add_row = GtkBox::new(Orientation::Horizontal, 8);
    let trigger_entry = Entry::new();
    trigger_entry.set_placeholder_text(Some(strings.settings_snippet_trigger));
    trigger_entry.update_property(&[gtk4::accessible::Property::Label(
        strings.settings_snippet_trigger,
    )]);
    trigger_entry.set_width_chars(14);
    trigger_entry.set_max_length(domain::snippets::MAX_TRIGGER_CHARS as i32);
    crate::text_dir::follow_direction(&trigger_entry, direction);
    let text_entry = Entry::new();
    text_entry.set_placeholder_text(Some(strings.settings_snippet_text));
    text_entry.update_property(&[gtk4::accessible::Property::Label(
        strings.settings_snippet_text,
    )]);
    text_entry.set_hexpand(true);
    text_entry.set_max_length(domain::snippets::MAX_TEXT_CHARS as i32);
    crate::text_dir::follow_direction(&text_entry, direction);
    let add_button = Button::with_label(strings.settings_snippet_add);
    add_button.set_focus_on_click(false);
    let submit: Rc<dyn Fn()> = {
        let st = Rc::clone(state);
        let trigger_entry = trigger_entry.clone();
        let text_entry = text_entry.clone();
        let status = status.clone();
        let strings_copy = *strings;
        Rc::new(move || {
            let trigger = trigger_entry.text().to_string();
            let text = text_entry.text().to_string();
            match crate::settings::add_snippet(&st, &trigger, &text) {
                Ok(()) => {
                    status.set_text("");
                    trigger_entry.set_text("");
                    text_entry.set_text("");
                    crate::settings_ui::reopen_on_page(&st, SettingsPage::Typing.name());
                }
                Err(err) => {
                    report_editor_error(&st, &status, &strings_copy, "snippet", "add", &err);
                }
            }
        })
    };
    {
        let submit = Rc::clone(&submit);
        add_button.connect_clicked(move |_| submit());
    }
    {
        let submit = Rc::clone(&submit);
        trigger_entry.connect_activate(move |_| submit());
    }
    {
        let submit = Rc::clone(&submit);
        text_entry.connect_activate(move |_| submit());
    }
    add_row.append(&trigger_entry);
    add_row.append(&text_entry);
    add_row.append(&add_button);
    panel.append(&add_row);
    panel.append(&status);
    panel
}
