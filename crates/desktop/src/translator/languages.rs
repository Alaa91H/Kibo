use super::*;

/// Open the language page to pick the target language (TL-10).
pub(crate) fn open_choose_target(state: &Rc<RefCell<KeyboardApp>>) {
    open_language_page(state, false);
}

/// Open the language page to pick the source language or `Auto` (TL-09).
pub(crate) fn open_choose_source(state: &Rc<RefCell<KeyboardApp>>) {
    open_language_page(state, true);
}

pub(crate) fn open_language_page(state: &Rc<RefCell<KeyboardApp>>, source: bool) {
    {
        let mut st = state.borrow_mut();
        if !st.translator_open {
            return;
        }
        st.language_pick_source = source;
        st.language_page = 0;
        st.set_page(Page::Languages);
        st.emit(&format!(
            "VKBD translate languages=open mode={}",
            if source { "source" } else { "target" }
        ));
    }
    rows::rebuild_rows(state);
}

/// Show the previous page of the translation language picker.
pub(crate) fn prev_language_page(state: &Rc<RefCell<KeyboardApp>>) {
    let changed = {
        let mut st = state.borrow_mut();
        if st.translator_open && st.page() == Page::Languages && st.language_page > 0 {
            st.language_page -= 1;
            true
        } else {
            false
        }
    };
    if changed {
        rows::rebuild_rows(state);
    }
}

/// Show the next page of the translation language picker.
pub(crate) fn next_language_page(state: &Rc<RefCell<KeyboardApp>>) {
    let changed = {
        let mut st = state.borrow_mut();
        let pages = crate::specs::language_page_count(&st);
        if st.translator_open && st.page() == Page::Languages && st.language_page + 1 < pages {
            st.language_page += 1;
            true
        } else {
            false
        }
    };
    if changed {
        rows::rebuild_rows(state);
    }
}

/// Pick the target language, persist it and return to the key rows.
pub(crate) fn set_target(state: &Rc<RefCell<KeyboardApp>>, code: &'static str) {
    pick_language(state, false, find_language(code).map(|lang| lang.code));
}

/// Pick the source language, persist it and return to the key rows (TL-09).
pub(crate) fn set_source(state: &Rc<RefCell<KeyboardApp>>, code: &'static str) {
    pick_language(state, true, find_language(code).map(|lang| lang.code));
}

/// Choose `Auto` for the source language (local detection).
pub(crate) fn set_source_auto(state: &Rc<RefCell<KeyboardApp>>) {
    pick_language(state, true, Some("auto"));
}

pub(crate) fn pick_language(
    state: &Rc<RefCell<KeyboardApp>>,
    source: bool,
    code: Option<&'static str>,
) {
    let Some(resolved) = code else {
        return;
    };
    {
        let mut st = state.borrow_mut();
        if !st.translator_open || st.page() != Page::Languages || st.language_pick_source != source
        {
            return;
        }
        // A new source or target makes an in-flight request stale.
        cancel_on_edit(&mut st);
        if source {
            st.config.translation.source = resolved.to_string();
        } else {
            st.config.translation.target = resolved.to_string();
        }
        let saved = persist_config(&mut st);
        st.set_page(Page::Letters);
        st.set_status("");
        refresh(&mut st);
        let field = if source { "source" } else { "target" };
        st.emit(&format!("VKBD translate {field}={resolved} saved={saved}"));
    }
    rows::rebuild_rows(state);
}

/// Swap source and target (⇄). The source comes from the config or from the
/// text typed in the panel; the buffer is cleared because its language may no
/// longer match the new source, and an in-flight request is cancelled (TL-10).
pub(crate) fn swap(state: &Rc<RefCell<KeyboardApp>>) {
    let mut st = state.borrow_mut();
    if !st.translator_open {
        return;
    }
    let plan = match swap_direction(
        &st.config.translation.source,
        &st.config.translation.target,
        st.transient.session_text().translator_text(),
    ) {
        Ok(plan) => plan,
        Err(err) => {
            let hint = st.strings.translate_swap_unavailable;
            st.set_status(hint);
            st.emit(&format!(
                "VKBD translate swap_failed error=\"{}\"",
                err.reason()
            ));
            return;
        }
    };
    cancel_on_edit(&mut st);
    st.config.translation.source = plan.source;
    st.config.translation.target = plan.target;
    let saved = persist_config(&mut st);
    st.transient.session_text_mut().clear_translator_input();
    st.set_status("");
    refresh(&mut st);
    let (source, target) = (
        st.config.translation.source.clone(),
        st.config.translation.target.clone(),
    );
    st.emit(&format!(
        "VKBD translate swap source={source} target={target} saved={saved}"
    ));
}
