//! GIF search suggestion strip.

use super::*;

/// Build the horizontally scrollable GIF search-suggestion chips row.
pub(super) fn build_gif_suggestion_strip(
    state: &Rc<RefCell<KeyboardApp>>,
    row: &[KeySpec],
) -> gtk::ScrolledWindow {
    let strip = gtk::ScrolledWindow::new();
    strip.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
    strip.set_propagate_natural_height(true);
    strip.set_overlay_scrolling(true);
    strip.set_kinetic_scrolling(true);
    strip.set_size_request(-1, 34);
    strip.add_css_class("vk-gif-suggestions");
    let chips = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    chips.set_direction(gtk::TextDirection::Ltr);
    chips.set_margin_start(2);
    chips.set_margin_end(2);
    for spec in row {
        if let KeyKind::Emoji(crate::emoji_ui::EmojiAction::GifSuggestion(term)) = &spec.kind {
            let chip = Button::with_label(&spec.label);
            chip.set_focus_on_click(false);
            chip.set_can_focus(false);
            chip.add_css_class("vk-chip");
            chip.add_css_class("vk-gif-chip");
            chip.set_size_request(-1, 30);
            chip.set_tooltip_text(Some(&spec.label));
            let st_chip = Rc::clone(state);
            let action = crate::emoji_ui::EmojiAction::GifSuggestion(term.clone());
            chip.connect_clicked(move |_| {
                crate::emoji_ui::handle_action(&st_chip, action.clone());
            });
            chips.append(&chip);
        }
    }
    strip.set_child(Some(&chips));
    let adj = strip.hadjustment();
    let drag = gtk::GestureDrag::new();
    let adj_drag = adj.clone();
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    drag.connect_drag_update(move |_, dx, _| {
        adj_drag.set_value(adj_drag.value() - dx);
    });
    strip.add_controller(drag);
    let wheel = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::HORIZONTAL,
    );
    let adj_wheel = adj.clone();
    wheel.connect_scroll(move |_, dx, dy| {
        let delta = if dx.abs() > 0.0 { dx } else { dy };
        adj_wheel.set_value(adj_wheel.value() + delta * 32.0);
        glib::Propagation::Stop
    });
    strip.add_controller(wheel);
    strip
}
