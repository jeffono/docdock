//! The font and size of note text, chosen in Preferences: the panel, every post-it and the preview
//! apply it to note text only. Kept in `settings.json` by `notes`; the last value read or set is
//! cached here for the windows' updates, which have no `AppHandle` at hand.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// The body text size, in steps around the identity's (`--font-size-md`).
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Default,
    Large,
    Larger,
}

/// Font families by name, `None` for the identity's. The page builds the CSS stack from the name,
/// so the settings file never holds CSS.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteText {
    pub font: Option<String>,
    pub mono: Option<String>,
    pub size: TextSize,
}

/// The longest family name kept; Windows' own limit is 31 characters (`LF_FACESIZE`).
const NAME_LIMIT: usize = 64;

impl NoteText {
    /// The same choice, with a name that cannot be a font family read as the default.
    pub fn normalized(self) -> Self {
        let family = |name: Option<String>| {
            name.map(|name| name.trim().to_owned()).filter(|name| {
                !name.is_empty()
                    && name.chars().count() <= NAME_LIMIT
                    && !name.chars().any(char::is_control)
            })
        };
        Self {
            font: family(self.font),
            mono: family(self.mono),
            size: self.size,
        }
    }
}

static CACHED: Mutex<Option<NoteText>> = Mutex::new(None);

/// The choice last read or set; the defaults before either.
pub fn cached() -> NoteText {
    CACHED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
        .unwrap_or_default()
}

pub fn cache(text: &NoteText) {
    *CACHED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(text.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    // Catches a hand-edited or corrupt settings file reaching the page as a font name.
    #[test]
    fn a_name_that_cannot_be_a_family_reads_as_the_default() {
        let text = NoteText {
            font: Some("  ".into()),
            mono: Some("Bad\u{0}Name".into()),
            size: TextSize::Large,
        };
        assert_eq!(
            text.normalized(),
            NoteText {
                font: None,
                mono: None,
                size: TextSize::Large
            }
        );
    }

    #[test]
    fn a_family_name_keeps_its_spelling() {
        let text = NoteText {
            font: Some(" Georgia ".into()),
            ..NoteText::default()
        };
        assert_eq!(text.normalized().font.as_deref(), Some("Georgia"));
    }
}
