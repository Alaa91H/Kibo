//! Typing settings page.

use super::*;

pub(crate) fn typing_page(
    state: &Rc<RefCell<KeyboardApp>>,
    strings: &Strings,
    config: &domain::config::Config,
    rows: Rc<RefCell<Vec<RowEntry>>>,
) -> PageBuilder {
    let grid_state = Rc::clone(state);
    let mut typing = PageBuilder::new(SettingsPage::Typing, Rc::clone(&rows));
    typing.section(strings.settings_section_aids);
    for (title, key, active) in [
        (
            strings.settings_suggestions,
            "suggestions",
            config.keyboard.suggestions,
        ),
        (
            strings.settings_learning,
            "learning",
            config.keyboard.learning,
        ),
        (
            strings.settings_autocorrect,
            "autocorrect",
            config.keyboard.autocorrect,
        ),
        (
            strings.settings_middle_correction,
            "middle_correction",
            config.typing.middle_correction,
        ),
        (
            strings.settings_nearby_correction,
            "nearby_correction",
            config.typing.nearby_correction,
        ),
        (
            strings.settings_next_word,
            "next_word",
            config.typing.next_word,
        ),
        (
            strings.settings_grammar_hints,
            "grammar_hints",
            config.typing.grammar_hints,
        ),
    ] {
        typing.switch(&grid_state, title, key, active);
    }
    typing.section(strings.settings_section_typing);
    for (title, key, active) in [
        (
            strings.settings_double_space,
            "double_space",
            config.typing.double_space_period,
        ),
        (
            strings.settings_punctuation_spacing,
            "punctuation_spacing",
            config.typing.punctuation_spacing,
        ),
        (
            strings.settings_shortcuts,
            "shortcuts",
            config.typing.shortcuts,
        ),
        (
            strings.settings_capitalize,
            "capitalize",
            config.typing.capitalize_sentences,
        ),
    ] {
        typing.switch(&grid_state, title, key, active);
    }
    typing.section(strings.settings_snippets);
    let panel = snippet_panel(state, strings, config);
    let mut haystack = format!(
        "{} snippets snippet text expansion اختصار اختصارات عبارة عبارات نصية {} {} {} {} {} {}",
        strings.settings_snippets,
        strings.settings_snippet_trigger,
        strings.settings_snippet_text,
        strings.settings_snippet_add,
        strings.settings_snippet_remove,
        strings.settings_snippets_empty,
        strings.settings_snippets_hint
    );
    for snippet in &config.typing.snippets {
        haystack.push(' ');
        haystack.push_str(&snippet.trigger);
        haystack.push(' ');
        haystack.push_str(&snippet.text);
    }
    typing.widget_row(&panel, &haystack, false);
    typing.searchable_note(
        strings.settings_snippets_hint,
        "snippets snippet text expansion اختصار اختصارات عبارة عبارات نصية",
    );
    typing.section(strings.settings_section_apps);
    let rules = app_rule_panel(state, strings, config);
    typing.widget_row(&rules, &app_rule_panel_haystack(strings, config), false);
    typing.searchable_note(
        strings.settings_apps_hint,
        &format!(
            "apps app rules per-app application layout suggestions autocorrect learning clipboard تطبيقات تطبيق قواعد {}",
            strings.settings_apps_hint
        ),
    );

    typing
}
