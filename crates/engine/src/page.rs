//! Pages owned by the engine session.

/// Page currently shown in the key area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Letters,
    Symbols,
    Emoji,
    Clipboard,
    Languages,
    Function,
    Edit,
    Phone,
}

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Page::Letters => "letters",
            Page::Symbols => "symbols",
            Page::Emoji => "emoji",
            Page::Clipboard => "clipboard",
            Page::Languages => "languages",
            Page::Function => "function",
            Page::Edit => "edit",
            Page::Phone => "phone",
        }
    }
}
