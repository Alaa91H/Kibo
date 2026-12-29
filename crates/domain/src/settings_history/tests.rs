use super::*;

#[test]
fn history_is_lifo_and_empty_pop_returns_none() {
    let mut history = SettingsHistory::new();
    assert!(history.is_empty());
    assert!(history.pop().is_none());
    let first = Config::default();
    let second = Config {
        keyboard: crate::config::KeyboardConfig {
            font_size: 21,
            ..first.keyboard.clone()
        },
        ..first.clone()
    };
    history.push(first.clone());
    history.push(second.clone());
    assert_eq!(history.len(), 2);
    assert_eq!(history.pop(), Some(second));
    assert_eq!(history.pop(), Some(first));
    assert!(history.pop().is_none());
    assert!(history.is_empty());
}

#[test]
fn history_drops_oldest_at_cap_and_skips_duplicate_top() {
    let mut history = SettingsHistory::new();
    let base = Config::default();
    history.push(base.clone());
    history.push(base.clone());
    assert_eq!(history.len(), 1, "consecutive duplicate is ignored");
    for size in 1..=(SETTINGS_UNDO_MAX + 5) {
        let config = Config {
            keyboard: crate::config::KeyboardConfig {
                font_size: 10 + (size as u32 % 23),
                ..base.keyboard.clone()
            },
            ..base.clone()
        };
        history.push(config);
    }
    assert!(history.len() <= SETTINGS_UNDO_MAX);
    assert_eq!(history.len(), SETTINGS_UNDO_MAX);
    let mut popped = 0usize;
    while history.pop().is_some() {
        popped += 1;
    }
    assert_eq!(popped, SETTINGS_UNDO_MAX);
}
