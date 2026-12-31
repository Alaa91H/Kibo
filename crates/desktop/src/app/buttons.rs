use super::*;

pub(crate) fn wire_page_buttons(state: &Rc<RefCell<KeyboardApp>>) {
    {
        let st = Rc::clone(state);
        state.borrow().mode_button.connect_clicked(move |_| {
            // The grid button opens the symbols page from the letter keys and
            // turns into a close (X) button on every other page.
            let target = if st.borrow().page() == Page::Letters {
                Page::Symbols
            } else {
                Page::Letters
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
    {
        let st = Rc::clone(state);
        state.borrow().expand_button.connect_clicked(move |_| {
            window::toggle_expanded(&st);
        });
    }
    {
        let st = Rc::clone(state);
        state.borrow().emoji_button.connect_clicked(move |_| {
            let target = if st.borrow().page() == Page::Emoji {
                Page::Letters
            } else {
                Page::Emoji
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
    {
        let st = Rc::clone(state);
        state.borrow().clip_button.connect_clicked(move |_| {
            let target = if st.borrow().page() == Page::Clipboard {
                Page::Letters
            } else {
                Page::Clipboard
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
    {
        let st = Rc::clone(state);
        state
            .borrow()
            .quick_button
            .connect_clicked(move |_| crate::clipboard::quick_paste(&st));
    }
    {
        let st = Rc::clone(state);
        state
            .borrow()
            .quick_clear_button
            .connect_clicked(move |_| crate::clipboard::dismiss_quick(&st));
    }
    {
        let st = Rc::clone(state);
        state.borrow().fn_button.connect_clicked(move |_| {
            let target = if st.borrow().page() == Page::Function {
                Page::Letters
            } else {
                Page::Function
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
    {
        let st = Rc::clone(state);
        state.borrow().edit_button.connect_clicked(move |_| {
            let target = if st.borrow().page() == Page::Edit {
                Page::Letters
            } else {
                Page::Edit
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
    {
        let st = Rc::clone(state);
        state.borrow().phone_button.connect_clicked(move |_| {
            let target = if st.borrow().page() == Page::Phone {
                Page::Letters
            } else {
                Page::Phone
            };
            if st.borrow_mut().set_page(target) {
                rows::rebuild_rows(&st);
            }
        });
    }
}

/// One-touch private mode toggle from the toolbar button.
pub(crate) fn toggle_private_mode(state: &Rc<RefCell<KeyboardApp>>) {
    state.borrow_mut().toggle_private_mode();
    rows::rebuild_rows(state);
    crate::clipboard::update_quick_chip(state);
}

/// Refresh the toolbar private-mode button label, tooltip and active style.
pub(crate) fn refresh_private_button(st: &mut KeyboardApp) {
    let tooltip = st.strings.private_mode_tooltip;
    st.private_button.set_tooltip_text(Some(tooltip));
    if st.engine.private_mode() {
        st.private_button.add_css_class("vk-chip-active");
    } else {
        st.private_button.remove_css_class("vk-chip-active");
    }
}
