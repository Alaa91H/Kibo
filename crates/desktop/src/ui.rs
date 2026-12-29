//! Window shell widgets and styling.

use domain::config::{HINT_COLOR_DEFAULT, HINT_SIZE_MAX, HINT_SIZE_MIN, KeyboardConfig};
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Label, Orientation,
};

use crate::i18n::Strings;
use crate::translator_input::TranslateInput;

mod build;
mod css;
mod theme;
pub(crate) mod translate_bar;

#[allow(unused_imports)]
pub(crate) use build::*;
#[allow(unused_imports)]
pub(crate) use css::*;
#[allow(unused_imports)]
pub(crate) use theme::*;
#[allow(unused_imports)]
pub(crate) use translate_bar::*;

#[cfg(test)]
mod tests;
