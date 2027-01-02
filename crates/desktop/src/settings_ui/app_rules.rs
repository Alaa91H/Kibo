//! Per-application rules panel for the Typing settings page.
//!
//! Saved rules show as a summary row with edit and remove buttons. The form
//! below edits one app id, an optional layout and the four tri-state options
//! (default, on, off). Edit fills the form and marks which rule is being
//! changed, so saving a new rule cannot overwrite an existing one by accident.
//! Persistence lives in `crate::settings::rules`.

use super::*;
use crate::settings::RuleOptions;

fn toggle_index(value: Option<bool>) -> u32 {
    match value {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    }
}

fn toggle_value(dropdown: &DropDown) -> Option<bool> {
    match dropdown.selected() {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn toggle_label(value: Option<bool>, strings: &Strings) -> &'static str {
    match value {
        None => strings.settings_app_rule_default,
        Some(true) => strings.settings_app_rule_on,
        Some(false) => strings.settings_app_rule_off,
    }
}

fn toggle_dropdown(value: Option<bool>, title: &str, strings: &Strings) -> DropDown {
    let dropdown = DropDown::from_strings(&[
        strings.settings_app_rule_default,
        strings.settings_app_rule_on,
        strings.settings_app_rule_off,
    ]);
    dropdown.set_selected(toggle_index(value));
    dropdown.set_halign(Align::End);
    dropdown.update_property(&[gtk4::accessible::Property::Label(title)]);
    dropdown
}

fn form_label(text: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_halign(Align::Start);
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label
}

fn rule_details(rule: &domain::app_rules::AppRule, strings: &Strings) -> String {
    let mut parts = Vec::new();
    if let Some(layout) = &rule.layout {
        parts.push(format!("{}: {layout}", strings.settings_app_rule_layout));
    }
    for (title, value) in [
        (strings.settings_suggestions, rule.suggestions),
        (strings.settings_autocorrect, rule.autocorrect),
        (strings.settings_learning, rule.learning),
        (strings.settings_app_rule_clipboard, rule.clipboard),
    ] {
        if value.is_some() {
            parts.push(format!("{title}: {}", toggle_label(value, strings)));
        }
    }
    if parts.is_empty() {
        parts.push(strings.settings_app_rule_default.to_string());
    }
    parts.join(" · ")
}

fn rule_summary(rule: &domain::app_rules::AppRule, strings: &Strings) -> String {
    format!("{} — {}", rule.app, rule_details(rule, strings))
}

/// Search text for the rules panel: English and Arabic keywords plus every
/// localized label the panel renders and the saved rule summaries.
pub(super) fn app_rule_panel_haystack(
    strings: &Strings,
    config: &domain::config::Config,
) -> String {
    let mut haystack = "apps app rules per-app application layout suggestions autocorrect learning clipboard edit remove save default on off تطبيقات تطبيق قواعد التخطيط الاقتراحات التصحيح التعلم الحافظة".to_string();
    for text in [
        strings.settings_section_apps,
        strings.settings_apps_empty,
        strings.settings_apps_hint,
        strings.settings_app_rule_app,
        strings.settings_app_rule_layout,
        strings.settings_app_rule_clipboard,
        strings.settings_app_rule_save,
        strings.settings_app_rule_edit,
        strings.settings_app_rule_remove,
        strings.settings_app_rule_default,
        strings.settings_app_rule_on,
        strings.settings_app_rule_off,
        strings.settings_suggestions,
        strings.settings_autocorrect,
        strings.settings_learning,
    ] {
        haystack.push(' ');
        haystack.push_str(text);
    }
    for rule in &config.apps {
        haystack.push(' ');
        haystack.push_str(&rule_summary(rule, strings));
    }
    haystack
}

/// The widgets of the rule form, cloned into the row Edit buttons and the
/// Save handler.
#[derive(Clone)]
struct RuleControls {
    app: Entry,
    layout: Entry,
    suggestions: DropDown,
    autocorrect: DropDown,
    learning: DropDown,
    clipboard: DropDown,
}

impl RuleControls {
    fn options(&self) -> RuleOptions {
        RuleOptions {
            suggestions: toggle_value(&self.suggestions),
            autocorrect: toggle_value(&self.autocorrect),
            learning: toggle_value(&self.learning),
            clipboard: toggle_value(&self.clipboard),
        }
    }

    fn fill(&self, rule: &domain::app_rules::AppRule) {
        self.app.set_text(&rule.app);
        self.layout.set_text(rule.layout.as_deref().unwrap_or(""));
        self.suggestions
            .set_selected(toggle_index(rule.suggestions));
        self.autocorrect
            .set_selected(toggle_index(rule.autocorrect));
        self.learning.set_selected(toggle_index(rule.learning));
        self.clipboard.set_selected(toggle_index(rule.clipboard));
    }
}

/// Build the per-app rules panel for the Typing settings page.
pub(super) fn app_rule_panel(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
) -> GtkBox {
    let panel = GtkBox::new(Orientation::Vertical, 8);
    let status = inline_note("");
    // Normalized id of the rule opened with Edit, or None for a new rule.
    let editing: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let app_entry = Entry::new();
    app_entry.set_placeholder_text(Some(strings.settings_app_rule_app));
    app_entry.set_width_chars(16);
    app_entry.set_max_length(128);
    app_entry.set_halign(Align::End);
    crate::text_dir::force_ltr(&app_entry);
    app_entry.update_property(&[gtk4::accessible::Property::Label(
        strings.settings_app_rule_app,
    )]);
    let layout_entry = Entry::new();
    layout_entry.set_placeholder_text(Some(strings.settings_app_rule_layout));
    layout_entry.set_width_chars(10);
    layout_entry.set_max_length(16);
    layout_entry.set_halign(Align::End);
    crate::text_dir::force_ltr(&layout_entry);
    layout_entry.update_property(&[gtk4::accessible::Property::Label(
        strings.settings_app_rule_layout,
    )]);
    let controls = RuleControls {
        app: app_entry,
        layout: layout_entry,
        suggestions: toggle_dropdown(None, strings.settings_suggestions, strings),
        autocorrect: toggle_dropdown(None, strings.settings_autocorrect, strings),
        learning: toggle_dropdown(None, strings.settings_learning, strings),
        clipboard: toggle_dropdown(None, strings.settings_app_rule_clipboard, strings),
    };

    if config.apps.is_empty() {
        panel.append(&inline_note(strings.settings_apps_empty));
    } else {
        for rule in &config.apps {
            let row = GtkBox::new(Orientation::Horizontal, 6);
            // Keep the app id on its own line so long rule details wrap
            // cleanly in right-to-left interfaces instead of splitting a
            // label from its value in the middle of a line.
            let text = GtkBox::new(Orientation::Vertical, 2);
            text.set_halign(Align::Start);
            text.set_hexpand(true);
            let app = Label::new(Some(&rule.app));
            app.set_halign(Align::Start);
            app.set_xalign(0.0);
            let attrs = gtk::pango::AttrList::new();
            attrs.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Bold));
            app.set_attributes(Some(&attrs));
            text.append(&app);
            let summary = Label::new(Some(&rule_details(rule, strings)));
            summary.set_halign(Align::Start);
            summary.set_xalign(0.0);
            summary.set_wrap(true);
            text.append(&summary);
            row.append(&text);

            let edit = Button::new();
            edit.add_css_class("vk-row-reset");
            edit.set_child(Some(&crate::toolbar_icons::icon_sized(
                crate::toolbar_icons::ToolbarIcon::Edit,
                16,
            )));
            edit.set_tooltip_text(Some(strings.settings_app_rule_edit));
            edit.set_focus_on_click(false);
            let accessible_edit = format!("{} {}", strings.settings_app_rule_edit, rule.app);
            edit.update_property(&[gtk4::accessible::Property::Label(&accessible_edit)]);
            {
                let controls = controls.clone();
                let status = status.clone();
                let editing = Rc::clone(&editing);
                let rule = rule.clone();
                edit.connect_clicked(move |_| {
                    status.set_text("");
                    controls.fill(&rule);
                    *editing.borrow_mut() = Some(rule.app.clone());
                    controls.app.grab_focus();
                });
            }
            row.append(&edit);

            let remove = Button::new();
            remove.add_css_class("vk-row-reset");
            remove.set_child(Some(&crate::toolbar_icons::icon_sized(
                crate::toolbar_icons::ToolbarIcon::Trash,
                16,
            )));
            remove.set_tooltip_text(Some(strings.settings_app_rule_remove));
            remove.set_focus_on_click(false);
            let accessible_remove = format!("{} {}", strings.settings_app_rule_remove, rule.app);
            remove.update_property(&[gtk4::accessible::Property::Label(&accessible_remove)]);
            let st = Rc::clone(state);
            let app = rule.app.clone();
            let status_done = status.clone();
            let status_error = status.clone();
            let strings_copy = *strings;
            remove.connect_clicked(move |_| match crate::settings::remove_rule(&st, &app) {
                Ok(()) => {
                    status_done.set_text("");
                    crate::settings_ui::reopen_on_page(&st, SettingsPage::Typing.name());
                }
                Err(err) => {
                    report_editor_error(
                        &st,
                        &status_error,
                        &strings_copy,
                        "app_rule",
                        "remove",
                        &err,
                    );
                }
            });
            row.append(&remove);
            panel.append(&row);
        }
    }

    let form = gtk::Grid::new();
    form.set_row_spacing(6);
    form.set_column_spacing(12);
    form.attach(&form_label(strings.settings_app_rule_app), 0, 0, 1, 1);
    form.attach(&controls.app, 1, 0, 1, 1);
    form.attach(&form_label(strings.settings_app_rule_layout), 0, 1, 1, 1);
    form.attach(&controls.layout, 1, 1, 1, 1);
    form.attach(&form_label(strings.settings_suggestions), 0, 2, 1, 1);
    form.attach(&controls.suggestions, 1, 2, 1, 1);
    form.attach(&form_label(strings.settings_autocorrect), 0, 3, 1, 1);
    form.attach(&controls.autocorrect, 1, 3, 1, 1);
    form.attach(&form_label(strings.settings_learning), 0, 4, 1, 1);
    form.attach(&controls.learning, 1, 4, 1, 1);
    form.attach(&form_label(strings.settings_app_rule_clipboard), 0, 5, 1, 1);
    form.attach(&controls.clipboard, 1, 5, 1, 1);

    let save = Button::with_label(strings.settings_app_rule_save);
    save.set_halign(Align::End);
    save.set_focus_on_click(false);
    let submit: Rc<dyn Fn()> = {
        let st = Rc::clone(state);
        let controls = controls.clone();
        let status = status.clone();
        let editing = Rc::clone(&editing);
        let strings_copy = *strings;
        Rc::new(move || {
            let app = controls.app.text().to_string();
            let layout = controls.layout.text().to_string();
            let editing = editing.borrow().clone();
            match crate::settings::save_rule(
                &st,
                &app,
                &layout,
                controls.options(),
                editing.as_deref(),
            ) {
                Ok(()) => {
                    status.set_text("");
                    crate::settings_ui::reopen_on_page(&st, SettingsPage::Typing.name());
                }
                Err(err) => {
                    report_editor_error(&st, &status, &strings_copy, "app_rule", "save", &err);
                }
            }
        })
    };
    {
        let submit = Rc::clone(&submit);
        save.connect_clicked(move |_| submit());
    }
    {
        let submit = Rc::clone(&submit);
        controls.app.connect_activate(move |_| submit());
    }
    {
        let submit = Rc::clone(&submit);
        controls.layout.connect_activate(move |_| submit());
    }
    form.attach(&save, 1, 6, 1, 1);
    panel.append(&form);
    panel.append(&status);
    panel
}
