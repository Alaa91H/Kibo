use super::*;

pub(crate) fn update_query_prompt(st: &mut KeyboardApp) {
    let prompt = format!(
        "{}{}",
        st.strings.emoji_search_prompt,
        st.transient.session_text().emoji_query()
    );
    st.set_status(&prompt);
}

/// Handle a text key while the emoji search query is active. Returns true
/// when the key was consumed by the query.
pub fn handle_query_text(state: &Rc<RefCell<KeyboardApp>>, raw: &str) -> bool {
    let mut st = state.borrow_mut();
    if !st.transient.session_text().emoji_query_active() {
        return false;
    }
    let text = domain::digits::latin_digits(&crate::rows::clean_key_text(raw));
    if text.is_empty() {
        return true;
    }
    if st.transient.session_text().emoji_query().chars().count() + text.chars().count()
        > MAX_QUERY_CHARS
    {
        return true;
    }
    if text == " " && st.transient.session_text().emoji_query().is_empty() {
        return true;
    }
    st.transient.session_text_mut().push_emoji_query(&text);
    update_query_prompt(&mut st);
    true
}

/// Handle a control key while the emoji search query is active. Returns true
/// when the key was consumed (all controls are consumed during a query).
pub fn handle_query_control(
    state: &Rc<RefCell<KeyboardApp>>,
    key: platform::inject::ControlKey,
) -> bool {
    use platform::inject::ControlKey;
    let mut st = state.borrow_mut();
    if !st.transient.session_text().emoji_query_active() {
        return false;
    }
    match key {
        ControlKey::Backspace => {
            st.transient.session_text_mut().pop_emoji_query();
            update_query_prompt(&mut st);
            true
        }
        ControlKey::Escape => {
            st.transient.session_text_mut().clear_emoji_query();
            st.set_page(Page::Emoji);
            st.emit("VKBD emoji search cancelled");
            drop(st);
            crate::rows::request_rebuild(state);
            true
        }
        ControlKey::Enter => {
            let query = st.transient.session_text().emoji_query().trim().to_string();
            let chars = query.chars().count();
            st.transient.session_text_mut().clear_emoji_query();
            st.set_page(Page::Emoji);
            if matches!(st.emoji_view, EmojiView::Gif(_)) {
                set_view(&mut st, EmojiView::Gif(query.clone()));
                drop(st);
                start_gif_search(state, query);
                crate::rows::request_rebuild(state);
                return true;
            }
            if matches!(st.emoji_view, EmojiView::Stickers) {
                drop(st);
                start_sticker_search(state, (!query.is_empty()).then_some(query));
                crate::rows::request_rebuild(state);
                return true;
            }
            if query.is_empty() {
                set_view(&mut st, EmojiView::Category("smileys".into()));
            } else {
                set_view(&mut st, EmojiView::Search(query));
            }
            let items = view_items(&st);
            st.emit(&format!(
                "VKBD emoji search query_chars={chars} results={}",
                items.len()
            ));
            emit_view(&mut st, &items);
            drop(st);
            crate::rows::request_rebuild(state);
            true
        }
        _ => true,
    }
}
