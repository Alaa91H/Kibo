//! Base text-direction checks shared by the translation input, the clipboard
//! edit card and editable text fields.

use gtk4::prelude::*;
use gtk4::{TextBuffer, TextDirection, TextView};

fn is_rtl_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0590..=0x08FF | 0x200F | 0x202B..=0x202E | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF
    )
}

/// True when the first strong letter of `text` is right-to-left.
pub(crate) fn base_rtl(text: &str) -> bool {
    text.chars()
        .find(|ch| ch.is_alphabetic())
        .is_some_and(is_rtl_char)
}

/// Direction of the first strong letter of `text`, or `fallback` when the text
/// has no letters. One scan handles both the presence check and the decision.
pub(crate) fn base_direction(text: &str, fallback: TextDirection) -> TextDirection {
    text.chars()
        .find(|ch| ch.is_alphabetic())
        .map(|ch| {
            if is_rtl_char(ch) {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            }
        })
        .unwrap_or(fallback)
}

/// Set `direction` on a widget and every descendant. `Entry` and
/// `SearchEntry` are composite widgets that draw their text in an internal
/// `GtkText` child; a direction set on the outer widget alone moves icons but
/// leaves the inner text on the default direction.
fn apply_direction(widget: &gtk4::Widget, direction: TextDirection) {
    widget.set_direction(direction);
    let mut child = widget.first_child();
    while let Some(current) = child {
        apply_direction(&current, direction);
        child = current.next_sibling();
    }
}

/// Keep an editable field on the direction of its text's first strong letter.
/// With no strong letter (empty field, digits or symbols only) the field keeps
/// `fallback`, the interface direction, so its placeholder stays aligned with
/// the rest of the window.
pub(crate) fn follow_direction<W>(widget: &W, fallback: TextDirection)
where
    W: IsA<gtk4::Widget> + EditableExt + 'static,
{
    let apply = move |widget: &W| {
        let text = widget.text();
        apply_direction(
            widget.upcast_ref::<gtk4::Widget>(),
            base_direction(text.as_str(), fallback),
        );
    };
    apply(widget);
    widget.connect_changed(move |widget| apply(widget));
}

/// Direction for identifier fields (application ids, layout codes, endpoints,
/// API keys and hex colors): always left-to-right, also in RTL interfaces.
pub(crate) fn force_ltr<W: IsA<gtk4::Widget>>(widget: &W) {
    apply_direction(widget.upcast_ref::<gtk4::Widget>(), TextDirection::Ltr);
}

/// Keep a text view on the direction of its buffer's first strong letter, used
/// by the clipboard manager editor. The fallback is the interface direction.
pub(crate) fn follow_buffer_direction(
    view: &TextView,
    buffer: &TextBuffer,
    fallback: TextDirection,
) {
    let apply = |view: &TextView, buffer: &TextBuffer| {
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        apply_direction(
            view.upcast_ref::<gtk4::Widget>(),
            base_direction(text.as_str(), fallback),
        );
    };
    apply(view, buffer);
    let view = view.clone();
    buffer.connect_changed(move |buffer| {
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        apply_direction(
            view.upcast_ref::<gtk4::Widget>(),
            base_direction(text.as_str(), fallback),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_direction_uses_the_first_strong_letter() {
        assert_eq!(
            base_direction("Hello مرحبا", TextDirection::Rtl),
            TextDirection::Ltr
        );
        assert_eq!(
            base_direction("مرحبا Hello", TextDirection::Ltr),
            TextDirection::Rtl
        );
        assert_eq!(
            base_direction(" 123 - שלום", TextDirection::Ltr),
            TextDirection::Rtl
        );
        assert_eq!(base_direction("", TextDirection::Rtl), TextDirection::Rtl);
        assert_eq!(
            base_direction("12345 !?", TextDirection::Ltr),
            TextDirection::Ltr
        );
        assert!(base_rtl("مرحبا"));
        assert!(!base_rtl("Hello"));
        assert!(!base_rtl("123"));
    }

    #[test]
    fn neutral_fields_keep_the_interface_direction() {
        assert_eq!(
            base_direction("123456", TextDirection::Rtl),
            TextDirection::Rtl
        );
        assert_eq!(
            base_direction("https://", TextDirection::Ltr),
            TextDirection::Ltr
        );
        assert_eq!(
            base_direction("abc", TextDirection::Rtl),
            TextDirection::Ltr
        );
    }
}
