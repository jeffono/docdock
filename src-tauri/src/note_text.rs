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

/// A palette color for colored text (decision 0021): a name and its value in each theme.
#[derive(Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub struct PaletteColor {
    pub name: String,
    pub light: String,
    pub dark: String,
}

/// Font families by name, `None` for the identity's. The page builds the CSS stack from the name,
/// so the settings file never holds CSS.
#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteText {
    pub font: Option<String>,
    pub mono: Option<String>,
    pub size: TextSize,
    /// The colored text palette; `None` for the default hues, which the page holds.
    #[serde(default)]
    pub palette: Option<Vec<PaletteColor>>,
    /// New colors are written as Obsidian's HTML instead of `[text]{.name}`.
    #[serde(default)]
    pub html_colors: bool,
}

/// The most palette colors kept.
const PALETTE_LIMIT: usize = 32;

/// A palette name: lowercase letters, digits and hyphens, from a letter, never `bg-` first.
fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && name.len() <= NAME_LIMIT
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with("bg-")
}

/// `#rrggbb`, which the page's color inputs give.
fn valid_hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The valid entries, each name once, lowercase values; `None` when none is left.
fn palette(colors: Vec<PaletteColor>) -> Option<Vec<PaletteColor>> {
    let mut kept: Vec<PaletteColor> = Vec::new();
    for color in colors {
        if kept.len() < PALETTE_LIMIT
            && valid_name(&color.name)
            && valid_hex(&color.light)
            && valid_hex(&color.dark)
            && kept.iter().all(|other| other.name != color.name)
        {
            kept.push(PaletteColor {
                light: color.light.to_ascii_lowercase(),
                dark: color.dark.to_ascii_lowercase(),
                ..color
            });
        }
    }
    (!kept.is_empty()).then_some(kept)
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
            palette: self.palette.and_then(palette),
            html_colors: self.html_colors,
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
            ..NoteText::default()
        };
        assert_eq!(
            text.normalized(),
            NoteText {
                size: TextSize::Large,
                ..NoteText::default()
            }
        );
    }

    // Catches a hand-edited palette reaching the page's stylesheet as a selector or CSS value.
    #[test]
    fn a_palette_keeps_only_valid_unique_entries() {
        let color = |name: &str, light: &str| PaletteColor {
            name: name.into(),
            light: light.into(),
            dark: "#FFFFFF".into(),
        };
        let text = NoteText {
            palette: Some(vec![
                color("red", "#CF222E"),
                color("red", "#000000"),
                color("bg-red", "#000000"),
                color("x}{color:red", "#000000"),
                color("blue", "red;background:url(x)"),
            ]),
            ..NoteText::default()
        };
        assert_eq!(
            text.normalized().palette,
            Some(vec![PaletteColor {
                name: "red".into(),
                light: "#cf222e".into(),
                dark: "#ffffff".into()
            }])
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
