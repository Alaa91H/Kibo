//! Privacy policy decisions for field states in one place for every platform.

use crate::{InputContext, Sensitivity};

/// Action that the policy can allow or deny.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyAction {
    LearnNewWord,
    LearnExistingWord,
    Suggestions,
    ClipboardCapture,
    Network,
    Sound,
    KeyPreview,
}

/// How accepted words may be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearningPolicy {
    /// Follow the user's settings.
    Settings,
    /// Never store a new word; may increment an existing built-in count.
    ExistingOnly,
    /// Store nothing.
    None,
}

/// Effective policy computed from [`InputContext`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyPolicy {
    pub learning: LearningPolicy,
    pub suggestions: bool,
    pub clipboard_capture: bool,
    pub network: bool,
    pub sound: bool,
    pub key_preview: bool,
}

impl Default for PrivacyPolicy {
    fn default() -> Self {
        Self::for_context(&InputContext::default())
    }
}

impl PrivacyPolicy {
    pub fn for_context(context: &InputContext) -> Self {
        match context.sensitivity {
            Sensitivity::Sensitive => Self {
                learning: LearningPolicy::None,
                suggestions: false,
                clipboard_capture: false,
                network: false,
                sound: false,
                key_preview: false,
            },
            Sensitivity::Unknown => Self {
                learning: if context.no_personalized_learning {
                    LearningPolicy::None
                } else {
                    LearningPolicy::ExistingOnly
                },
                suggestions: true,
                clipboard_capture: true,
                network: true,
                sound: true,
                key_preview: true,
            },
            Sensitivity::Normal => Self {
                learning: if context.no_personalized_learning {
                    LearningPolicy::None
                } else {
                    LearningPolicy::Settings
                },
                suggestions: true,
                clipboard_capture: true,
                network: true,
                sound: true,
                key_preview: true,
            },
        }
    }

    pub fn allows(&self, action: PrivacyAction) -> bool {
        match action {
            PrivacyAction::LearnNewWord => self.learning == LearningPolicy::Settings,
            PrivacyAction::LearnExistingWord => self.learning != LearningPolicy::None,
            PrivacyAction::Suggestions => self.suggestions,
            PrivacyAction::ClipboardCapture => self.clipboard_capture,
            PrivacyAction::Network => self.network,
            PrivacyAction::Sound => self.sound,
            PrivacyAction::KeyPreview => self.key_preview,
        }
    }
}
