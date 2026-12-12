//! Local note storage and validation.
pub mod archive;
mod assets;
pub mod backfill;
pub mod folder_move;
pub mod folds;
pub mod referrers;
use crate::attachments;
use crate::dock::{Request, Side};
use crate::error::Error;
use crate::i18n::Locale;
use crate::pinned::{self, Kind};
use crate::platform::{self, hold_ancestry};
use crate::trash;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    hash::{DefaultHasher, Hasher},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicU64, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

pub use assets::{ASSET_SCHEME, CsvPreview, asset_for, open_pdf, read_csv};
use assets::{is_attachment, is_image};

/// A third-party note must not block the UI: conversion and inserting HTML into the DOM are costly.
const MAX_NOTE_BYTES: u64 = 2 * 1024 * 1024;

/// Extensions of the files a write creates next to its target. They are not `.md`, so `collect` skips
/// them.
const TEMP_SUFFIX: &str = "docdock-tmp";
const BACKUP_SUFFIX: &str = "docdock-bak";

#[derive(Serialize, Deserialize)]
struct Settings {
    #[serde(default, deserialize_with = "sites_or_default")]
    allowed_sites: Vec<String>,
    /// Remembered answers to the page window's permission requests.
    #[serde(default, deserialize_with = "permissions_or_default")]
    site_permissions: Vec<crate::permissions::Remembered>,
    #[serde(default, deserialize_with = "lenient")]
    theme: Theme,
    #[serde(default, deserialize_with = "lenient")]
    search_engine: crate::web::SearchEngine,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "String::is_empty"
    )]
    custom_search_url: String,
    #[serde(default, deserialize_with = "lenient")]
    note_order: NoteOrder,
    #[serde(default, deserialize_with = "lenient")]
    group_by_date: bool,
    #[serde(default, deserialize_with = "lenient")]
    relative_dates: bool,
    /// Opening a note section folds its siblings.
    #[serde(default, deserialize_with = "lenient")]
    auto_collapse_sections: bool,
    #[serde(
        default = "enabled_by_default",
        deserialize_with = "enabled_or_default"
    )]
    record_frontmatter_dates: bool,
    #[serde(default, deserialize_with = "lenient")]
    note_search_suggestions: bool,
    #[serde(default, deserialize_with = "lenient")]
    escape_clears_search: bool,
    /// Side preview for unpinned closed notes: off, hover (default) or alt+hover.
    #[serde(default, deserialize_with = "lenient")]
    note_preview: NotePreviewMode,
    /// Top-bar mouse-wheel tab switching: off, modifier (Shift+wheel, default) or on.
    #[serde(default, deserialize_with = "lenient")]
    tab_wheel: TabWheelMode,
    /// Where a plain click opens a web link in notes: the system browser (default) or the panel's.
    #[serde(default, deserialize_with = "lenient")]
    link_destination: LinkDestination,
    /// How the Tasks tab writes task fields, groups and sorts (decision 0020).
    #[serde(default, deserialize_with = "lenient")]
    task_format: TaskFormat,
    #[serde(default, deserialize_with = "lenient")]
    task_grouping: TaskGrouping,
    #[serde(default, deserialize_with = "lenient")]
    task_order: TaskOrder,
    #[serde(default, deserialize_with = "lenient")]
    task_completed: TaskCompleted,
    /// Spell checking is on unless turned off.
    #[serde(default, deserialize_with = "lenient")]
    spelling_off: bool,
    /// Note text's font families and size; absent while the identity's.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    note_font: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    note_mono_font: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "is_default_size"
    )]
    note_text_size: crate::note_text::TextSize,
    /// Colored text's palette (decision 0021); absent while the default hues.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    color_palette: Option<Vec<crate::note_text::PaletteColor>>,
    #[serde(default, deserialize_with = "lenient")]
    html_colors: bool,
    /// The base16 schemes for each theme (decision 0022); absent while the identity's.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    light_scheme: Option<crate::note_text::Scheme>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    dark_scheme: Option<crate::note_text::Scheme>,
    /// base16 schemes imported from files, offered beside the bundled catalog.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Vec::is_empty"
    )]
    imported_schemes: Vec<crate::note_text::Scheme>,
    #[serde(
        default = "first_scratchpad",
        deserialize_with = "scratchpad_or_default"
    )]
    selected_scratchpad: u8,
    /// The floating Scratchpad's place, and whether it floats (decision 0023).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    scratchpad_window: Option<crate::floats::ScratchpadPlace>,
    /// Wins over `group_by_date`; two flags keep settings written before folder grouping valid.
    #[serde(default, deserialize_with = "lenient")]
    group_by_folder: bool,
    /// The named notes folders, in the user's order (decision 0017).
    #[serde(default, deserialize_with = "spaces_or_default")]
    spaces: Vec<Space>,
    /// The space listed, watched and written to; set whenever `spaces` has one (`normalize`).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    active_space_id: Option<String>,
    /// The space whose folder holds the Scratchpad; set whenever `spaces` has one (`normalize`).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    primary_space_id: Option<String>,
    /// Before spaces, the one notes folder; `normalize` turns it into the first space.
    #[serde(default, deserialize_with = "lenient", skip_serializing)]
    folder: Option<PathBuf>,
    /// Before spaces, the vault file; kept here only while no space exists to take it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    vault_file: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    side: Side,
    /// Panel width in logical pixels; absent for the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    width: Option<u32>,
    /// Activation shortcut as shown, such as `Ctrl+Alt+Space`; absent for the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    activation_shortcut: Option<String>,
    /// Before spaces, the id in the notes folder's marker; `normalize` moves it into the first space.
    #[serde(default, deserialize_with = "recorded_id", skip_serializing)]
    folder_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            allowed_sites: Default::default(),
            site_permissions: Default::default(),
            theme: Default::default(),
            search_engine: Default::default(),
            custom_search_url: Default::default(),
            note_order: Default::default(),
            group_by_date: Default::default(),
            relative_dates: Default::default(),
            auto_collapse_sections: false,
            record_frontmatter_dates: true,
            note_search_suggestions: Default::default(),
            escape_clears_search: false,
            note_preview: Default::default(),
            tab_wheel: Default::default(),
            link_destination: Default::default(),
            task_format: Default::default(),
            task_grouping: Default::default(),
            task_order: Default::default(),
            task_completed: Default::default(),
            spelling_off: Default::default(),
            note_font: Default::default(),
            note_mono_font: Default::default(),
            note_text_size: Default::default(),
            color_palette: Default::default(),
            html_colors: Default::default(),
            light_scheme: Default::default(),
            dark_scheme: Default::default(),
            imported_schemes: Default::default(),
            selected_scratchpad: first_scratchpad(),
            scratchpad_window: Default::default(),
            group_by_folder: Default::default(),
            spaces: Default::default(),
            active_space_id: Default::default(),
            primary_space_id: Default::default(),
            folder: Default::default(),
            vault_file: Default::default(),
            side: Default::default(),
            width: Default::default(),
            activation_shortcut: Default::default(),
            folder_id: Default::default(),
        }
    }
}
/// A user-named notes folder (decision 0017): only a path, a label and ids, never note content.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Space {
    id: String,
    /// Blank or unreadable, the folder's name (`normalize`): the record and its vault stay.
    #[serde(default, deserialize_with = "lenient")]
    name: String,
    folder: PathBuf,
    /// The id in the folder's marker (`MARKER`), recorded when it was chosen.
    #[serde(
        default,
        deserialize_with = "recorded_id",
        skip_serializing_if = "Option::is_none"
    )]
    folder_id: Option<String>,
    /// Optional Cryptomator entry point, a preference independent of note content.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    vault_file: Option<String>,
}
/// A recorded marker id that does not read as a string, `null` included (absence is written by
/// leaving the field out), stays recorded as one no marker holds: the folder is then unrecognized
/// until the user confirms it, never adopted from whatever marker it has.
fn recorded_id<'de, D: Deserializer<'de>>(value: D) -> Result<Option<String>, D::Error> {
    Ok(match serde_json::Value::deserialize(value)? {
        serde_json::Value::String(id) => Some(id),
        _ => Some(String::new()),
    })
}
/// The id of the space settings written before spaces turn into: fixed, so every read of such
/// settings names it the same until a save records it.
const FIRST_SPACE: &str = "default";
fn new_space_id() -> String {
    format!("{:016x}", trash::random())
}
/// The name a new space takes from its folder.
fn space_name(folder: &Path) -> String {
    folder
        .file_name()
        .map_or_else(|| folder.as_os_str(), |name| name)
        .to_string_lossy()
        .into_owned()
}
/// Keeps each valid space on its own, as `sites_or_default` does sites; a repeated id keeps the first.
fn spaces_or_default<'de, D: Deserializer<'de>>(value: D) -> Result<Vec<Space>, D::Error> {
    let entries: Vec<serde_json::Value> = lenient(value)?;
    let mut spaces: Vec<Space> = Vec::new();
    for entry in entries {
        if let Ok(space) = serde_json::from_value::<Space>(entry)
            && !space.id.is_empty()
            && !spaces.iter().any(|known| known.id == space.id)
        {
            spaces.push(space);
        }
    }
    Ok(spaces)
}
/// Which space a command works in.
#[derive(Clone, Copy)]
enum Which<'a> {
    Active,
    Primary,
    Id(&'a str),
}
impl Settings {
    /// Settings written before spaces become one space, active and primary; an active or primary
    /// id naming no space falls back to the first space and the active one.
    fn normalize(&mut self) {
        let folder_id = self.folder_id.take();
        if let Some(folder) = self.folder.take()
            && self.spaces.is_empty()
        {
            self.spaces.push(Space {
                id: FIRST_SPACE.to_owned(),
                name: space_name(&folder),
                folder,
                folder_id,
                vault_file: self.vault_file.take(),
            });
        }
        if !self.spaces.is_empty() {
            self.vault_file = None;
        }
        for space in &mut self.spaces {
            if space.name.trim().is_empty() {
                space.name = space_name(&space.folder);
            }
        }
        let known = |id: &Option<String>| {
            id.as_deref()
                .is_some_and(|id| self.spaces.iter().any(|space| space.id == id))
        };
        if !known(&self.active_space_id) {
            self.active_space_id = self.spaces.first().map(|space| space.id.clone());
        }
        if !known(&self.primary_space_id) {
            self.primary_space_id = self.active_space_id.clone();
        }
    }
    fn space(&self, which: Which) -> Option<&Space> {
        let id = match which {
            Which::Active => self.active_space_id.as_deref()?,
            Which::Primary => self.primary_space_id.as_deref()?,
            Which::Id(id) => id,
        };
        self.spaces.iter().find(|space| space.id == id)
    }
    fn space_mut(&mut self, id: &str) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|space| space.id == id)
    }
    /// The active space's folder.
    fn active_folder(&self) -> Option<&Path> {
        self.space(Which::Active)
            .map(|space| space.folder.as_path())
    }
}
fn enabled_by_default() -> bool {
    true
}
fn enabled_or_default<'de, D: Deserializer<'de>>(value: D) -> Result<bool, D::Error> {
    Ok(bool::deserialize(serde_json::Value::deserialize(value)?).unwrap_or(true))
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
impl Theme {
    pub fn native(self) -> Option<tauri::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(tauri::Theme::Light),
            Self::Dark => Some(tauri::Theme::Dark),
        }
    }
}
/// A field that does not parse reads as its default: one bad or future value in `settings.json` must
/// not make the others, such as the notes folder, unreadable.
fn lenient<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(
    value: D,
) -> Result<T, D::Error> {
    Ok(T::deserialize(serde_json::Value::deserialize(value)?).unwrap_or_default())
}
/// Keeps each valid entry on its own: one bad element must not erase the others on the next save,
/// and an edited entry that is not already a site key would silently widen or move its scope.
fn sites_or_default<'de, D: Deserializer<'de>>(value: D) -> Result<Vec<String>, D::Error> {
    let entries: Vec<serde_json::Value> = lenient(value)?;
    let mut sites = Vec::new();
    for entry in entries.iter().filter_map(serde_json::Value::as_str) {
        if crate::blocking::site_key(&format!("https://{entry}/")).as_deref() == Some(entry) {
            crate::blocking::change_allowed(&mut sites, entry, true);
        }
    }
    Ok(sites)
}
fn permissions_or_default<'de, D: Deserializer<'de>>(
    value: D,
) -> Result<Vec<crate::permissions::Remembered>, D::Error> {
    Ok(crate::permissions::from_settings(lenient(value)?))
}
pub fn site_permissions(app: &AppHandle) -> Vec<crate::permissions::Remembered> {
    config(app)
        .map(|p| load(&p).site_permissions)
        .unwrap_or_default()
}
pub fn set_site_permissions(
    app: &AppHandle,
    list: Vec<crate::permissions::Remembered>,
) -> Result<(), Error> {
    update(app, |settings| settings.site_permissions = list)
}
pub fn allowed_sites(app: &AppHandle) -> Vec<String> {
    config(app)
        .map(|p| load(&p).allowed_sites)
        .unwrap_or_default()
}
pub fn set_allowed_sites(app: &AppHandle, sites: Vec<String>) -> Result<(), Error> {
    update(app, |settings| settings.allowed_sites = sites)
}
static THEME: Mutex<Option<Theme>> = Mutex::new(None);
/// The theme last read or set, for the post-its' and the preview's updates, which have no
/// `AppHandle` at hand; System before either.
pub fn cached_theme() -> Theme {
    THEME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .unwrap_or_default()
}
fn cache_theme(theme: Theme) {
    *THEME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(theme);
}
pub fn theme(app: &AppHandle) -> Theme {
    let theme = config(app).map(|p| load(&p).theme).unwrap_or_default();
    cache_theme(theme);
    theme
}
pub fn set_theme(app: &AppHandle, theme: Theme) -> Result<(), Error> {
    update(app, |settings| settings.theme = theme)?;
    cache_theme(theme);
    // Their pages set `color-scheme` from their updates: a window's own theme does not reach
    // the page's `light-dark()`.
    crate::floating::appearance_changed();
    // Saved already: the page applies it either way, so a window that refuses only keeps its frame.
    for window in app.webview_windows().values() {
        if let Err(error) = window.set_theme(theme.native()) {
            eprintln!("[theme] failed to set the window theme: {error:?}");
        }
    }
    Ok(())
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoteOrder {
    NameAsc,
    NameDesc,
    ModifiedAsc,
    #[default]
    ModifiedDesc,
    CreatedAsc,
    CreatedDesc,
}
pub fn note_order(app: &AppHandle) -> Result<NoteOrder, Error> {
    Ok(load(&config(app)?).note_order)
}
pub fn set_note_order(app: &AppHandle, order: NoteOrder) -> Result<(), Error> {
    update(app, |settings| settings.note_order = order)
}
pub fn record_frontmatter_dates(app: &AppHandle) -> Result<bool, Error> {
    Ok(load(&config(app)?).record_frontmatter_dates)
}
pub fn set_record_frontmatter_dates(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.record_frontmatter_dates = enabled)
}
pub fn relative_dates(app: &AppHandle) -> Result<bool, Error> {
    Ok(load(&config(app)?).relative_dates)
}
pub fn set_relative_dates(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.relative_dates = enabled)
}
pub fn auto_collapse_sections(app: &AppHandle) -> Result<bool, Error> {
    Ok(load(&config(app)?).auto_collapse_sections)
}
pub fn set_auto_collapse_sections(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.auto_collapse_sections = enabled)
}
pub fn search_escape_clears(app: &AppHandle) -> Result<bool, Error> {
    Ok(load(&config(app)?).escape_clears_search)
}
pub fn set_search_escape_clears(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.escape_clears_search = enabled)
}
pub fn note_search_suggestions(app: &AppHandle) -> Result<bool, Error> {
    Ok(load(&config(app)?).note_search_suggestions)
}
pub fn set_note_search_suggestions(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.note_search_suggestions = enabled)
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotePreviewMode {
    Off,
    #[default]
    Hover,
    Alt,
}
pub fn note_preview_setting(app: &AppHandle) -> NotePreviewMode {
    config(app)
        .map(|p| load(&p).note_preview)
        .unwrap_or_default()
}
pub fn note_preview(app: &AppHandle) -> Result<NotePreviewMode, Error> {
    Ok(load(&config(app)?).note_preview)
}
pub fn set_note_preview(
    app: &AppHandle,
    requests: &Sender<Request>,
    mode: NotePreviewMode,
) -> Result<(), Error> {
    update(app, |settings| settings.note_preview = mode)?;
    let _ = requests.send(Request::SetNotePreview(mode));
    Ok(())
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabWheelMode {
    Off,
    #[default]
    Modifier,
    On,
}
pub fn tab_wheel(app: &AppHandle) -> Result<TabWheelMode, Error> {
    Ok(load(&config(app)?).tab_wheel)
}
pub fn set_tab_wheel(app: &AppHandle, mode: TabWheelMode) -> Result<(), Error> {
    update(app, |settings| settings.tab_wheel = mode)
}
/// Where a plain click opens a web link in notes; the other destination takes Ctrl, Shift or a
/// middle click. Email links always open the mail handler.
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkDestination {
    #[default]
    System,
    BuiltIn,
}
pub fn link_destination(app: &AppHandle) -> Result<LinkDestination, Error> {
    Ok(load(&config(app)?).link_destination)
}
pub fn set_link_destination(app: &AppHandle, destination: LinkDestination) -> Result<(), Error> {
    update(app, |settings| settings.link_destination = destination)
}
/// The format task fields are written in; both are always read (decision 0020).
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskFormat {
    #[default]
    Emoji,
    Dataview,
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskGrouping {
    #[default]
    Date,
    Note,
    Folder,
    Tag,
    Priority,
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskOrder {
    #[default]
    Date,
    Priority,
    Position,
}
#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskCompleted {
    #[default]
    Own,
    Each,
}
#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub struct TaskPreferences {
    pub format: TaskFormat,
    pub grouping: TaskGrouping,
    pub order: TaskOrder,
    #[serde(default, deserialize_with = "lenient")]
    pub completed: TaskCompleted,
}
pub fn task_preferences(app: &AppHandle) -> Result<TaskPreferences, Error> {
    let settings = load(&config(app)?);
    Ok(TaskPreferences {
        format: settings.task_format,
        grouping: settings.task_grouping,
        order: settings.task_order,
        completed: settings.task_completed,
    })
}
pub fn set_task_preferences(app: &AppHandle, preferences: TaskPreferences) -> Result<(), Error> {
    update(app, |settings| {
        settings.task_format = preferences.format;
        settings.task_grouping = preferences.grouping;
        settings.task_order = preferences.order;
        settings.task_completed = preferences.completed;
    })
}
fn is_default_size(size: &crate::note_text::TextSize) -> bool {
    *size == crate::note_text::TextSize::Default
}
impl Settings {
    fn note_text(&self) -> crate::note_text::NoteText {
        crate::note_text::NoteText {
            font: self.note_font.clone(),
            mono: self.note_mono_font.clone(),
            size: self.note_text_size,
            palette: self.color_palette.clone(),
            html_colors: self.html_colors,
            light_scheme: self.light_scheme.clone(),
            dark_scheme: self.dark_scheme.clone(),
        }
        .normalized()
    }
}
/// Note text's font and size, cached for the windows' updates (`note_text::cached`).
pub fn note_text(app: &AppHandle) -> crate::note_text::NoteText {
    let text = config(app)
        .map(|p| load(&p))
        .unwrap_or_default()
        .note_text();
    crate::note_text::cache(&text);
    text
}
pub fn set_note_text(
    app: &AppHandle,
    text: crate::note_text::NoteText,
) -> Result<crate::note_text::NoteText, Error> {
    let text = text.normalized();
    update(app, |settings| {
        settings.note_font = text.font.clone();
        settings.note_mono_font = text.mono.clone();
        settings.note_text_size = text.size;
        settings.color_palette = text.palette.clone();
        settings.html_colors = text.html_colors;
        settings.light_scheme = text.light_scheme.clone();
        settings.dark_scheme = text.dark_scheme.clone();
    })?;
    crate::note_text::cache(&text);
    Ok(text)
}
/// The base16 schemes imported from files (decision 0022).
pub fn imported_schemes(app: &AppHandle) -> Vec<crate::note_text::Scheme> {
    let schemes = config(app)
        .map(|p| load(&p).imported_schemes)
        .unwrap_or_default();
    crate::note_text::imported(schemes)
}
pub fn set_imported_schemes(
    app: &AppHandle,
    schemes: Vec<crate::note_text::Scheme>,
) -> Result<Vec<crate::note_text::Scheme>, Error> {
    let schemes = crate::note_text::imported(schemes);
    update(app, |settings| settings.imported_schemes = schemes.clone())?;
    Ok(schemes)
}
pub fn spelling(app: &AppHandle) -> Result<bool, Error> {
    Ok(!load(&config(app)?).spelling_off)
}
pub fn set_spelling(app: &AppHandle, enabled: bool) -> Result<(), Error> {
    update(app, |settings| settings.spelling_off = !enabled)
}
#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    None,
    Date,
    Folder,
}
impl Settings {
    fn grouping(&self) -> Grouping {
        if self.group_by_folder {
            Grouping::Folder
        } else if self.group_by_date {
            Grouping::Date
        } else {
            Grouping::None
        }
    }
}
pub fn grouping(app: &AppHandle) -> Result<Grouping, Error> {
    Ok(load(&config(app)?).grouping())
}
pub fn set_grouping(app: &AppHandle, grouping: Grouping) -> Result<(), Error> {
    update(app, |settings| {
        settings.group_by_date = grouping == Grouping::Date;
        settings.group_by_folder = grouping == Grouping::Folder;
    })
}
#[derive(Serialize)]
pub struct Folder {
    path: String,
    state: Availability,
    /// The folder choices counted before it was read, for the commands the panel issues on what it
    /// lists (`issued`).
    choices: u64,
    /// The active space, and the marker id its folder was just checked against while available:
    /// the UI keeps a space's notes in memory bound to both (`space-cache.ts`).
    space: String,
    #[serde(rename = "folderId")]
    folder_id: Option<String>,
}
/// Whether the notes folder can be used. Neither `Unavailable` nor `Missing` is ever created: under a
/// locked vault's mount point, a new folder would put plaintext on the unencrypted disk.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Availability {
    Available,
    /// Its volume, share or a folder above it is gone or unreadable: a locked vault, an unplugged
    /// drive, an offline share.
    Unavailable,
    /// The folder above it is there but the folder is not: deleted, moved, or itself the mount point
    /// of a locked vault, which cannot be told apart.
    Missing,
    /// A folder is there but it is not the one chosen: its marker is absent or holds another id, as
    /// for the empty folder a locked vault can leave at its mount point.
    Unrecognized,
}
/// What looking at a path found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Probe {
    /// A folder that lists.
    Folder,
    /// Nothing, or a file, has the name.
    Absent,
    /// Any other failure, such as access denied or a network error.
    Unreadable,
}
/// A folder is `Missing` only when its parent is a folder that lists without it (`listed` is false);
/// whatever cannot be told is `Unavailable`. A volume root has no parent, so a drive or share that left
/// is unavailable, as is a name the parent lists that does not open, such as a link or mount point
/// whose target left.
fn availability(folder: Probe, parent: Option<Probe>, listed: bool) -> Availability {
    match (folder, parent) {
        (Probe::Folder, _) => Availability::Available,
        (Probe::Absent, Some(Probe::Folder)) if !listed => Availability::Missing,
        _ => Availability::Unavailable,
    }
}
/// Lists rather than reads attributes: an ACL can allow attributes but refuse listing.
fn probe(path: &Path) -> Probe {
    match fs::read_dir(path) {
        Ok(mut entries) => match entries.next() {
            Some(Err(_)) => Probe::Unreadable,
            _ => Probe::Folder,
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Probe::Absent,
        Err(_) if fs::metadata(path).is_ok_and(|m| !m.is_dir()) => Probe::Absent,
        Err(_) => Probe::Unreadable,
    }
}
/// Whether `parent` holds an entry called `name`; an entry that cannot be read counts as it.
fn lists(parent: &Path, name: &std::ffi::OsStr) -> bool {
    fs::read_dir(parent).map_or(true, |mut entries| {
        entries.any(|entry| {
            entry.map_or(true, |e| {
                same_name(Path::new(&e.file_name()), Path::new(name))
            })
        })
    })
}
fn folder_availability(path: &Path) -> Availability {
    match probe(path) {
        Probe::Folder => Availability::Available,
        folder => {
            let parent = path.parent();
            let listed = parent
                .zip(path.file_name())
                .is_none_or(|(parent, name)| lists(parent, name));
            availability(folder, parent.map(probe), listed)
        }
    }
}
/// Derived data lives in this hidden folder of the notes folder, which listing, search and the
/// watcher skip.
const DERIVED: &str = ".docdock";
/// The Scratchpad's drafts, user content, at the root of a notes folder (decision 0024). Not hidden,
/// so listing, search, moves and the watcher's notes notices skip it by name, at the root only.
const SCRATCHPAD_DIR: &str = "_scratchpad";
/// Whether the relative `path` is `_scratchpad` at the root or lies below it, ignoring case.
fn in_scratchpad(path: &Path) -> bool {
    path.components()
        .next()
        .is_some_and(|first| first.as_os_str().eq_ignore_ascii_case(SCRATCHPAD_DIR))
}
/// The notes folder's identity marker in `DERIVED`: a random id, created when the folder is chosen and
/// recorded in `settings.json`. It syncs with the folder, so every computer sees the same one. A
/// folder behind the same path without it, such as the empty local folder a locked vault can leave at
/// its mount point, or another vault or drive, is never written to. Names no note.
const MARKER: &str = "folder-id";
fn new_folder_id() -> String {
    format!("{:016x}{:016x}", trash::random(), trash::random())
}
fn valid_folder_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
/// The id in `root`'s marker; `None` when there is none or it holds no valid id.
fn read_marker(root: &Path) -> io::Result<Option<String>> {
    let mut text = String::new();
    match fs::File::open(root.join(DERIVED).join(MARKER)) {
        // Any longer content is not an id; reading stops before a large file costs anything.
        Ok(file) => {
            if file.take(64).read_to_string(&mut text).is_err() {
                return Ok(None);
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let id = text.trim();
    Ok(valid_folder_id(id).then(|| id.to_owned()))
}
/// `root`'s marker id, created if it has none or holds no valid one. Only for a folder the user
/// chose, or one `identity` trusts. Never creates `root`.
fn stamp(root: &Path) -> Result<String, Error> {
    if let Some(id) = read_marker(root)? {
        return Ok(id);
    }
    let (dir, _held) = held_derived_dir(root)?;
    let id = new_folder_id();
    write_atomic(&dir.join(MARKER), id.as_bytes())?;
    Ok(id)
}
/// What an available folder is, from the id the settings expect and the one its marker holds.
#[derive(Debug, PartialEq)]
enum Identity {
    /// The folder chosen.
    Chosen,
    /// Chosen before markers existed, and marked since, as by another computer: record its id.
    Adopt(String),
    /// Another folder, or, chosen before markers existed and unmarked, one that cannot be told from
    /// the folder a locked vault's mount point shows, which may even hold old plaintext notes.
    Foreign,
}
fn identity(expected: Option<&str>, marker: Option<&str>) -> Identity {
    match (expected, marker) {
        (Some(expected), Some(marker)) if expected == marker => Identity::Chosen,
        (Some(_), _) => Identity::Foreign,
        (None, Some(marker)) => Identity::Adopt(marker.to_owned()),
        (None, None) => Identity::Foreign,
    }
}
/// A notes folder's handle and the marker id it was checked against, or why it was not opened.
type Opened = Result<(fs::File, String), Availability>;
/// The notes folder at `path`, opened, if it is available and the one chosen for the space `space`
/// (`expected`, the id in `config`), with the marker id it was checked against. Settings written
/// before markers existed record one here, under `identity`'s rule.
fn open_chosen(config: &Path, space: &str, path: &Path, expected: Option<&str>) -> Opened {
    match folder_availability(path) {
        Availability::Available => {}
        state => return Err(state),
    }
    // Opened through links, on the volume that really holds the folder, before its marker is read.
    let held = platform::open_folder(path).map_err(|_| Availability::Unavailable)?;
    let marker = read_marker(path).map_err(|_| Availability::Unavailable)?;
    let id = match identity(expected, marker.as_deref()) {
        Identity::Chosen => return Ok((held, marker.unwrap_or_default())),
        Identity::Foreign => return Err(Availability::Unrecognized),
        Identity::Adopt(id) => id,
    };
    // Decided again under the lock: another command may have recorded the id, or the folder changed.
    let _guard = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load(config);
    // Another space's marker, as behind a junction to its folder, is never adopted (`marker_taken`).
    if marker_taken(&settings, Some(&id), Some(space)) {
        return Err(Availability::Unrecognized);
    }
    let Some(chosen) = settings
        .space_mut(space)
        .filter(|chosen| chosen.folder == path)
    else {
        return Err(Availability::Unrecognized);
    };
    if let Some(recorded) = &chosen.folder_id {
        let marker = read_marker(path).map_err(|_| Availability::Unavailable)?;
        return match marker {
            Some(marker) if marker == *recorded => Ok((held, marker)),
            _ => Err(Availability::Unrecognized),
        };
    }
    chosen.folder_id = Some(id.clone());
    save(config, &settings).map_err(|_| Availability::Unavailable)?;
    Ok((held, id))
}
/// The space `which`, its folder and, if it is available and the one chosen, its handle and marker
/// id.
fn open_configured(config: &Path, which: Which) -> Option<(String, PathBuf, Opened)> {
    let settings = load(config);
    let space = settings.space(which)?;
    let opened = open_chosen(config, &space.id, &space.folder, space.folder_id.as_deref());
    Some((space.id.clone(), space.folder.clone(), opened))
}
/// The notes folder for one command. Its handle, opened where the marker was checked, stays open until
/// the command ends: the folder cannot be renamed or deleted meanwhile, and a vault asks before
/// locking under it.
struct Root {
    path: PathBuf,
    _held: fs::File,
}
impl Root {
    /// Where the folder really is, links resolved, from the handle opened where its marker was
    /// checked: unlike its path, this cannot come to name another folder meanwhile.
    fn real(&self) -> io::Result<PathBuf> {
        platform::final_path(&self._held)
    }
}
impl std::ops::Deref for Root {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}
#[derive(Serialize)]
pub struct Note {
    path: String,
    name: String,
    /// Last write, in milliseconds since the Unix epoch; 0 if unknown.
    modified: u64,
    created: u64,
}
/// One note as the search index needs it.
#[derive(Serialize, Debug, PartialEq)]
pub struct NoteText {
    path: String,
    text: String,
    modified: u64,
}
#[derive(Serialize)]
pub struct OpenNote {
    created: u64,
    text: String,
    version: String,
}
impl OpenNote {
    pub fn into_text(self) -> String {
        self.text
    }
}
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Saved {
    Saved { version: String },
    Conflict,
}
fn config(app: &AppHandle) -> Result<PathBuf, Error> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("settings.json"))
        .map_err(Error::from)
}
/// Missing or corrupt settings read as the defaults.
fn load(path: &Path) -> Settings {
    fs::read(path)
        .map(|bytes| parse(&bytes))
        .unwrap_or_default()
}
/// Settings from their bytes, those written before spaces included (`normalize`).
fn parse(bytes: &[u8]) -> Settings {
    let mut settings: Settings = serde_json::from_slice(bytes).unwrap_or_default();
    settings.normalize();
    settings
}
#[cfg(test)]
fn read_settings(path: &Path) -> Option<PathBuf> {
    load(path).active_folder().map(Path::to_owned)
}
pub fn search_engine(app: &AppHandle) -> crate::web::SearchEngine {
    config(app)
        .map(|p| load(&p).search_engine)
        .unwrap_or_default()
}
pub fn search_preferences(app: &AppHandle) -> crate::web::SearchPreferences {
    let settings = config(app).map(|p| load(&p)).unwrap_or_default();
    crate::web::SearchPreferences::new(settings.search_engine, settings.custom_search_url)
}

pub fn set_search_preferences(
    app: &AppHandle,
    engine: crate::web::SearchEngine,
    custom_url: String,
) -> Result<crate::web::SearchPreferences, Error> {
    update(app, |settings| {
        settings.search_engine = engine;
        settings.custom_search_url = custom_url.trim().to_owned();
    })?;
    Ok(search_preferences(app))
}

pub fn side(app: &AppHandle) -> Side {
    config(app).map(|p| load(&p).side).unwrap_or_default()
}
/// Held across load, change and save, so a folder change and a side change do not undo each other.
static SETTINGS: Mutex<()> = Mutex::new(());
fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<(), Error> {
    let path = config(app)?;
    let _guard = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load(&path);
    change(&mut settings);
    save(&path, &settings)
}
pub fn set_side(app: &AppHandle, side: Side) -> Result<(), Error> {
    update(app, |settings| settings.side = side)
}
pub fn width(app: &AppHandle) -> Option<u32> {
    config(app).ok().and_then(|p| load(&p).width)
}
pub fn set_width(app: &AppHandle, width: Option<u32>) -> Result<(), Error> {
    update(app, |settings| settings.width = width)
}
pub fn activation_shortcut(app: &AppHandle) -> Option<String> {
    config(app).ok().and_then(|p| load(&p).activation_shortcut)
}
pub fn set_activation_shortcut(app: &AppHandle, shortcut: Option<String>) -> Result<(), Error> {
    update(app, |settings| settings.activation_shortcut = shortcut)
}
fn folder_in(config: &Path, which: Which) -> Option<(PathBuf, Availability)> {
    let (_, path, opened) = open_configured(config, which)?;
    Some((
        path,
        opened.map_or_else(|state| state, |_| Availability::Available),
    ))
}
pub fn folder(app: &AppHandle) -> Result<Option<Folder>, Error> {
    // Counted first: a choice in between only makes the panel's commands refused until it lists
    // again, never accepted in the folder after.
    let choices = folder_choices();
    Ok(
        open_configured(&config(app)?, Which::Active).map(|(space, path, opened)| {
            let (state, folder_id) = match opened {
                Ok((_, id)) => (Availability::Available, Some(id)),
                Err(state) => (state, None),
            };
            Folder {
                path: path.to_string_lossy().into_owned(),
                state,
                choices,
                space,
                folder_id,
            }
        }),
    )
}
/// The space `space` is still configured with the marker id `folder_id` and its folder is available
/// and holds that marker: the UI may keep its notes in memory while another space is active. Only
/// looks, adopting or recording nothing. An offline share can take seconds to answer.
pub fn cached_space_holds(app: &AppHandle, space: &str, folder_id: &str) -> bool {
    config(app).is_ok_and(|config| cached_holds_in(&config, space, folder_id))
}
fn cached_holds_in(config: &Path, space: &str, folder_id: &str) -> bool {
    let settings = load(config);
    let Some(path) = recorded_folder(&settings, space, folder_id) else {
        return false;
    };
    // As `open_chosen` checks a folder before any command uses it.
    folder_availability(path) == Availability::Available
        && platform::open_folder(path).is_ok()
        && read_marker(path).ok().flatten().as_deref() == Some(folder_id)
}
/// Whether the settings still record the space `space` with the marker id `folder_id`, without
/// looking at its folder: a removed space or one whose folder was chosen again no longer does.
pub fn cached_space_recorded(app: &AppHandle, space: &str, folder_id: &str) -> bool {
    config(app).is_ok_and(|config| recorded_folder(&load(&config), space, folder_id).is_some())
}
fn recorded_folder<'a>(settings: &'a Settings, space: &str, folder_id: &str) -> Option<&'a Path> {
    settings
        .space(Which::Id(space))
        .filter(|recorded| {
            recorded.folder_id.as_deref() == Some(folder_id) && !folder_id.is_empty()
        })
        .map(|recorded| recorded.folder.as_path())
}
/// The folder in use and whether it is available, for the watch that notices it leave and return.
pub fn folder_state(app: &AppHandle) -> Option<(PathBuf, Availability)> {
    folder_in(&config(app).ok()?, Which::Active)
}
/// The primary space's folder and whether it is available, only while it is not the active space,
/// whose watch already covers its Scratchpad.
pub fn other_primary_state(app: &AppHandle) -> Option<(PathBuf, Availability)> {
    let config = config(app).ok()?;
    let settings = load(&config);
    if settings.primary_space_id == settings.active_space_id {
        return None;
    }
    folder_in(&config, Which::Primary)
}
fn save(path: &Path, settings: &Settings) -> Result<(), Error> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::unexpected("settings path has no folder"))?;
    fs::create_dir_all(parent)?;
    let mut value = serde_json::to_value(settings).map_err(Error::unexpected)?;
    // Preserve a pending legacy migration during preference changes while the vault is locked.
    if let Ok(bytes) = fs::read(path)
        && let Ok(old) = serde_json::from_slice::<serde_json::Value>(&bytes)
        && let Some(collapsed) = old.get("collapsed")
        && parse(&bytes).active_folder() == settings.active_folder()
    {
        value["collapsed"] = collapsed.clone();
    }
    // Changing folders discards only obsolete UI state, never note content.
    let bytes = serde_json::to_vec(&value).map_err(Error::unexpected)?;
    Ok(write_atomic(path, &bytes)?)
}
/// Writes a complete temporary file next to `path` and renames it over `path` in one step. Any failure
/// leaves the previous file intact. Only for files the app owns, such as its settings, its caches and
/// what it derives in the notes folder; notes use `replace_note`, which keeps an external write.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = write_temp(path, bytes)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}
fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
/// Distinguishes the files of concurrent operations within the process; the process id distinguishes
/// processes.
static NEXT_SIBLING: AtomicU64 = AtomicU64::new(0);
/// An unused name next to `path`: `<name>.<pid>-<n>.<suffix>`. Leftovers of a crash are skipped, never
/// reused or deleted: they may hold the only copy of a version. A temporary file's `<name>` is cut to
/// keep the whole within the name limit, so a note named near it can still be recreated; a backup's
/// is not, since recovering it reads the note's name from it.
fn sibling(path: &Path, suffix: &str) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    loop {
        let n = NEXT_SIBLING.fetch_add(1, Ordering::Relaxed);
        let tail = format!(".{}-{n}.{suffix}", std::process::id());
        let mut unique = if suffix == TEMP_SUFFIX {
            platform::fit_name(name, platform::MAX_NAME.saturating_sub(tail.len()))
        } else {
            name.to_os_string()
        };
        unique.push(tail);
        let candidate = path.with_file_name(unique);
        match fs::symlink_metadata(&candidate) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(candidate),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
}
/// Creates a temporary file next to `path` holding `bytes`, synced to disk. On failure it is removed:
/// this operation created it.
fn write_temp(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let temp = sibling(path, TEMP_SUFFIX)?;
    // `create_new` does not open through a link planted under the name.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    match written {
        Ok(()) => Ok(temp),
        Err(e) => {
            let _ = fs::remove_file(&temp);
            Err(e)
        }
    }
}
struct DialogGuard(Sender<Request>);
impl Drop for DialogGuard {
    fn drop(&mut self) {
        let _ = self.0.send(Request::SetDialog(false));
    }
}
/// The space `space` names, or the active one.
fn which(space: Option<&str>) -> Which<'_> {
    space.map_or(Which::Active, Which::Id)
}
/// The vault file of the space `space`, or of the active one.
pub fn vault_file(app: &AppHandle, space: Option<&str>) -> Result<Option<String>, Error> {
    Ok(load(&config(app)?)
        .space(which(space))
        .and_then(|space| space.vault_file.clone()))
}
fn set_vault_file(app: &AppHandle, space: Option<&str>, file: Option<String>) -> Result<(), Error> {
    edit(&config(app)?, |settings| {
        let id = settings
            .space(which(space))
            .ok_or(Error::NoFolder)?
            .id
            .clone();
        if let Some(space) = settings.space_mut(&id) {
            space.vault_file = file;
        }
        Ok(())
    })
}
pub fn clear_vault_file(app: &AppHandle, space: Option<&str>) -> Result<(), Error> {
    set_vault_file(app, space, None)
}
/// A file dialog owned by the panel, which stays shown until the guard drops. Owned, the picker stays
/// above the panel and does not open a second picker.
fn dialog(
    app: &AppHandle,
    requests: &Sender<Request>,
) -> Result<(DialogGuard, rfd::FileDialog), Error> {
    requests
        .send(Request::SetDialog(true))
        .map_err(Error::unexpected)?;
    let guard = DialogGuard(requests.clone());
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| Error::unexpected("main window missing"))?;
    Ok((guard, rfd::FileDialog::new().set_parent(&window)))
}
pub fn choose_vault_file(
    app: &AppHandle,
    requests: &Sender<Request>,
    space: Option<&str>,
) -> Result<Option<String>, Error> {
    let (_guard, dialog) = dialog(app, requests)?;
    if let Some(path) = dialog
        .add_filter("Cryptomator", &["cryptomator"])
        .pick_file()
    {
        validate_vault_file(&path)?;
        set_vault_file(app, space, Some(path.to_string_lossy().into_owned()))?;
    }
    vault_file(app, space)
}
/// Validate again at launch: the saved file can have been removed or replaced since selection.
fn validate_vault_file(path: &Path) -> Result<PathBuf, Error> {
    let extension = |path: &Path| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cryptomator"))
    };
    if !path.is_absolute() || !extension(path) {
        return Err(Error::InvalidVaultFile);
    }
    let target = fs::canonicalize(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            Error::VaultFileMissing
        } else {
            Error::from(error)
        }
    })?;
    if !extension(&target) || !target.is_file() {
        return Err(Error::InvalidVaultFile);
    }
    Ok(target)
}
pub fn unlock_vault(app: &AppHandle, space: Option<&str>) -> Result<(), Error> {
    let file = vault_file(app, space)?.ok_or(Error::InvalidVaultFile)?;
    let target = validate_vault_file(Path::new(&file))?;
    platform::external::open_file(app, &target.to_string_lossy())
}
pub fn choose(app: &AppHandle, requests: &Sender<Request>) -> Result<Option<Folder>, Error> {
    let (_guard, dialog) = dialog(app, requests)?;
    if let Some(path) = dialog.pick_folder() {
        choice(app, |config| choose_in(config, path))?;
    }
    folder(app)
}
/// Makes the space `id` the active one, as choosing its folder would.
pub fn switch_space(app: &AppHandle, id: &str) -> Result<Option<Folder>, Error> {
    if load(&config(app)?).active_space_id.as_deref() != Some(id) {
        choice(app, |config| {
            edit(config, |settings| {
                settings.space(Which::Id(id)).ok_or(Error::UnknownSpace)?;
                settings.active_space_id = Some(id.to_owned());
                Ok(())
            })
        })?;
    }
    folder(app)
}
/// Changes the notes folder in use with `change`, which the folder choice and the space switch share.
fn switch_folder(
    app: &AppHandle,
    change: impl FnOnce(&Path) -> Result<(), Error>,
) -> Result<(), Error> {
    // Waits for the panel's commands under way on the folder before, and refuses those issued on
    // it that come after (`issued`).
    let _issued = ISSUED.write().unwrap_or_else(|e| e.into_inner());
    // Before the settings change, and until it is done: no floating window, nor one still
    // opening, outlives the folder it showed, and none opens meanwhile. They reopen from
    // whichever folder is configured once this ends.
    let _switch = crate::floating::begin_switch(app);
    // Held from the settings change to the count, so work that checks the folder under it, such
    // as a link rewrite's token, never sees a choice half made.
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let changed = change(&config(app)?);
    if changed.is_ok() {
        // What the folder before left in memory goes, as when it leaves: a vault switched away
        // from may lock unwatched (0009). Its pending images stay where they are, including those
        // a send already took: it finds the count changed once it holds the lock.
        forget_unavailable();
        CHOSEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Another folder may come to the same path, such as a vault mounted where one was.
        *SHELL_REACH.lock().unwrap_or_else(|e| e.into_inner()) = None;
        crate::watch::stop();
        // The picker hid the preview already; this also ends a show validated in the old
        // folder.
        crate::preview::close(app);
        purge_trash(app);
    }
    changed
}
/// As `switch_folder`, then forgets at once the spaces kept in memory whose settings changed, such as
/// one whose folder was trusted again with another marker (`watch::prune_cached`).
fn choice(app: &AppHandle, change: impl FnOnce(&Path) -> Result<(), Error>) -> Result<(), Error> {
    let changed = switch_folder(app, change);
    crate::watch::prune_cached(app);
    changed
}
/// The user confirms that the folder at the configured path is the notes folder, as choosing it again
/// would, without leaving an editor whose text waits for it.
/// `space`: the space the user confirmed, refused (`FolderChanged`) if it is no longer the active one.
pub fn trust(app: &AppHandle, space: &str) -> Result<Option<Folder>, Error> {
    trust_active(app, space, false)?;
    folder(app)
}
/// `primary`: the space must also still be the primary one, as for the Scratchpad's trust.
fn trust_active(app: &AppHandle, space: &str, primary: bool) -> Result<(), Error> {
    // A choice: another folder may be accepted at the path, so what was issued on the one before
    // is refused, and floating windows close first. Decided under the choice's locks.
    choice(app, |config| {
        let settings = load(config);
        if settings.active_space_id.as_deref() != Some(space)
            || (primary && settings.primary_space_id.as_deref() != Some(space))
        {
            return Err(Error::FolderChanged);
        }
        trust_in(config, Which::Id(space))
    })?;
    rewatch(app);
    Ok(())
}
/// Watches the active folder again after a trust, which stopped its watch, as a listing would.
fn rewatch(app: &AppHandle) {
    let choices = folder_choices();
    let Ok(root) = root(app) else { return };
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    if folder_choices() == choices {
        crate::watch::ensure(app, &root);
    }
}
fn trust_in(config: &Path, which: Which) -> Result<(), Error> {
    let settings = load(config);
    let space = settings.space(which).ok_or(Error::NoFolder)?;
    match folder_availability(&space.folder) {
        Availability::Available => recognize_in(config, &space.id, &space.folder),
        Availability::Missing => Err(Error::FolderMissing),
        _ => Err(Error::FolderUnavailable),
    }
}
/// Applies `change` to the settings in `config`, saving them only if it succeeds.
fn edit<T>(
    config: &Path,
    change: impl FnOnce(&mut Settings) -> Result<T, Error>,
) -> Result<T, Error> {
    let _guard = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load(config);
    let answer = change(&mut settings)?;
    settings.normalize();
    save(config, &settings)?;
    Ok(answer)
}
/// The marker id of the folder at `path` just chosen, adopted or created; none for a folder that is
/// not available, which is never created. Called under `SETTINGS`.
fn chosen_id(path: &Path) -> Result<Option<String>, Error> {
    match folder_availability(path) {
        Availability::Available => Ok(Some(stamp(path)?)),
        _ => Ok(None),
    }
}
/// Choosing is the trusted moment: the folder's marker is adopted, or created if it has none, and its
/// id recorded. Choosing again is how a folder whose marker changed, or a new folder at the same path,
/// is accepted. An unavailable folder is recorded without an id, and is never created. The folder
/// becomes the active space's, or the first space's when there is none.
fn choose_in(config: &Path, path: PathBuf) -> Result<(), Error> {
    edit(config, |settings| {
        let folder_id = chosen_id(&path)?;
        if marker_taken(
            settings,
            folder_id.as_deref(),
            settings.active_space_id.as_deref(),
        ) {
            return Err(Error::SpaceExists);
        }
        match settings.active_space_id.clone() {
            Some(active) => {
                let space = settings.space_mut(&active).ok_or(Error::UnknownSpace)?;
                space.folder = path;
                space.folder_id = folder_id;
            }
            None => {
                let id = new_space_id();
                settings.spaces.push(Space {
                    id: id.clone(),
                    name: space_name(&path),
                    folder: path,
                    folder_id,
                    vault_file: settings.vault_file.take(),
                });
                settings.active_space_id = Some(id.clone());
                settings.primary_space_id = Some(id);
            }
        }
        Ok(())
    })
}
/// As choosing the folder of the space `id` again, while it is still at `path`.
fn recognize_in(config: &Path, id: &str, path: &Path) -> Result<(), Error> {
    edit(config, |settings| {
        let folder_id = chosen_id(path)?;
        if marker_taken(settings, folder_id.as_deref(), Some(id)) {
            return Err(Error::SpaceExists);
        }
        let space = settings
            .space_mut(id)
            .filter(|space| space.folder == path)
            .ok_or(Error::FolderChanged)?;
        space.folder_id = folder_id;
        Ok(())
    })
}
/// The folder of the space `which` for a command, checked against its marker as each command starts.
fn space_root(config: &Path, which: Which) -> Result<Root, Error> {
    let (_, path, opened) = open_configured(config, which).ok_or(Error::NoFolder)?;
    let (held, _) = opened.map_err(|state| match state {
        Availability::Missing => Error::FolderMissing,
        Availability::Unrecognized => Error::FolderUnrecognized,
        _ => Error::FolderUnavailable,
    })?;
    Ok(Root { path, _held: held })
}
/// The notes folder for a command, checked against its marker as each command starts. Legacy derived
/// data moves in once the folder is known to be the one chosen.
fn root_in(config: &Path) -> Result<Root, Error> {
    let root = space_root(config, Which::Active)?;
    {
        let _guard = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
        try_migrate_derived(&root.path, config);
    }
    Ok(root)
}
fn root(app: &AppHandle) -> Result<Root, Error> {
    root_in(&config(app)?)
}
/// A space as Preferences and the switcher show it.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceView {
    id: String,
    name: String,
    folder: String,
    vault_file: Option<String>,
}
/// The spaces in order, and which are active and primary.
#[derive(Serialize, Debug, PartialEq)]
pub struct Spaces {
    spaces: Vec<SpaceView>,
    active: Option<String>,
    primary: Option<String>,
}
fn spaces_in(config: &Path) -> Spaces {
    let settings = load(config);
    Spaces {
        spaces: settings
            .spaces
            .into_iter()
            .map(|space| SpaceView {
                id: space.id,
                name: space.name,
                folder: space.folder.to_string_lossy().into_owned(),
                vault_file: space.vault_file,
            })
            .collect(),
        active: settings.active_space_id,
        primary: settings.primary_space_id,
    }
}
pub fn spaces(app: &AppHandle) -> Result<Spaces, Error> {
    Ok(spaces_in(&config(app)?))
}
/// Adds a space for a folder the user picks, after the others, without switching to it. The UI
/// offers it once a first space exists, chosen as the notes folder (`choose`).
pub fn add_space(app: &AppHandle, requests: &Sender<Request>) -> Result<Spaces, Error> {
    let (_guard, dialog) = dialog(app, requests)?;
    if let Some(path) = dialog.pick_folder() {
        add_space_in(&config(app)?, path)?;
    }
    spaces(app)
}
/// Choosing is the trusted moment, as in `choose_in`.
fn add_space_in(config: &Path, path: PathBuf) -> Result<(), Error> {
    edit(config, |settings| {
        if settings
            .spaces
            .iter()
            .any(|space| same_name(&space.folder, &path))
        {
            return Err(Error::SpaceExists);
        }
        let folder_id = chosen_id(&path)?;
        if marker_taken(settings, folder_id.as_deref(), None) {
            return Err(Error::SpaceExists);
        }
        settings.spaces.push(Space {
            id: new_space_id(),
            name: space_name(&path),
            folder: path,
            folder_id,
            vault_file: None,
        });
        Ok(())
    })
}
/// Whether a space other than `except` records the marker id `id`: a folder copied with its
/// `.docdock`, or a junction to another space's folder, which would pass as that space's in every
/// identity check. Every place that records a space's marker checks it: adding, choosing,
/// trusting and adoption (`open_chosen`).
fn marker_taken(settings: &Settings, id: Option<&str>, except: Option<&str>) -> bool {
    id.is_some_and(|id| {
        settings.spaces.iter().any(|space| {
            Some(space.id.as_str()) != except && space.folder_id.as_deref() == Some(id)
        })
    })
}
/// Renames the space `id`; a blank name keeps the one it had.
pub fn rename_space(app: &AppHandle, id: &str, name: &str) -> Result<Spaces, Error> {
    edit(&config(app)?, |settings| {
        let space = settings.space_mut(id).ok_or(Error::UnknownSpace)?;
        if !name.trim().is_empty() {
            space.name = name.trim().to_owned();
        }
        Ok(())
    })?;
    spaces(app)
}
/// Moves the space `id` to `index` in the order, which the switcher's Alt+1…9 follow.
pub fn move_space(app: &AppHandle, id: &str, index: usize) -> Result<Spaces, Error> {
    edit(&config(app)?, |settings| move_space_in(settings, id, index))?;
    spaces(app)
}
fn move_space_in(settings: &mut Settings, id: &str, index: usize) -> Result<(), Error> {
    let from = settings
        .spaces
        .iter()
        .position(|space| space.id == id)
        .ok_or(Error::UnknownSpace)?;
    let space = settings.spaces.remove(from);
    let index = index.min(settings.spaces.len());
    settings.spaces.insert(index, space);
    Ok(())
}
/// Forgets the space `id`; its folder stays as it is. The active and the primary space stay.
pub fn remove_space(app: &AppHandle, id: &str) -> Result<Spaces, Error> {
    edit(&config(app)?, |settings| remove_space_in(settings, id))?;
    crate::watch::prune_cached(app);
    spaces(app)
}
fn remove_space_in(settings: &mut Settings, id: &str) -> Result<(), Error> {
    if settings.active_space_id.as_deref() == Some(id)
        || settings.primary_space_id.as_deref() == Some(id)
    {
        return Err(Error::SpaceInUse);
    }
    let before = settings.spaces.len();
    settings.spaces.retain(|space| space.id != id);
    if settings.spaces.len() == before {
        return Err(Error::UnknownSpace);
    }
    Ok(())
}
/// Makes the space `id` the one whose folder holds the Scratchpad. Each space keeps its own
/// `_scratchpad/`; none is moved or overwritten.
pub fn set_primary_space(app: &AppHandle, id: &str) -> Result<Spaces, Error> {
    // As a choice for the Scratchpad: never between a trust's check and its marker write.
    let _issued = ISSUED.write().unwrap_or_else(|e| e.into_inner());
    edit(&config(app)?, |settings| set_primary_in(settings, id))?;
    spaces(app)
}
/// The new primary space goes first in the order; moving it later keeps it where it is put.
fn set_primary_in(settings: &mut Settings, id: &str) -> Result<(), Error> {
    move_space_in(settings, id, 0)?;
    settings.primary_space_id = Some(id.to_owned());
    Ok(())
}
/// Whether the space `id` holds a Scratchpad file, for the question before it becomes primary;
/// `None` when its folder cannot be read or is not the one chosen, so it may.
pub fn space_has_scratchpad(app: &AppHandle, id: &str) -> Result<Option<bool>, Error> {
    // The folder is only read here: drafts an earlier version left in `DERIVED` count as well.
    Ok(space_root(&config(app)?, Which::Id(id)).ok().map(|root| {
        SCRATCHPAD_FILES
            .iter()
            .any(|file| exists(&root.join(SCRATCHPAD_DIR).join(file)))
            || LEGACY_SCRATCHPAD_FILES
                .iter()
                .any(|file| exists(&root.join(DERIVED).join(file)))
    }))
}
/// A note of a space other than the active one, for one cross-space search (decision 0017).
#[derive(Serialize, Debug, PartialEq)]
pub struct OtherNote {
    path: String,
    name: String,
    modified: u64,
    created: u64,
    /// `None` when the note cannot be read as the active space's search reads it (too large, not
    /// UTF-8, outside the folder): as there, only its name is searchable.
    text: Option<String>,
}
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceNotes {
    space_id: String,
    space_name: String,
    notes: Vec<OtherNote>,
}
/// A space not searched, and why; never read, so nothing of it is known but its name.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkippedSpace {
    space_id: String,
    space_name: String,
    reason: Availability,
}
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct OtherSpaces {
    spaces: Vec<SpaceNotes>,
    skipped: Vec<SkippedSpace>,
}
/// Reads every note of each space but the active one, for the UI to match once and drop. Only a
/// folder that is available and passes its marker check is listed and read, with the listing and
/// reading rules of the active space; any other is reported as skipped, and never created. Nothing
/// is kept once this answers.
fn search_other_spaces_in(config: &Path) -> OtherSpaces {
    let settings = load(config);
    let mut answer = OtherSpaces::default();
    for space in &settings.spaces {
        if settings.active_space_id.as_deref() == Some(&space.id) {
            continue;
        }
        let read = open_chosen(config, &space.id, &space.folder, space.folder_id.as_deref())
            .and_then(|(held, _)| {
                let root = Root {
                    path: space.folder.clone(),
                    _held: held,
                };
                space_notes(&root).map_err(|_| Availability::Unavailable)
            });
        match read {
            Ok(notes) => answer.spaces.push(SpaceNotes {
                space_id: space.id.clone(),
                space_name: space.name.clone(),
                notes,
            }),
            Err(reason) => answer.skipped.push(SkippedSpace {
                space_id: space.id.clone(),
                space_name: space.name.clone(),
                reason,
            }),
        }
    }
    still_there(&load(config), &mut answer);
    answer
}
/// A space that left once read, such as a vault locked while the other spaces were read, is answered
/// as not searched: what it held never reaches the UI after it locked (0009).
fn still_there(settings: &Settings, answer: &mut OtherSpaces) {
    let (kept, gone): (Vec<_>, Vec<_>) =
        std::mem::take(&mut answer.spaces)
            .into_iter()
            .partition(|read| {
                settings
                    .space(Which::Id(&read.space_id))
                    .is_some_and(|space| {
                        // The marker too: a locked vault can leave a readable empty folder.
                        folder_availability(&space.folder) == Availability::Available
                            && space.folder_id.is_some()
                            && read_marker(&space.folder).ok().flatten() == space.folder_id
                    })
            });
    answer.spaces = kept;
    answer
        .skipped
        .extend(gone.into_iter().map(|read| SkippedSpace {
            space_id: read.space_id,
            space_name: read.space_name,
            reason: Availability::Unavailable,
        }));
}
/// The notes `list` finds in `root`, each read as `read_resolved_note` reads a note.
fn space_notes(root: &Root) -> Result<Vec<OtherNote>, Error> {
    let listing = list(root)?;
    let real = root.real()?;
    Ok(listing
        .notes
        .into_iter()
        .map(|note| OtherNote {
            text: read_resolved_note(&real, &note.path).ok(),
            path: note.path,
            name: note.name,
            modified: note.modified,
            created: note.created,
        })
        .collect())
}
pub fn search_other_spaces(app: &AppHandle) -> Result<OtherSpaces, Error> {
    Ok(search_other_spaces_in(&config(app)?))
}
pub(crate) fn markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
}
/// Whether a change at `path` can alter what the UI shows: not inside a hidden folder or
/// `_scratchpad`, which listing skips, and not a temporary or backup file a write creates next to its
/// target.
pub fn shown_change(root: &Path, path: &Path) -> bool {
    // Only folders below `root`, as listing does: the root may sit inside a hidden folder, and a file
    // such as `.ideas.md` is listed.
    let hidden = path.strip_prefix(root).is_ok_and(|relative| {
        in_scratchpad(relative)
            || relative.parent().is_some_and(|folders| {
                folders
                    .components()
                    .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
            })
    });
    let working = path
        .extension()
        .is_some_and(|e| e == TEMP_SUFFIX || e == BACKUP_SUFFIX);
    !hidden && !working
}
/// Visits every file and folder below `dir`, a notes folder, each folder before what it holds,
/// skipping hidden folders and `_scratchpad`; `visit` hears whether the entry is a folder. `is_dir`
/// and `is_file` are false for symlinks and junctions, so they are never followed. A subfolder that
/// cannot be read, such as one without permission or `System Volume Information` at a drive root,
/// hides only what it holds: it is answered instead of failing the walk. `dir` itself failing is an error.
fn walk(dir: &Path, visit: &mut impl FnMut(&fs::DirEntry, bool)) -> Result<Vec<PathBuf>, Error> {
    let _reading = reading(dir);
    let mut skipped = Vec::new();
    walk_entries(fs::read_dir(dir)?, true, visit, &mut skipped)?;
    Ok(skipped)
}
/// `top`: the entries are those of the notes folder itself.
fn walk_entries(
    entries: fs::ReadDir,
    top: bool,
    visit: &mut impl FnMut(&fs::DirEntry, bool),
    skipped: &mut Vec<PathBuf>,
) -> io::Result<()> {
    for entry in entries {
        let entry = entry?;
        let ty = entry.file_type()?;
        let name = entry.file_name();
        if ty.is_file() {
            visit(&entry, false);
        } else if ty.is_dir()
            && !name.to_string_lossy().starts_with('.')
            && !(top && name.eq_ignore_ascii_case(SCRATCHPAD_DIR))
        {
            let path = entry.path();
            match fs::read_dir(&path) {
                Ok(inner) => {
                    visit(&entry, true);
                    if walk_entries(inner, false, visit, skipped).is_err() {
                        skipped.push(path);
                    }
                }
                Err(_) => skipped.push(path),
            }
        }
    }
    Ok(())
}
/// Sorts `/` paths as the UI lists them: ignoring case, then exactly, so the order never depends on
/// the disk's.
fn sort_paths<T>(items: &mut [T], path: impl Fn(&T) -> &str) {
    items.sort_by_cached_key(|item| {
        let path = path(item);
        (path.to_lowercase(), path.to_owned())
    });
}
/// The path the UI uses: relative to `root`, with `/`.
pub(crate) fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
/// The notes below a folder, and the subfolders that could not be read.
#[derive(Serialize)]
pub struct Listing {
    notes: Vec<Note>,
    /// As `/` paths relative to the notes folder, sorted as notes are.
    skipped: Vec<String>,
}
/// The dates come from the listing itself: on Windows a directory entry carries them, so a large
/// folder costs no extra call per note.
fn list(root: &Path) -> Result<Listing, Error> {
    let mut notes = Vec::new();
    let skipped = walk(root, &mut |entry, folder| {
        let path = entry.path();
        if folder || !markdown(&path) {
            return;
        }
        let metadata = entry.metadata().ok();
        let modified = metadata.as_ref().and_then(|m| millis(m.modified()));
        notes.push(Note {
            path: relative(root, &path),
            name: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            created: metadata
                .and_then(|m| millis(m.created()))
                .or(modified)
                .unwrap_or(0),
            modified: modified.unwrap_or(0),
        });
    })?;
    sort_paths(&mut notes, |note| &note.path);
    let mut skipped: Vec<String> = skipped.iter().map(|path| relative(root, path)).collect();
    sort_paths(&mut skipped, |path| path);
    Ok(Listing { notes, skipped })
}
/// Listing is what the UI does on opening a folder, so it also starts watching it.
pub fn list_for(app: &AppHandle) -> Result<Listing, Error> {
    let choices = folder_choices();
    let root = root(app)?;
    {
        // A folder choice since the root was opened stopped the watch for the folder now chosen;
        // a late listing must not bring back the one before. `SAVING` orders this with the choice.
        let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        if folder_choices() == choices {
            crate::watch::ensure(app, &root);
        }
    }
    list(&root)
}
/// `DERIVED` anywhere, or the Scratchpad's folder: no note command reaches either.
fn internal_path(path: &Path) -> bool {
    in_scratchpad(path)
        || path.components().any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(DERIVED))
        })
}
/// Refuses an existing folder `dir` below `root` that really is internal, as an 8.3 short name such
/// as `_SCRAT~1` reaches `_scratchpad` past `checked`'s look at the names alone.
fn refuse_internal(root: &Path, dir: &Path) -> Result<(), Error> {
    let real = dir.canonicalize()?;
    let relative = real
        .strip_prefix(root.canonicalize()?)
        .map_err(|_| Error::OutsideFolder)?;
    if internal_path(relative) {
        return Err(Error::InvalidPath);
    }
    Ok(())
}
/// A path the UI sent, before it touches the disk: relative, with `/`, only plain names and `allowed`.
fn checked(relative: &str, allowed: fn(&Path) -> bool) -> Result<&Path, Error> {
    let path = Path::new(relative);
    if internal_path(path)
        || relative.contains(':')
        || relative.contains('\\')
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        || !allowed(path)
    {
        return Err(Error::InvalidPath);
    }
    Ok(path)
}
/// `allowed` applies to both the request and canonical target: an 8.3 short name or symlink inside
/// the folder can change the requested extension to a different real extension.
fn resolve(root: &Path, relative: &str, allowed: fn(&Path) -> bool) -> Result<PathBuf, Error> {
    resolve_below(&root.canonicalize()?, relative, allowed)
}
/// `resolve` with `root` already canonical, for a caller that resolves many paths.
fn resolve_below(
    root: &Path,
    relative: &str,
    allowed: fn(&Path) -> bool,
) -> Result<PathBuf, Error> {
    let path = checked(relative, allowed)?;
    let target = root.join(path).canonicalize()?;
    if !target.starts_with(root) || !target.is_file() || !allowed(&target) {
        return Err(Error::OutsideFolder);
    }
    if internal_path(
        target
            .strip_prefix(root)
            .map_err(|_| Error::OutsideFolder)?,
    ) {
        return Err(Error::InvalidPath);
    }
    Ok(target)
}
pub(crate) fn too_large(size: u64) -> Result<(), Error> {
    if size > MAX_NOTE_BYTES {
        return Err(Error::TooLarge {
            size_mb: size / 1_048_576,
            limit_mb: MAX_NOTE_BYTES / 1_048_576,
        });
    }
    Ok(())
}
/// A note's bytes, refused over `MAX_NOTE_BYTES` and never read past it, so a file growing during the
/// read is refused too.
fn read_bytes(path: &Path) -> Result<Vec<u8>, Error> {
    read_note_bytes(fs::File::open(path)?)
}

fn read_note_bytes(file: fs::File) -> Result<Vec<u8>, Error> {
    too_large(file.metadata()?.len())?;
    let mut bytes = Vec::new();
    file.take(MAX_NOTE_BYTES + 1).read_to_end(&mut bytes)?;
    too_large(bytes.len() as u64)?;
    Ok(bytes)
}
fn read_note(path: &Path) -> Result<String, Error> {
    String::from_utf8(read_bytes(path)?).map_err(|_| Error::NotUtf8)
}
/// Reads a note below the real path of its folder, with the same limit as `read_bytes`.
fn read_resolved_note(real: &Path, relative: &str) -> Result<String, Error> {
    String::from_utf8(read_resolved(real, relative)?.1).map_err(|_| Error::NotUtf8)
}

fn read_resolved(real: &Path, relative: &str) -> Result<(PathBuf, Vec<u8>), Error> {
    let _reading = reading(real);
    let (target, file) = open_resolved(real, relative, markdown)?;
    Ok((target, read_note_bytes(file)?))
}

/// A junction swapped in after resolution is refused when the open handle names a different file.
fn open_resolved(
    real: &Path,
    relative: &str,
    allowed: fn(&Path) -> bool,
) -> Result<(PathBuf, fs::File), Error> {
    let target = resolve_below(real, relative, allowed)?;
    let file = platform::open_plain_file(&target)?;
    if platform::final_path(&file)? != target {
        return Err(Error::OutsideFolder);
    }
    Ok((target, file))
}
/// Identifies the exact bytes the editor loaded. Hashing the content, rather than using mtime and size,
/// also catches same-size edits and tools that preserve mtime. Tokens are never persisted, so the
/// unspecified `DefaultHasher` algorithm only needs to be stable within one run.
fn version(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    format!("{:016x}", hasher.finish())
}
fn note_created(path: &Path) -> Result<u64, Error> {
    let metadata = fs::metadata(path)?;
    Ok(millis(metadata.created())
        .or_else(|| millis(metadata.modified()))
        .or_else(|| millis(Ok(std::time::SystemTime::now())))
        .unwrap_or(0))
}
pub fn open(app: &AppHandle, path: &str) -> Result<OpenNote, Error> {
    let real = root(app)?.real()?;
    let text = read_resolved_note(&real, path)?;
    Ok(OpenNote {
        created: note_created(&resolve_below(&real, path, markdown)?)?,
        version: version(text.as_bytes()),
        text,
    })
}
/// Reads many notes at once for the search index, with the same path rules as `open`. A note that
/// cannot be read (gone, too large, not UTF-8, outside the folder) is left out; the rest are returned.
fn read_many(root: &Path, paths: &[String]) -> Vec<NoteText> {
    let Ok(root) = root.canonicalize() else {
        return Vec::new();
    };
    let _reading = reading(&root);
    paths
        .iter()
        .filter_map(|relative| {
            let path = resolve_below(&root, relative, markdown).ok()?;
            let text = read_note(&path).ok()?;
            Some(NoteText {
                path: relative.clone(),
                text,
                modified: modified(&path),
            })
        })
        .collect()
}
pub fn texts(app: &AppHandle, paths: &[String]) -> Result<Vec<NoteText>, Error> {
    Ok(read_many(&root(app)?, paths))
}
/// Serializes saves so the conflict check and the write are not interleaved within the app.
static SAVING: Mutex<()> = Mutex::new(());
/// The app's own reads below the notes folder: listing, notes and images. Windows refuses to rename a
/// folder while a handle is open below it (`ERROR_ACCESS_DENIED`, on NTFS as on a vault mounted by
/// WinFsp), and reads that a save sets off, such as the listing and texts reread on its change event
/// or the images of the card it leaves, overlap a move started right after. A move takes this for
/// writing once it holds `SAVING`, so it waits for those reads and holds new ones back. Readers take
/// it only around the disk access, without taking any other lock meanwhile, and never twice. One
/// lock per folder read from, by its real path: a read of another space, or of the folder before a
/// switch that hangs on a share, never holds up a move here.
static READING: Mutex<Vec<(PathBuf, &'static RwLock<()>)>> = Mutex::new(Vec::new());
/// The reads lock of the folder `root`; a few folders only, kept for the process.
fn reads_of(root: PathBuf) -> &'static RwLock<()> {
    let mut known = READING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, lock)) = known.iter().find(|(at, _)| *at == root) {
        return lock;
    }
    let lock: &'static RwLock<()> = Box::leak(Box::new(RwLock::new(())));
    known.push((root, lock));
    lock
}
fn reading(root: &Path) -> RwLockReadGuard<'static, ()> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    reads_of(root).read().unwrap_or_else(|e| e.into_inner())
}
/// Waits for the reads of every folder that holds `path` and holds new ones back, in path order so
/// two moves never wait on each other.
fn writing(path: &Path) -> Vec<RwLockWriteGuard<'static, ()>> {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let mut locks: Vec<_> = READING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|(root, _)| path.starts_with(root))
        .cloned()
        .collect();
    locks.sort_by(|a, b| a.0.cmp(&b.0));
    locks
        .into_iter()
        .map(|(_, lock)| lock.write().unwrap_or_else(|e| e.into_inner()))
        .collect()
}
/// The longest pause between the attempts of `patiently`; they add up to about 1.5 s.
const MOVE_PATIENCE: Duration = Duration::from_millis(800);
/// Runs `attempt` again for a moment while it fails as `retry` accepts, such as while another process
/// still has the item, or a file below the folder, open: a scanner or indexer opening the note just
/// saved, or a vault's file system still closing it.
fn patiently<T>(
    mut attempt: impl FnMut() -> io::Result<T>,
    retry: impl Fn(&io::Error) -> bool,
) -> io::Result<T> {
    let mut pause = Duration::from_millis(50);
    loop {
        match attempt() {
            Err(error) if pause <= MOVE_PATIENCE && retry(&error) => {
                thread::sleep(pause);
                pause *= 2;
            }
            done => return done,
        }
    }
}
/// A note or folder the app moves, open from its checks to its rename (`platform::open_to_move`), so
/// no other process can put another item in its place meanwhile. `id`: its file identity, `None` if
/// it cannot be read.
struct Held {
    file: fs::File,
    id: Option<String>,
}
/// Opens the note or folder at `path` for its move. With `undo`, the identity the move it takes back
/// answered, it must still be that item, as the app's own saves since left it (`MOVED`):
/// `MovedSince` if it is not, or if nothing is at `path`.
fn hold_moved(path: &Path, folder: bool, undo: Option<&str>) -> Result<Held, Error> {
    let file = patiently(|| platform::open_to_move(path, folder), platform::in_use);
    let file = match file {
        Err(error) if undo.is_some() && error.kind() == io::ErrorKind::NotFound => {
            return Err(Error::MovedSince);
        }
        file => file?,
    };
    let id = platform::file_id(&file).ok();
    if let Some(answered) = undo
        && (id.is_none() || id != moved_identity(answered))
    {
        return Err(Error::MovedSince);
    }
    Ok(Held { file, id })
}
/// The bytes of a held note, read through its handle.
fn read_held(held: &Held) -> Result<Vec<u8>, Error> {
    too_large(held.file.metadata()?.len())?;
    let mut bytes = Vec::new();
    (&held.file).read_to_end(&mut bytes)?;
    Ok(bytes)
}
/// Renames the held note or folder at `from` to `to`, while no read of the app's own is open
/// (`READING`), never over anything: a taken name is never retried, a case-only change is.
fn rename_held(held: &Held, from: &Path, to: &Path) -> io::Result<()> {
    let _reads = writing(from);
    patiently(
        || platform::rename_open(&held.file, to),
        |error| platform::in_use(error) && (!exists(to) || same_name(from, to)),
    )
}
/// A note or folder moved in this panel session, for the Undo of its move: the identity the move
/// answered, and the one it has now. A save replaces the note's file (`ReplaceFileW`), which gives it
/// another; the app's own saves follow it here (`resaved`), so their Undo still finds the note, while
/// a file another app put in its place is never taken for it.
struct Moved {
    answered: String,
    now: String,
}
static MOVED: Mutex<Vec<Moved>> = Mutex::new(Vec::new());
fn moved() -> std::sync::MutexGuard<'static, Vec<Moved>> {
    MOVED.lock().unwrap_or_else(|e| e.into_inner())
}
/// Remembers the item a move just took, with its identity `id`, under `SAVING`; not if the panel
/// session the move began in (`session`) ended meanwhile, since `forget_deleted` already cleared it.
fn remember_moved(id: &str, session: u64) {
    // Held while inserting, so `forget_deleted` cannot clear in between.
    let trash = deleted();
    if trash.session != session {
        return;
    }
    let mut moved = moved();
    moved.retain(|m| m.answered != id);
    moved.push(Moved {
        answered: id.to_owned(),
        now: id.to_owned(),
    });
}
/// The identity now of the item whose move answered `answered`, if it is still remembered.
fn moved_identity(answered: &str) -> Option<String> {
    moved()
        .iter()
        .find(|m| m.answered == answered)
        .map(|m| m.now.clone())
}
/// A save of the app's own replaced the file `old` with `new`.
fn resaved(old: &str, new: &str) {
    for m in moved().iter_mut().filter(|m| m.now == old) {
        m.now = new.to_owned();
    }
}
/// Counts the folders chosen, under `SAVING`, so work that started on the folder before a choice
/// can tell once it holds the lock.
static CHOSEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn folder_choices() -> u64 {
    CHOSEN.load(std::sync::atomic::Ordering::SeqCst)
}
/// Asks the shell, before a delete takes `ISSUED`, whether it reaches the folder, so a slow answer
/// (seconds on a WinFsp vault) does not hold a choice back; the delete then finds it remembered.
pub fn warm_bin(app: &AppHandle) {
    if let Ok(root) = root(app) {
        bin_reachable(&root);
    }
}
/// Held for reading through each command the panel issues on paths from its listing, and for
/// writing by a folder choice, before `SAVING` in both: a command never spans a choice.
static ISSUED: RwLock<()> = RwLock::new(());
/// A panel command on paths it listed while `chosen` folder choices were counted (`Folder`). Held
/// until the command ends; `FolderChanged` if a folder was chosen since, as a space switch that
/// came between the action and its command: its paths would name notes of the folder now chosen.
pub struct Issued {
    _held: RwLockReadGuard<'static, ()>,
}
pub fn issued(chosen: u64) -> Result<Issued, Error> {
    let guard = ISSUED.read().unwrap_or_else(|e| e.into_inner());
    if folder_choices() != chosen {
        return Err(Error::FolderChanged);
    }
    Ok(Issued { _held: guard })
}
/// Writes `content` only if the file still holds the version identified by `base`. The early check
/// avoids a write in the common cases; `replace_note` confirms it against the version actually replaced.
fn save_note_in(root: &Path, relative: &str, content: &str, base: &str) -> Result<Saved, Error> {
    write_note_in(root, relative, content, base, true)
}
/// As `save_note_in`, but a missing note answers `Conflict` instead of being recreated when
/// `recreate` is false: for a change the app makes on its own, which must not bring back a note
/// deleted or renamed elsewhere.
fn write_note_in(
    root: &Path,
    relative: &str,
    content: &str,
    base: &str,
    recreate: bool,
) -> Result<Saved, Error> {
    too_large(content.len() as u64)?;
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    write_note_locked(root, relative, content, base, recreate)
}
/// `write_note_in` for a caller already holding `SAVING`.
fn write_note_locked(
    root: &Path,
    relative: &str,
    content: &str,
    base: &str,
    recreate: bool,
) -> Result<Saved, Error> {
    if reserved(root, relative) {
        return Ok(Saved::Conflict);
    }
    let target = match resolve(root, relative, markdown) {
        Ok(target) if !base.is_empty() => target,
        Ok(_) => return Ok(Saved::Conflict),
        Err(_) if !exists(&root.join(relative)) => {
            if !recreate {
                return Ok(Saved::Conflict);
            }
            return recreate_note(root, relative, content.as_bytes());
        }
        Err(error) => return Err(error),
    };
    let current = match read_bytes(&target) {
        Ok(current) => current,
        Err(_) if !exists(&target) && !recreate => return Ok(Saved::Conflict),
        Err(_) if !exists(&target) => return recreate_note(root, relative, content.as_bytes()),
        Err(error) => return Err(error),
    };
    if current == content.as_bytes() {
        return Ok(Saved::Saved {
            version: version(&current),
        });
    }
    if version(&current) != base {
        return Ok(Saved::Conflict);
    }
    replace_note(&target, content.as_bytes(), base, false)
}
/// Empty base expects absence; recreation never replaces a file that took the name.
fn recreate_note(root: &Path, relative: &str, content: &[u8]) -> Result<Saved, Error> {
    let path = checked(relative, markdown)?;
    let root = root.canonicalize()?;
    let target = root.join(path);
    let parent = target.parent().ok_or(Error::InvalidPath)?;
    let _held = hold_ancestry(parent)?;
    if !parent.canonicalize()?.starts_with(&root) {
        return Err(Error::OutsideFolder);
    }
    refuse_internal(&root, parent)?;
    if exists(&target) {
        return Ok(Saved::Conflict);
    }
    let temp = write_temp(&target, content)?;
    if let Err(error) = platform::move_new(&temp, &target) {
        // Still ours under the temp name; after a move, the name may be another save's.
        let _ = fs::remove_file(&temp);
        return if exists(&target) {
            Ok(Saved::Conflict)
        } else {
            Err(error.into())
        };
    }
    Ok(Saved::Saved {
        version: version(content),
    })
}
/// Replaces `target` with `content` through `ReplaceFileW`, which moves the replaced file to a backup:
/// those are exactly the bytes that were overwritten, even if another app wrote after the check above.
/// `exact`: `Saved` only if the file replaced was `base`; one that already held `content` under another
/// version goes back and answers `Conflict`, as any other external version does.
fn replace_note(target: &Path, content: &[u8], base: &str, exact: bool) -> Result<Saved, Error> {
    let fail = |e: io::Error| Error::SaveFailed {
        detail: e.to_string(),
    };
    let backup = sibling(target, BACKUP_SUFFIX).map_err(fail)?;
    let temp = write_temp(target, content).map_err(fail)?;
    // A moved note keeps its Undo across the save: only read while one is remembered (`MOVED`).
    let identity = |path: &Path| {
        platform::open_plain_file(path)
            .and_then(|file| platform::file_id(&file))
            .ok()
    };
    let tracked = !moved().is_empty();
    let fresh = tracked.then(|| identity(&temp)).flatten();
    if let Err(e) = replace(target, &temp, &backup) {
        // Still ours: the target never took it.
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    // The backup is the file replaced, its bytes and identity, until `settle` decides.
    let replaced = tracked.then(|| identity(&backup)).flatten();
    let saved = settle(target, &backup, content, base, exact);
    if let (Ok(Saved::Saved { .. }), Some(old), Some(new)) = (&saved, replaced, fresh) {
        resaved(&old, &new);
    }
    saved
}
/// `ReplaceFileW` with its failures undone. `ERROR_UNABLE_TO_REMOVE_REPLACED` and
/// `ERROR_UNABLE_TO_MOVE_REPLACEMENT` (with a backup name) leave every file under its own name;
/// `ERROR_UNABLE_TO_MOVE_REPLACEMENT_2` leaves `target` under the `backup` name, so it is moved back.
/// Checking the names instead of the code also covers undocumented failures.
fn replace(target: &Path, replacement: &Path, backup: &Path) -> Result<(), Error> {
    let Err(error) = platform::replace_file(target, replacement, backup) else {
        return Ok(());
    };
    // `move_new` refuses to overwrite: if something took the name meanwhile, both files stay.
    if exists(backup)
        && let Err(undo) = platform::move_new(backup, target)
    {
        return Err(Error::PreviousKept {
            path: display(backup),
            detail: format!("{error}; {undo}"),
        });
    }
    Err(Error::SaveFailed {
        detail: error.to_string(),
    })
}
fn display(path: &Path) -> String {
    path.display().to_string()
}
/// Decides the save after the replace: `target` holds `content` and `backup` the replaced file. If the
/// backup is not `base`, an external write slipped in: it goes back to `target`, our copy is discarded
/// (the editor keeps the text) and the answer is a conflict. A version is deleted only once an identical
/// copy is at `target` or, for `content`, in the editor; anything else stays on disk and is reported.
/// `exact`: as for `replace_note`.
fn settle(
    target: &Path,
    backup: &Path,
    content: &[u8],
    base: &str,
    exact: bool,
) -> Result<Saved, Error> {
    if discard_if(backup, |old| {
        (!exact && old == content) || version(old) == base
    }) {
        return Ok(Saved::Saved {
            version: version(content),
        });
    }
    let ours = sibling(target, BACKUP_SUFFIX).map_err(|e| Error::ExternalKept {
        path: display(backup),
        detail: e.to_string(),
    })?;
    swap_back(target, backup, &ours)?;
    if discard_if(&ours, |copy| copy == content) {
        return Ok(Saved::Conflict);
    }
    Err(Error::OursKept {
        path: display(&ours),
    })
}
/// Moves `target` aside to `ours` and `backup` back to `target`. The backup is the original file itself,
/// so its identity returns with it, and renaming works while another app still has it open, where
/// `ReplaceFileW` fails with a sharing violation. The name is absent for an instant between the renames.
fn swap_back(target: &Path, backup: &Path, ours: &Path) -> Result<(), Error> {
    let external = |error: io::Error| Error::ExternalKept {
        path: display(backup),
        detail: error.to_string(),
    };
    platform::move_new(target, ours).map_err(external)?;
    platform::move_new(backup, target).map_err(|error| match platform::move_new(ours, target) {
        Ok(()) => external(error),
        Err(undo) => Error::ExternalAndOursKept {
            external: display(backup),
            ours: display(ours),
            detail: format!("{error}; {undo}"),
        },
    })
}
/// Deletes `path` only if `matches` accepts its bytes, read through a handle no other process shares,
/// so nothing writes between the check and the delete. A file still open elsewhere may still change, so
/// it is kept; a few short retries let a scanner or sync client close it first.
fn discard_if(path: &Path, matches: impl Fn(&[u8]) -> bool) -> bool {
    for _ in 0..5 {
        match platform::open_exclusive(path) {
            Ok(Some(mut file)) => {
                // Bounded as a note is: a larger file matches no note's version and stays.
                let mut bytes = Vec::new();
                return (&mut file)
                    .take(MAX_NOTE_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .is_ok()
                    && bytes.len() as u64 <= MAX_NOTE_BYTES
                    && matches(&bytes)
                    && platform::delete_on_close(&file).is_ok();
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
    false
}
pub fn save_note(app: &AppHandle, path: &str, content: &str, base: &str) -> Result<Saved, Error> {
    save_note_in(&root(app)?, path, content, base)
}
pub fn rewrite_note(
    app: &AppHandle,
    path: &str,
    content: &str,
    base: &str,
) -> Result<Saved, Error> {
    write_note_in(&root(app)?, path, content, base, false)
}
/// As `rewrite_note`, refused with `NoteEditing` while the panel or a post-it edits the note. The
/// lease is checked and held through the write, after `SAVING` as the lock order requires, so an
/// editor cannot start between the check and the write.
pub fn rewrite_unedited(
    app: &AppHandle,
    path: &str,
    content: &str,
    base: &str,
) -> Result<Saved, Error> {
    let root = root(app)?;
    too_large(content.len() as u64)?;
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    crate::floating::with_unedited(path, || {
        write_note_locked(&root, path, content, base, false)
    })
    .unwrap_or(Err(Error::NoteEditing))
}
/// Renames the note `from` to `to`, in the same folder. See `relocate`.
fn rename_note_in(
    root: &Path,
    from: &str,
    to: &str,
    base: &str,
    title: (&str, &str),
) -> Result<(), Error> {
    if Path::new(from).parent() != Path::new(to).parent() {
        return Err(Error::InvalidPath);
    }
    relocate(root, from, to, base, title, None).map(|_| ())
}
/// Moves the note `from` to `to`, in another folder that is not hidden, keeping the link text of its
/// pinned items. See `relocate`. The folder must exist, unless this is the Undo of a move (`undo`):
/// then the missing folders are created inside `root`, as Unarchive does.
fn move_note_in(
    root: &Path,
    from: &str,
    to: &str,
    base: &str,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let folder = Path::new(to).parent().unwrap_or(Path::new(""));
    let hidden = folder
        .components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
    let current = Path::new(from).parent().unwrap_or(Path::new(""));
    if hidden || same_name(folder, current) {
        return Err(Error::InvalidPath);
    }
    // An empty new title never replaces a link text.
    relocate(root, from, to, base, ("", ""), undo)
}
/// Moves the note `from` to `to`, never over another file: a taken name answers `RenameConflict`, as
/// do a note that no longer holds `base` and a path a deleted note reserves. A case-only change renames
/// the same file. Pinned items of `from` follow it; `title` is the old and new title for their link
/// text. If they cannot, the answer is `PinnedNotRenamed`: the note is moved all the same. `undo` and
/// the answer as for `relocate_file`.
fn relocate(
    root: &Path,
    from: &str,
    to: &str,
    base: &str,
    title: (&str, &str),
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let moved = relocate_file(root, from, to, base, undo.is_some(), undo)?;
    // The move happened: a failure here must say so, since `from` no longer exists to retry.
    edit_pinned(root, |text| pinned::rename(text, from, to, title)).map_err(|_| {
        eprintln!("[move] pinned items not moved");
        Error::PinnedNotRenamed {
            path: to.to_owned(),
        }
    })?;
    Ok(moved)
}
/// The file part of `relocate`, under the save lock, with a best-effort update of fold state.
/// With `create`, missing folders above `to` are created inside `root` once the note holds `base`. The
/// note is held open from its checks to its rename (`hold_moved`), so the file checked is the one
/// moved. Answers its identity, for the Undo of this move, which passes it as `undo`: only that note
/// goes back, as the app's saves left it, never another that took its path (`MovedSince`).
fn relocate_file(
    root: &Path,
    from: &str,
    to: &str,
    base: &str,
    create: bool,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let (source, target) = (checked(from, markdown)?, checked(to, markdown)?);
    let pinned = |path: &Path| path.as_os_str().eq_ignore_ascii_case(PINNED);
    if pinned(source) || pinned(target) {
        return Err(Error::InvalidPath);
    }
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let session = deleted().session;
    if reserved(root, to) {
        return Err(Error::RenameConflict);
    }
    let resolve_source = || {
        let canonical = root.canonicalize()?;
        let source = resolve_below(&canonical, from, markdown)?;
        Ok((canonical, source))
    };
    let (canonical, source) = resolve_source().map_err(|error| {
        if undo.is_some() && !exists(&root.join(from)) {
            Error::MovedSince
        } else {
            error
        }
    })?;
    let _held = hold_ancestry(source.parent().ok_or(Error::InvalidPath)?)?;
    let note = hold_moved(&source, false, undo)?;
    if version(&read_held(&note)?) != base {
        return Err(Error::RenameConflict);
    }
    let parent = target.parent().ok_or(Error::InvalidPath)?;
    if create {
        ensure_folders(&root.canonicalize()?, parent)?;
    }
    let (folder, _held_target) = hold_folder(root, parent)?;
    let target = folder.join(target.file_name().ok_or(Error::InvalidPath)?);
    // Without replacing, the rename refuses a taken name and allows a case-only change.
    if target != source
        && let Err(error) = rename_held(&note, &source, &target)
    {
        return Err(if exists(&target) && !same_name(&source, &target) {
            Error::RenameConflict
        } else {
            error.into()
        });
    }
    if let Some(id) = &note.id {
        remember_moved(id, session);
    }
    if let Ok(target) = target.canonicalize()
        && target.starts_with(&canonical)
    {
        folds::rename_note(
            root,
            &relative(&canonical, &source),
            &relative(&canonical, &target),
        );
    }
    Ok(note.id)
}
/// An existing folder below `root`, or `root` itself for an empty path, held with its ancestry while
/// the handles live. The path as named is held, not its canonical form: a link at any level, even one
/// pointing inside `root`, is refused, so the folder written to is the one named, and the reservations
/// and pinned items checked against that name apply to it.
fn hold_folder(root: &Path, relative: &Path) -> Result<(PathBuf, Vec<fs::File>), Error> {
    let folder = root.canonicalize()?.join(relative);
    let held = hold_ancestry(&folder).map_err(|_| Error::OutsideFolder)?;
    refuse_internal(root, &folder)?;
    Ok((folder, held))
}
/// Windows compares names ignoring case.
fn same_name(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}
pub fn rename_note(
    app: &AppHandle,
    from: &str,
    to: &str,
    base: &str,
    title: (&str, &str),
) -> Result<(), Error> {
    let root = root(app)?;
    let renamed = rename_note_in(&root, from, to, base, title);
    follow(&root, from, to, &renamed);
    renamed
}
/// Moves a note as `move_note_in` does, its collapsed state following it.
pub fn move_note(
    app: &AppHandle,
    from: &str,
    to: &str,
    base: &str,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let root = root(app)?;
    let moved = move_note_in(&root, from, to, base, undo);
    follow(&root, from, to, &moved);
    moved
}
/// Collapsed pinned state inside the notes folder follows a moved note.
fn follow<T>(root: &Path, from: &str, to: &str, result: &Result<T, Error>) {
    if matches!(result, Ok(_) | Err(Error::PinnedNotRenamed { .. })) {
        // Best effort: the note has moved, and an error here would hide that from the editor, whose
        // next save would bring the old name back. A lost collapsed state only shows the card open.
        let _ = update_collapsed(root, |collapsed| {
            let before = collapsed.len();
            collapsed.retain(|target| target.to_lowercase() != from.to_lowercase());
            if collapsed.len() != before {
                collapsed.insert(to.to_owned());
            }
        });
    }
}
/// Every folder below `root` that listing visits, as `/` paths sorted as notes are: hidden folders,
/// links and folders that cannot be read are left out.
fn folders_in(root: &Path) -> Result<Vec<String>, Error> {
    let mut found = Vec::new();
    walk(root, &mut |entry, folder| {
        if folder {
            found.push(relative(root, &entry.path()));
        }
    })?;
    sort_paths(&mut found, |path| path);
    Ok(found)
}
#[derive(serde::Serialize)]
pub struct FolderEntry {
    path: String,
    empty: bool,
}
pub fn folders(app: &AppHandle) -> Result<Vec<FolderEntry>, Error> {
    let root = root(app)?;
    folders_in(&root)?
        .into_iter()
        .map(|path| {
            let empty = fs::read_dir(root.join(&path))?
                .next()
                .transpose()?
                .is_none();
            Ok(FolderEntry { path, empty })
        })
        .collect()
}
/// A folder name Windows keeps as typed and listing shows: not hidden, no leading or trailing space,
/// no trailing dot (Windows drops it), no character a name cannot hold and no device name, even with
/// an extension.
fn folder_name_allowed(name: &str) -> bool {
    name.chars().count() <= 100 && !name.starts_with(['.', ' ']) && windows_name(name)
}
/// A name Windows keeps as written: no reserved character, no trailing dot or space, no device name
/// such as `con` or `com1`, even with an extension.
fn windows_name(name: &str) -> bool {
    let device = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_lowercase();
    let numbered = (device.starts_with("com") || device.starts_with("lpt"))
        && device.chars().count() == 4
        && device
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_digit() || "¹²³".contains(c));
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c < ' ' || r#"<>:"/\|?*"#.contains(c))
        && !["con", "prn", "aux", "nul"].contains(&device.as_str())
        && !numbered
}
/// Creates the folder `relative` below `root`, with `/` between nested names, and any missing folder
/// above it; one that exists is kept. Each level must be a real folder inside `root`, never a link.
fn create_folder_in(root: &Path, relative: &str) -> Result<(), Error> {
    let names: Vec<&str> = relative.split('/').collect();
    // A folder in the place of the pinned list would hide it; the Scratchpad's is never listed.
    if !names.iter().all(|name| folder_name_allowed(name))
        || names[0].eq_ignore_ascii_case(PINNED)
        || names[0].eq_ignore_ascii_case(SCRATCHPAD_DIR)
    {
        return Err(Error::InvalidFolderName);
    }
    let mut dir = root.canonicalize()?;
    for name in names {
        // Holding rejects a link at any level, such as one that took a name meanwhile.
        let _held = hold_ancestry(&dir).map_err(|_| Error::OutsideFolder)?;
        dir.push(name);
        match fs::create_dir(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_file()) {
                    return Err(Error::FolderNameTaken {
                        name: name.to_owned(),
                    });
                }
                refuse_internal(root, &dir)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    hold_ancestry(&dir).map_err(|_| Error::OutsideFolder)?;
    Ok(())
}
pub fn create_folder(app: &AppHandle, path: &str) -> Result<(), Error> {
    create_folder_in(&root(app)?, path)
}
/// True only for descendants, with a segment boundary and Windows name comparison.
fn inside_folder(path: &str, folder: &str) -> bool {
    path.to_lowercase()
        .starts_with(&(folder.to_lowercase() + "/"))
}
/// Where `path` is once the folder `from` became `to`: `to` itself, or below it as it was below `from`;
/// `None` for a path outside `from`. Names compare ignoring case, as Windows does.
pub(crate) fn moved_into(path: &str, from: &str, to: &str) -> Option<String> {
    if path.to_lowercase() == from.to_lowercase() {
        return Some(to.to_owned());
    }
    if !inside_folder(path, from) {
        return None;
    }
    let rest: Vec<&str> = path.split('/').skip(from.split('/').count()).collect();
    Some(if to.is_empty() {
        rest.join("/")
    } else {
        format!("{to}/{}", rest.join("/"))
    })
}
/// Where a deleted note or folder went.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Removal {
    /// `undo_delete` can bring the note back from the Recycle Bin, until the panel hides.
    undo: bool,
    /// The entry of the notes folder's own trash that holds it, which `restore_trashed` brings back.
    trash: Option<String>,
    /// How many images only the note referenced follow it after the panel hides (`Pending`).
    images: usize,
}
/// Where `send_away` put an item.
enum Gone {
    /// The Recycle Bin, and where the item landed there when the shell says.
    Bin(Option<PathBuf>),
    /// The notes folder's own trash, under this entry id.
    Trash(String),
}
/// Sends `target` to the Recycle Bin through `recycle`, or to the notes folder's own trash where the
/// Recycle Bin cannot take it, as on a vault mounted by Cryptomator. Called under the save lock, with
/// `target`'s parents held.
fn send_away(
    root: &Path,
    target: &Path,
    recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
) -> Result<Gone, Error> {
    let failed = |error: io::Error| Error::DeleteFailed {
        detail: error.to_string(),
    };
    match recycle(target) {
        Ok(landed) => Ok(Gone::Bin(landed)),
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {
            let canonical = root.canonicalize()?;
            let real = target.canonicalize()?;
            let relative = real
                .strip_prefix(&canonical)
                .map_err(|_| Error::OutsideFolder)?;
            let (dir, _held) = trash_dir(&canonical)?;
            trash::put(&dir, relative, target)
                .map(Gone::Trash)
                .map_err(failed)
        }
        Err(error) => Err(failed(error)),
    }
}
/// The notes folder's own trash, created if needed while `.docdock` is held, and held with every
/// folder above it until the handles drop. Never creates `root`; a link in its place is refused.
fn trash_dir(root: &Path) -> Result<(PathBuf, Vec<fs::File>), Error> {
    let (derived, mut held) = held_derived_dir(root)?;
    let dir = derived.join(trash::DIR);
    match fs::create_dir(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    let trash = platform::hold_directory(&dir).map_err(|error| Error::DeleteFailed {
        detail: error.to_string(),
    })?;
    held.push(trash);
    Ok((dir, held))
}
/// Removes the pinned items of `path`, a deleted note or folder, with `unpin`, and remembers them so
/// Undo can bring them back with the item. If the list cannot change, the answer is
/// `PinnedNotRemoved`: the item is deleted all the same.
fn unpin_deleted(
    root: &Path,
    path: &str,
    folder: bool,
    removal: &Removal,
    unpin: impl Fn(&str) -> String,
) -> Result<(), Error> {
    let change = std::cell::RefCell::new(None);
    edit_pinned(root, |text| {
        let edited = unpin(text);
        *change.borrow_mut() = (edited != text).then(|| (text.to_owned(), edited.clone()));
        edited
    })
    .map_err(|_| {
        eprintln!("[delete] pinned items not removed");
        Error::PinnedNotRemoved {
            undo: removal.undo,
            trash: removal.trash.clone(),
            images: removal.images,
        }
    })?;
    let Some(change) = change.into_inner() else {
        return Ok(());
    };
    let mut state = deleted();
    if let Some(id) = &removal.trash {
        state.trashed.push(Trashed {
            root: root.to_owned(),
            id: id.clone(),
            folder,
            pinned: change,
        });
    } else if let Some(entry) = state
        .notes
        .iter_mut()
        .find(|d| d.root == root && d.path == path)
    {
        entry.pinned = Some(change);
    }
    Ok(())
}
/// Deletes a folder and everything in it at once: an empty one is removed, any other goes to the
/// Recycle Bin, or the notes folder's own trash where the Recycle Bin cannot take it. An entry arriving
/// after the empty check is never deleted for good: the folder goes away whole instead.
fn delete_folder_in(
    root: &Path,
    relative: &str,
    recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
) -> Result<Removal, Error> {
    if !relative.split('/').all(|name| {
        !name.is_empty()
            && !name.starts_with('.')
            && !name.ends_with(['.', ' '])
            && !name.eq_ignore_ascii_case(PINNED)
    }) {
        return Err(Error::InvalidPath);
    }
    let path = checked(relative, |_| true)?;
    let session = deleted().session;
    let removal = {
        let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let (target, mut held) = hold_folder(root, path)?;
        // Refuse short-name aliases too: pins must name the folder being deleted.
        if !same_name(&target, &target.canonicalize()?) {
            return Err(Error::InvalidPath);
        }
        let empty = fs::read_dir(&target)?.next().transpose()?.is_none();
        // Keep all parents held; the target itself must allow the shell or the trash to move it.
        held.pop();
        let removed = empty
            && match fs::remove_dir(&target) {
                Ok(()) => true,
                Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => false,
                Err(error) => return Err(error.into()),
            };
        let trash = if removed {
            None
        } else {
            match send_away(root, &target, recycle)? {
                Gone::Trash(id) => {
                    keep_in_trash(root, relative, &id, session);
                    Some(id)
                }
                Gone::Bin(_) => None,
            }
        };
        deleted()
            .notes
            .retain(|d| d.root != root || !inside_folder(&d.path, relative));
        folds::delete_folder(root, relative);
        Removal {
            trash,
            ..Removal::default()
        }
    };
    unpin_deleted(root, relative, true, &removal, |text| {
        pinned::parse(text)
            .iter()
            .filter(|item| item.kind == Kind::Note && inside_folder(&item.target, relative))
            .fold(text.to_owned(), |text, item| {
                pinned::unpin(&text, &item.target)
            })
    })?;
    let _ = update_collapsed_groups(root, |keys| remap_collapsed_folders(keys, relative, None));
    Ok(removal)
}
pub fn delete_folder(app: &AppHandle, path: &str) -> Result<Removal, Error> {
    let root = root(app)?;
    delete_folder_in(&root, path, recycler(cached_reach(&root)))
}
/// Puts the pinned items of `relative`, a note or a folder, back as they were before its delete
/// changed `_pinned.md` from `before` to `after`: in place if the list did not change since. A deleted
/// list is left for its own restore, rather than created with only these items. Each item comes back
/// once.
fn repin(
    root: &Path,
    relative: &str,
    folder: bool,
    before: &str,
    after: &str,
) -> Result<(), Error> {
    if !exists(&root.join(PINNED)) {
        return Ok(());
    }
    let targets: Vec<String> = if folder {
        pinned::parse(before)
            .into_iter()
            .filter(|item| item.kind == Kind::Note && inside_folder(&item.target, relative))
            .map(|item| item.target)
            .collect()
    } else {
        vec![relative.to_owned()]
    };
    edit_pinned(root, |text| {
        if text == after {
            return before.to_owned();
        }
        targets.iter().fold(text.to_owned(), |text, target| {
            pinned::repin(&text, before, after, target)
        })
    })
    .map_err(|_| {
        eprintln!("[undo] pinned items not restored");
        Error::PinnedNotRestored
    })
}
/// A note moved to the Recycle Bin from the app, kept in memory until the panel closes so Undo can
/// write it back without depending on the Recycle Bin's layout. Its path stays reserved meanwhile:
/// saves and renames to it answer a conflict, so an editor still open on it cannot recreate it and no
/// new note takes the name Undo needs.
struct Deleted {
    root: PathBuf,
    path: String,
    bytes: Vec<u8>,
    /// `_pinned.md` before and after the note's items were removed.
    pinned: Option<(String, String)>,
}
/// An item deleted to the notes folder's own trash whose delete removed pinned items, which Undo
/// brings back with it. The entry itself is on disk and outlives the panel session.
struct Trashed {
    root: PathBuf,
    id: String,
    folder: bool,
    /// `_pinned.md` before and after the item's pinned items were removed.
    pinned: (String, String),
}
/// An item deleted to the notes folder's own trash in this panel session. Its Undo restores it at
/// `path`, so a folder move neither takes that path's folder away nor moves another one onto it
/// until the panel hides (`forget_deleted`) or the entry is restored.
struct InTrash {
    root: PathBuf,
    path: String,
    id: String,
}
/// The images in `attachments/` folders that only a deleted note referenced, which follow it once its
/// panel session ended and the UI saved what it left open (`send_pending`). Until then they stay where
/// they are, so an Undo needs nothing for them; only their paths are kept, never their bytes.
struct Pending {
    root: PathBuf,
    /// The folder's marker id at the delete: the images go only from that very folder.
    folder_id: String,
    /// The panel session of the delete, which must have ended before the images go.
    session: u64,
    /// The note's path, which a Recycle Bin Undo names.
    note: String,
    images: Vec<String>,
    /// The trash entry that holds the note, when it went to the notes folder's own trash.
    trash: Option<String>,
}
/// What Undo needs that the disk does not keep. `session` counts the panel hides, so a delete to the
/// Recycle Bin that finishes after one keeps nothing for Undo. Locked after `SAVING` when both are
/// needed, never the other way.
struct Trash {
    session: u64,
    notes: Vec<Deleted>,
    trashed: Vec<Trashed>,
    in_trash: Vec<InTrash>,
    pending: Vec<Pending>,
}
static DELETED: Mutex<Trash> = Mutex::new(Trash {
    session: 0,
    notes: Vec::new(),
    trashed: Vec::new(),
    in_trash: Vec::new(),
    pending: Vec::new(),
});
fn deleted() -> std::sync::MutexGuard<'static, Trash> {
    DELETED.lock().unwrap_or_else(|e| e.into_inner())
}
/// Remembers the item at `path` deleted to the trash entry `id` for its Undo (`InTrash`), unless the
/// panel hid since `session`, when the delete began.
fn keep_in_trash(root: &Path, path: &str, id: &str, session: u64) {
    let mut trash = deleted();
    if trash.session == session {
        trash.in_trash.push(InTrash {
            root: root.to_owned(),
            path: path.to_owned(),
            id: id.to_owned(),
        });
    }
}
/// The paths deleted items in `root` come back to with an Undo of this panel session, from the
/// Recycle Bin or the notes folder's own trash.
fn undo_paths(root: &Path) -> Vec<String> {
    let trash = deleted();
    let bin = trash.notes.iter().map(|d| (&d.root, &d.path));
    let own = trash.in_trash.iter().map(|t| (&t.root, &t.path));
    bin.chain(own)
        .filter(|(at, _)| *at == root)
        .map(|(_, path)| path.clone())
        .collect()
}
fn reserved(root: &Path, relative: &str) -> bool {
    let trash = deleted();
    trash
        .notes
        .iter()
        .any(|d| d.root == root && same_name(Path::new(&d.path), Path::new(relative)))
}
/// Moves the note to the Recycle Bin through `recycle`, which answers where the file landed there.
/// Undo keeps the bytes read from that file, so they are what the Recycle Bin holds even if another
/// app swapped the note's path meanwhile; it is possible unless the panel hid during the delete or the
/// Recycle Bin copy cannot be read. Where the Recycle Bin cannot take the note, it goes to the notes
/// folder's own trash instead. Its pinned items are removed after; if they cannot be, the answer is
/// `PinnedNotRemoved`: the note is deleted all the same. A note too large to keep a copy of for Undo
/// is refused where `recyclable` says the Recycle Bin would take it (or cannot tell); the trash needs
/// no copy. The images in `attachments` folders that only this note references stay for now: they are
/// pending until the panel session ends (`Pending`), and `images` counts them; a folder without a
/// marker id keeps them.
fn delete_note_in(
    root: &Path,
    relative: &str,
    recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
    recyclable: impl Fn(&Path) -> io::Result<bool>,
) -> Result<Removal, Error> {
    if checked(relative, markdown)?
        .as_os_str()
        .eq_ignore_ascii_case(PINNED)
    {
        return Err(Error::InvalidPath);
    }
    let session = deleted().session;
    let removal = {
        let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let target = resolve(root, relative, markdown)?;
        let _held = hold_ancestry(target.parent().ok_or(Error::InvalidPath)?)?;
        let size = fs::metadata(&target)?.len();
        if too_large(size).is_err() && recyclable(&target).unwrap_or(true) {
            too_large(size)?;
        }
        let canonical = root.canonicalize()?;
        let mine = images_of(&canonical, &target).unwrap_or_else(|error| {
            eprintln!("[delete] images not checked: {error:?}");
            Vec::new()
        });
        let removal = match send_away(root, &target, recycle)? {
            Gone::Trash(id) => {
                keep_in_trash(root, relative, &id, session);
                Removal {
                    trash: Some(id),
                    ..Removal::default()
                }
            }
            Gone::Bin(landed) => {
                let bytes = landed.and_then(|bin| read_bytes(&bin).ok());
                let mut trash = deleted();
                let undo = match bytes {
                    Some(bytes) if trash.session == session => {
                        trash.notes.push(Deleted {
                            root: root.to_owned(),
                            path: relative.to_owned(),
                            bytes,
                            pinned: None,
                        });
                        true
                    }
                    _ => false,
                };
                Removal {
                    undo,
                    ..Removal::default()
                }
            }
        };
        folds::delete_note(root, &self::relative(&canonical, &target));
        // Of those, the ones no other note references, live or in the trash. Any doubt keeps them all.
        let selection = mine.iter().map(String::as_str).collect();
        let folder_id = read_marker(root).ok().flatten();
        let images = match &folder_id {
            Some(_) if !mine.is_empty() => {
                unused_images_in(&canonical, Some(&selection), removal.trash.as_deref())
                    .unwrap_or_else(|error| {
                        eprintln!("[delete] images kept: {error:?}");
                        Vec::new()
                    })
            }
            _ => Vec::new(),
        };
        let count = images.len();
        if let Some(folder_id) = folder_id.filter(|_| count > 0) {
            deleted().pending.push(Pending {
                root: root.to_owned(),
                folder_id,
                session,
                note: relative.to_owned(),
                images,
                trash: removal.trash.clone(),
            });
        }
        Removal {
            images: count,
            ..removal
        }
    };
    unpin_deleted(root, relative, false, &removal, |text| {
        pinned::unpin(text, relative)
    })?;
    Ok(removal)
}
/// Writes a note deleted to the Recycle Bin back at its path, never over a file that took the name
/// since (`RestoreTaken`, and Undo stays possible). Its pinned items return too. Its images never
/// left: they are no longer pending.
fn undo_delete_in(root: &Path, relative: &str) -> Result<(), Error> {
    let pinned = {
        let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let mut trash = deleted();
        let deleted = &mut trash.notes;
        let at = deleted
            .iter()
            .position(|d| d.root == root && d.path == relative)
            .ok_or(Error::UndoUnavailable)?;
        if let Saved::Conflict = recreate_note(root, relative, &deleted[at].bytes)? {
            return Err(Error::RestoreTaken {
                path: relative.to_owned(),
            });
        }
        let pinned = deleted.remove(at).pinned;
        trash
            .pending
            .retain(|p| p.root != root || p.trash.is_some() || p.note != relative);
        pinned
    };
    match pinned {
        Some((before, after)) => repin(root, relative, false, &before, &after),
        None => Ok(()),
    }
}
/// Moves `source` to `path`, an image's path below the canonical `root`, recreating the folders above
/// it. Only under that very name: notes link an image by its name, so a free name such as
/// `map (2).png` would leave the link broken while the image looked restored. A name taken, a link, a
/// file in a folder's place or a path that is no image in an `attachments` folder fails, and `source`
/// stays where it is.
fn place_image(root: &Path, source: &Path, path: &str) -> Result<(), Error> {
    let image = checked(path, |path| is_image(path) && attachment_path(path))?;
    if !image
        .iter()
        .all(|name| name.to_str().is_some_and(windows_name))
    {
        return Err(Error::InvalidPath);
    }
    let parent = image.parent().ok_or(Error::InvalidPath)?;
    let name = image.file_name().ok_or(Error::InvalidPath)?;
    let _held = ensure_folders(root, parent)?;
    let into = root.join(parent);
    place(source, &into, name, false, std::iter::empty(), |_| false).map(|_| ())
}
pub fn delete_note(app: &AppHandle, path: &str) -> Result<Removal, Error> {
    let root = root(app)?;
    let reaches = cached_reach(&root);
    delete_note_in(&root, path, recycler(reaches), |path| {
        if reaches {
            platform::recyclable(path)
        } else {
            Ok(false)
        }
    })
}
pub fn undo_delete(app: &AppHandle, path: &str) -> Result<(), Error> {
    undo_delete_in(&root(app)?, path)
}
/// The panel closed: deleted notes stay in the Recycle Bin and their names are free again. Items in
/// the notes folder's own trash stay there, with what their Undo needs, and no longer hold folder
/// moves back. Moves can no longer be undone (`MOVED`). The images pending wait for `send_pending`.
/// Answers the session that ended.
pub fn forget_deleted() -> u64 {
    let mut trash = deleted();
    trash.session += 1;
    trash.notes.clear();
    trash.in_trash.clear();
    moved().clear();
    archive::forget();
    trash.session - 1
}
/// The notes folder went away, such as a vault that locked: nothing derived from its notes stays in memory,
/// including the pinned items kept for a trash item's Undo (decision 0009) and the images pending,
/// which then stay where they are. The items stay in the trash; only their Undo no longer puts pinned
/// items back.
pub fn forget_unavailable() {
    let _ = forget_deleted();
    let mut trash = deleted();
    trash.trashed.clear();
    trash.pending.clear();
}
/// The UI saved what an ended panel session left open, such as a note that just gained a link to a
/// pending image: the images only the notes deleted in ended sessions referenced follow them
/// (`send_pending_in`). Only those of `session`, the one whose hide the UI saved after, and before:
/// a late request must not take the images of a later session whose editor is still saving. Answers
/// whether any were pending.
pub fn send_pending(app: &AppHandle, session: u64) -> Result<bool, Error> {
    let chosen = folder_choices();
    let root = root(app)?;
    let ended = ended_pending(session);
    let any = !ended.is_empty();
    if any {
        send_pending_in(&root, ended, chosen, recycler(bin_reachable(&root)));
    }
    Ok(any)
}
/// Takes the images pending from notes deleted in panel sessions up to `session`, if it ended.
fn ended_pending(session: u64) -> Vec<Pending> {
    let mut trash = deleted();
    let ended = session.min(trash.session.saturating_sub(1));
    if trash.session == 0 {
        return Vec::new();
    }
    let (ended, current) = std::mem::take(&mut trash.pending)
        .into_iter()
        .partition(|p| p.session <= ended);
    trash.pending = current;
    ended
}
/// Sends away the images `pending` for notes deleted in `root`, those no note references now, live or
/// in the trash, but the deleted note in its own entry (`send_images_in`), if `root` is still the
/// folder each was recorded in, by path and marker id. Where the note went to the notes folder's own
/// trash, they join its entry, so restoring it brings them back. Any doubt or error keeps an image
/// where it is, only logged: Preferences then lists it among the unused images.
fn send_pending_in(
    root: &Path,
    pending: Vec<Pending>,
    chosen: u64,
    recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
) {
    for pending in pending.into_iter().filter(|p| p.root == root) {
        let entry = pending.trash.as_deref();
        let folder = (pending.folder_id.as_str(), chosen);
        let sent = send_images_in(root, &pending.images, entry, folder, &recycle);
        if let Err(error) = sent {
            eprintln!("[delete] images kept: {error:?}");
        }
    }
}
/// The trash's place in `root`, which may not exist.
fn trash_path(root: &Path) -> Result<PathBuf, Error> {
    Ok(root.canonicalize()?.join(DERIVED).join(trash::DIR))
}
/// What a failure to hold or read the trash `dir` means: a link where the trash or the derived-data
/// folder should be is refused; anything else is the folder going away, such as a vault locking.
fn trash_error(dir: &Path, error: io::Error) -> Error {
    let linked = [dir, dir.parent().unwrap_or(dir)]
        .iter()
        .any(|path| fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink()));
    if linked {
        Error::OutsideFolder
    } else if error.kind() == io::ErrorKind::NotFound {
        Error::TrashItemMissing
    } else {
        Error::FolderUnavailable
    }
}
/// The entries in the notes folder's own trash, newest first.
fn trash_items_in(root: &Path) -> Result<Vec<trash::Item>, Error> {
    let dir = trash_path(root)?;
    trash::list(&dir).map_err(|error| trash_error(&dir, error))
}
pub fn trash_items(app: &AppHandle) -> Result<Vec<trash::Item>, Error> {
    trash_items_in(&root(app)?)
}
/// Moves the item of trash entry `id` back to its path, recreating the folders above it that are gone,
/// and answers the path it took. A name taken since gives a free one, such as `name (2).md`: nothing
/// is ever overwritten. `undo`: also put back the pinned items its delete removed, when it returns
/// under its own name. `TrashItemMissing` when the entry is gone, such as restored or emptied
/// elsewhere.
///
/// The images deleted with a note come back with it, each to its own path, so the note's links find
/// them again; the note's own new name, if any, is in the same folder, where its relative links still
/// hold. An image returns only under its own name (`place_image`): one whose name is taken, or that
/// cannot move, such as one another app holds open, stays in the entry, which then holds only images
/// and lists and restores as any item; the answer is `ImagesLeftInTrash`: the note is back all the
/// same. Restoring an entry with only images answers the first image's path.
fn restore_trashed_in(root: &Path, id: &str, undo: bool) -> Result<String, Error> {
    let (item, restored, left) = {
        let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let canonical = root.canonicalize()?;
        let dir = trash_path(&canonical)?;
        let _held_trash = hold_ancestry(&dir).map_err(|error| trash_error(&dir, error))?;
        // The entry's folders stay held from the moment they are read until the item has moved.
        let found = trash::find(&dir, id).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Error::TrashItemMissing,
            io::ErrorKind::InvalidData => Error::InvalidPath,
            _ => trash_error(&dir, error),
        })?;
        let (folder, held_source) = (found.folder, found.held);
        let item = (found.path, folder);
        let path = checked(&item.0, |_| true)?;
        let name = path.file_name().ok_or(Error::InvalidPath)?;
        let parent = path.parent().unwrap_or(Path::new(""));
        let allowed = name.to_str().is_some_and(|name| {
            windows_name(name)
                && if folder {
                    !name.starts_with('.')
                } else {
                    markdown(path) || attachment_path(path)
                }
        });
        // An entry with only images checks each as it places it, as the images of a note.
        if found.source.is_some() && (!allowed || path.as_os_str().eq_ignore_ascii_case(PINNED)) {
            return Err(Error::InvalidPath);
        }
        let held_parent = match found.source {
            Some(_) => ensure_folders(&canonical, parent)?,
            None => Vec::new(),
        };
        let mut left = Vec::new();
        let (landed, moved) = {
            let _held = (held_parent, held_source);
            let landed = match &found.source {
                Some(source) => Some(place(
                    source,
                    &canonical.join(parent),
                    name,
                    folder,
                    (2..=100).map(|n| format!(" ({n})")),
                    |candidate| !folder && reserved(root, &relative(&canonical, candidate)),
                )?),
                None => None,
            };
            let images = found.images.len();
            for (source, image) in found.images {
                // Each on its own: one that cannot return, or a file that is no image, such as one
                // another app left there, stays in this entry and never holds back the rest.
                if let Err(error) = place_image(&canonical, &source, &image) {
                    eprintln!("[restore] image stays in the trash: {error:?}");
                    left.push(image);
                }
            }
            let moved = landed.is_some() || left.len() < images;
            (landed, moved)
        };
        // Once nothing holds the entry's folders.
        trash::discard_entry(&dir, id);
        // What stays of a partial restore is a new item: its 30 days start again, under a name dated
        // now, since the entry's folder may not show the change.
        if moved
            && !left.is_empty()
            && let Err(error) = trash::renew(&dir, id)
        {
            eprintln!("[restore] entry not renewed: {error:?}");
        }
        let restored =
            landed.map_or_else(|| item.0.clone(), |landed| relative(&canonical, &landed));
        (item, restored, left)
    };
    let pinned = {
        let mut state = deleted();
        let at = state
            .trashed
            .iter()
            .position(|t| t.root == root && t.id == id);
        // Its images never left if they were still pending.
        state
            .pending
            .retain(|p| p.root != root || p.trash.as_deref() != Some(id));
        state.in_trash.retain(|t| t.root != root || t.id != id);
        at.map(|at| state.trashed.remove(at))
    };
    let repinned = match pinned {
        Some(trashed) if undo && restored == item.0 => {
            let (before, after) = &trashed.pinned;
            repin(root, &item.0, trashed.folder, before, after)
        }
        _ => Ok(()),
    };
    if left.is_empty() {
        return repinned.map(|()| restored);
    }
    if repinned.is_err() {
        eprintln!("[restore] pinned items not restored either");
    }
    Err(Error::ImagesLeftInTrash {
        path: restored,
        count: left.len(),
        images: left.join(", "),
    })
}
pub fn restore_trashed(app: &AppHandle, id: &str, undo: bool) -> Result<String, Error> {
    restore_trashed_in(&root(app)?, id, undo)
}
/// Makes sure each folder of `relative` exists below `root`, creating the missing ones. Only a folder
/// to create must pass the folder name rules: one that exists, even under a name the app would not
/// give, is used as it is. Links are refused at every level. Each folder is created while the one
/// above it is held, and every level stays held in the handles answered.
fn ensure_folders(root: &Path, relative: &Path) -> Result<Vec<fs::File>, Error> {
    let mut held = hold_ancestry(root).map_err(|_| Error::OutsideFolder)?;
    let mut dir = root.to_owned();
    for name in relative.iter() {
        dir.push(name);
        match fs::symlink_metadata(&dir) {
            Ok(metadata) if metadata.is_symlink() => return Err(Error::OutsideFolder),
            Ok(metadata) if metadata.is_dir() => {
                held.push(platform::hold_directory(&dir).map_err(|_| Error::OutsideFolder)?);
                refuse_internal(root, &dir)?;
                continue;
            }
            Ok(_) => {
                return Err(Error::FolderNameTaken {
                    name: name.to_string_lossy().into_owned(),
                });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        if !name.to_str().is_some_and(folder_name_allowed) {
            return Err(Error::InvalidFolderName);
        }
        match fs::create_dir(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
        held.push(platform::hold_directory(&dir).map_err(|_| Error::OutsideFolder)?);
        // Created meanwhile by another, the name may be an 8.3 alias of `_scratchpad`.
        refuse_internal(root, &dir)?;
    }
    Ok(held)
}
/// Moves `source` into `folder` as `name`, never over anything. If that is taken, the first free name
/// among those `numbered` gives, put between stem and extension, such as `name (2).md`
/// or `folder (2)`; the stem is cut so the whole fits the name limit. `taken` refuses a name besides
/// those on disk, such as one a Recycle Bin Undo reserves.
fn place(
    source: &Path,
    folder: &Path,
    name: &std::ffi::OsStr,
    is_folder: bool,
    numbered: impl Iterator<Item = String>,
    taken: impl Fn(&Path) -> bool,
) -> Result<PathBuf, Error> {
    let file = Path::new(name);
    let (stem, extension) = match (is_folder, file.file_stem(), file.extension()) {
        (false, Some(stem), Some(extension)) => (stem, format!(".{}", extension.to_string_lossy())),
        _ => (name, String::new()),
    };
    for suffix in std::iter::once(None).chain(numbered.map(Some)) {
        let candidate = if let Some(suffix) = suffix {
            let tail = format!("{suffix}{extension}");
            let mut numbered =
                platform::fit_name(stem, platform::MAX_NAME.saturating_sub(tail.len()));
            numbered.push(tail);
            folder.join(numbered)
        } else {
            folder.join(name)
        };
        if taken(&candidate) {
            continue;
        }
        match platform::move_new(source, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(_) if exists(&candidate) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(Error::unexpected("no free name"))
}
/// Deletes for good the entries `ids` of the notes folder's own trash: those the user saw listed. Under
/// the save lock, as a restore, so an entry never goes while a restore moves its note and images.
fn empty_trash_in(root: &Path, ids: &[String]) -> Result<(), Error> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let dir = trash_path(root)?;
    let result = trash::empty(&dir, ids);
    // An entry that could not be deleted keeps the pinned items its Undo puts back, and the path it
    // needs; one deleted no longer holds folder moves back.
    let gone = |at: &PathBuf, id: &String| at == root && ids.contains(id) && !exists(&dir.join(id));
    let mut trash = deleted();
    trash.trashed.retain(|t| !gone(&t.root, &t.id));
    trash.in_trash.retain(|t| !gone(&t.root, &t.id));
    drop(trash);
    result.map_err(|error| Error::EmptyFailed {
        detail: error.to_string(),
    })
}
pub fn empty_trash(app: &AppHandle, ids: &[String]) -> Result<(), Error> {
    empty_trash_in(&root(app)?, ids)
}
/// Deletes for good, away from the caller's thread, what has been in the notes folder's own trash
/// longer than `trash::KEEP_MS`: at startup, on choosing a folder and when the panel hides. Only in
/// the folder chosen, checked by its marker, and never while it is unavailable. Under the save lock,
/// as `empty_trash_in`.
/// Then, still away, learns whether the shell reaches the folder (`bin_reachable`), so the first
/// delete there does not wait for it.
pub fn purge_trash(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Ok(root) = root(&app) else { return };
        {
            let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(dir) = trash_path(&root) {
                trash::purge(&dir, trash::now_ms());
            }
        }
        let Ok(real) = root.canonicalize() else {
            return;
        };
        // The folder may lock or leave meanwhile: its handle is not held while the shell answers.
        drop(root);
        remembered_reach(&real, &CHOSEN, platform::shell_addresses);
    });
}
/// Whether the shell addresses the last folder it answered for, by its canonical path; forgotten
/// when a folder is chosen.
static SHELL_REACH: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);
/// Whether the shell addresses the folder at the canonical `real`, asked through `ask` until it
/// answers for sure, then remembered: a vault mounted by WinFsp takes about two seconds to refuse,
/// and would on every delete. Not held while asking, so a delete elsewhere never waits for that.
/// Without a sure answer, it is tried as before. An answer that arrives after a folder choice
/// (counted in `chosen`, `CHOSEN` outside tests) may be about another volume at the same path, and
/// is not remembered.
fn remembered_reach(
    real: &Path,
    chosen: &AtomicU64,
    ask: impl FnOnce(&Path) -> Option<bool>,
) -> bool {
    let started = chosen.load(Ordering::SeqCst);
    {
        let known = SHELL_REACH.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, reaches)) = known.as_ref()
            && at == real
        {
            return *reaches;
        }
    }
    let Some(reaches) = ask(real) else {
        return true;
    };
    let mut known = SHELL_REACH.lock().unwrap_or_else(|e| e.into_inner());
    if chosen.load(Ordering::SeqCst) == started {
        *known = Some((real.to_owned(), reaches));
    }
    reaches
}
/// `bin_reachable` from what the shell answered before (`warm_bin`), without asking it: a delete
/// holds `ISSUED`, which a choice waits for. Unknown, it is tried as before.
fn cached_reach(root: &Path) -> bool {
    let Ok(real) = root.canonicalize() else {
        return true;
    };
    let known = SHELL_REACH.lock().unwrap_or_else(|e| e.into_inner());
    match known.as_ref() {
        Some((at, reaches)) if *at == real => *reaches,
        _ => true,
    }
}
/// Whether a Recycle Bin may be reached from the notes folder: never where the shell cannot even
/// address it, whose items go straight to the folder's own trash.
fn bin_reachable(root: &Path) -> bool {
    root.canonicalize().map_or(true, |real| {
        remembered_reach(&real, &CHOSEN, platform::shell_addresses)
    })
}
/// `platform::recycle` for a notes folder, answering at once, as the shell would, that no Recycle
/// Bin takes its items where it cannot address the folder (`reaches`, from `bin_reachable`).
fn recycler(reaches: bool) -> impl Fn(&Path) -> io::Result<Option<PathBuf>> {
    move |path| {
        if reaches {
            platform::recycle(path)
        } else {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the shell cannot address the notes folder",
            ))
        }
    }
}
/// The pinned items live in this note at the root of the folder (decision 0005).
const PINNED: &str = "_pinned.md";
/// In `DERIVED`: the last version of `_pinned.md` read, to restore it if it is deleted. Before it
/// moved there, it sat under the same name beside `settings.json`.
const PINNED_COPY_FILE: &str = "pinned-copy.json";
/// In `DERIVED`: the pinned items shown as one line. It once was the `collapsed` key of the settings.
const COLLAPSED_FILE: &str = "collapsed.json";
/// A read, a line edit and a write that keep losing to external writes give up after this many tries.
const PINNED_TRIES: usize = 3;

#[derive(Serialize)]
pub struct PinnedItem {
    #[serde(flatten)]
    item: pinned::Item,
    /// A note that no longer exists at that path; the UI offers to remove the item.
    missing: bool,
    /// Shown as one line in this notes folder.
    collapsed: bool,
}
#[derive(Serialize)]
pub struct Pinned {
    version: String,
    items: Vec<PinnedItem>,
    /// `_pinned.md` is gone but a copy of its last read version can bring it back.
    restorable: bool,
}
/// The last version of `_pinned.md`, kept inside the notes folder for restoration.
#[derive(Serialize, Deserialize)]
struct PinnedCopy {
    folder: PathBuf,
    text: String,
}
/// The derived-data folder, hidden from listing, search and watcher; never creates the notes root or
/// follows a link. It is created while `root` is held, and held with every folder above it until the
/// handles drop: callers keep them until their writes end, so nothing lands elsewhere.
fn held_derived_dir(root: &Path) -> Result<(PathBuf, Vec<fs::File>), Error> {
    held_dir(root, DERIVED)
}
/// The folder `name` of `root`, created if missing, held with its ancestry.
fn held_dir(root: &Path, name: &str) -> Result<(PathBuf, Vec<fs::File>), Error> {
    let mut held = hold_ancestry(root)?;
    let dir = root.join(name);
    match fs::create_dir(&dir) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error.into()),
    }
    held.push(platform::hold_directory(&dir)?);
    Ok((dir, held))
}
fn read_collapsed(dir: &Path) -> Result<BTreeSet<String>, Error> {
    match fs::read(dir.join(COLLAPSED_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Error::unexpected),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(error.into()),
    }
}
static COLLAPSED: Mutex<()> = Mutex::new(());
fn update_collapsed(root: &Path, change: impl FnOnce(&mut BTreeSet<String>)) -> Result<(), Error> {
    let _guard = COLLAPSED.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _held) = held_derived_dir(root)?;
    let mut collapsed = read_collapsed(&dir)?;
    change(&mut collapsed);
    write_atomic(
        &dir.join(COLLAPSED_FILE),
        &serde_json::to_vec(&collapsed).map_err(Error::unexpected)?,
    )?;
    Ok(())
}
/// Folder and date collapse keys stay in the vault, never in global preferences (0009).
const COLLAPSED_GROUPS_FILE: &str = "collapsed-groups.json";
static COLLAPSED_GROUPS: Mutex<()> = Mutex::new(());

fn read_collapsed_groups(root: &Path) -> Result<BTreeSet<String>, Error> {
    let (dir, _held) = held_derived_dir(root)?;
    read_collapsed_groups_in(&dir)
}
fn read_collapsed_groups_in(dir: &Path) -> Result<BTreeSet<String>, Error> {
    read_derived_json(dir, COLLAPSED_GROUPS_FILE)
}
fn read_derived_json<T: serde::de::DeserializeOwned + Default>(
    dir: &Path,
    name: &str,
) -> Result<T, Error> {
    let target = dir.canonicalize()?.join(name);
    let file = match platform::open_plain_file(&target) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error.into()),
    };
    if platform::final_path(&file)? != target {
        return Err(Error::OutsideFolder);
    }
    serde_json::from_slice(&read_note_bytes(file)?).map_err(Error::unexpected)
}
fn update_collapsed_groups(
    root: &Path,
    change: impl FnOnce(&mut BTreeSet<String>),
) -> Result<BTreeSet<String>, Error> {
    let _guard = COLLAPSED_GROUPS.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _held) = held_derived_dir(root)?;
    let mut keys = read_collapsed_groups_in(&dir)?;
    let before = keys.clone();
    change(&mut keys);
    if keys == before {
        return Ok(keys);
    }
    write_atomic(
        &dir.join(COLLAPSED_GROUPS_FILE),
        &serde_json::to_vec(&keys).map_err(Error::unexpected)?,
    )?;
    Ok(keys)
}
pub fn collapsed_groups(app: &AppHandle) -> Result<BTreeSet<String>, Error> {
    read_collapsed_groups(&root(app)?)
}
pub fn set_group_collapsed(
    app: &AppHandle,
    key: String,
    collapsed: bool,
) -> Result<BTreeSet<String>, Error> {
    update_collapsed_groups(&root(app)?, |keys| {
        if collapsed {
            keys.insert(key);
        } else {
            keys.remove(&key);
        }
    })
}

/// Watcher folder renames include empty folders; descendants keep their individual collapse state.
pub fn rename_collapsed_folder(root: &Path, from: &str, to: &str) {
    let _ = update_collapsed_groups(root, |keys| remap_collapsed_folders(keys, from, Some(to)));
}
fn remap_collapsed_folders(keys: &mut BTreeSet<String>, from: &str, to: Option<&str>) {
    *keys = keys
        .iter()
        .filter_map(|key| {
            let Some(folder) = key.strip_prefix("folder:") else {
                return Some(key.clone());
            };
            match moved_into(folder, from, to.unwrap_or_default()) {
                None => Some(key.clone()),
                Some(moved) => to.map(|_| format!("folder:{moved}")),
            }
        })
        .collect();
}

/// In `SCRATCHPAD_DIR`: five fixed drafts inside the notes folder, kept out of the note listing
/// while sharing vault encryption, atomic saves and conflict checks (`0009`, `0024`).
const SCRATCHPAD_FILES: [&str; 5] = [
    "scratchpad_01.md",
    "scratchpad_02.md",
    "scratchpad_03.md",
    "scratchpad_04.md",
    "scratchpad_05.md",
];
/// Where versions before decision 0024 kept the same drafts, in `DERIVED`.
const LEGACY_SCRATCHPAD_FILES: [&str; 5] = [
    "scratchpad.md",
    "scratchpad-2.md",
    "scratchpad-3.md",
    "scratchpad-4.md",
    "scratchpad-5.md",
];

fn scratchpad_file(pad: u8) -> Result<&'static str, Error> {
    pad.checked_sub(1)
        .and_then(|index| SCRATCHPAD_FILES.get(usize::from(index)))
        .copied()
        .ok_or(Error::InvalidPath)
}

fn first_scratchpad() -> u8 {
    1
}

fn scratchpad_or_default<'de, D: Deserializer<'de>>(value: D) -> Result<u8, D::Error> {
    let pad = lenient(value)?;
    Ok(if scratchpad_file(pad).is_ok() { pad } else { 1 })
}

pub fn scratchpad_selected(app: &AppHandle) -> u8 {
    config(app)
        .map(|path| load(&path).selected_scratchpad)
        .unwrap_or(1)
}

pub fn scratchpad_select(app: &AppHandle, pad: u8) -> Result<(), Error> {
    scratchpad_file(pad)?;
    update(app, |settings| settings.selected_scratchpad = pad)
}

/// Whether `path` inside `root` is `_scratchpad` itself, one of the five Scratchpad files, or one an
/// earlier version kept in `DERIVED`, which the next read moves (`migrate_scratchpad`); ignoring case.
pub fn scratchpad_change(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut components = relative.components();
    match (components.next(), components.next(), components.next()) {
        (Some(Component::Normal(dir)), None, None) => dir.eq_ignore_ascii_case(SCRATCHPAD_DIR),
        (Some(Component::Normal(dir)), Some(Component::Normal(file)), None) => {
            let any = |names: &[&str]| names.iter().any(|name| file.eq_ignore_ascii_case(name));
            (dir.eq_ignore_ascii_case(SCRATCHPAD_DIR) && any(&SCRATCHPAD_FILES))
                || (dir.eq_ignore_ascii_case(DERIVED) && any(&LEGACY_SCRATCHPAD_FILES))
        }
        _ => false,
    }
}

/// Moves the drafts an earlier version kept in `DERIVED` of `root`, the primary space's folder
/// canonical and checked against its marker, to `_scratchpad/` (decision 0024). Never over a draft
/// already there, as one another computer moved and synced: that old file stays in `DERIVED`, the
/// one in `_scratchpad/` is the draft. Run as the Scratchpad opens the folder, so an interrupted move
/// finishes the next time; with nothing left to move, it costs one look per draft.
/// What is at `path`, `None` only when nothing is: an error other than its absence is not an answer.
fn present(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
fn migrate_scratchpad(root: &Path) -> Result<(), Error> {
    let root = &root.canonicalize()?;
    let derived = root.join(DERIVED);
    match fs::symlink_metadata(&derived) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {}
        // No `DERIVED`, or a link that is not this folder's: nothing of this folder to move.
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        // Unreadable is not absent: a draft may be there, and an empty pad saved over it would hide it.
        Err(error) => return Err(error.into()),
    }
    let mut moves = Vec::new();
    for (old, new) in LEGACY_SCRATCHPAD_FILES.iter().zip(SCRATCHPAD_FILES) {
        let draft = present(&derived.join(old))?.is_some_and(|meta| meta.is_file());
        if draft && present(&root.join(SCRATCHPAD_DIR).join(new))?.is_none() {
            moves.push((old, new));
        }
    }
    if moves.is_empty() {
        return Ok(());
    }
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    // Both folders held, so neither can turn into a link while the drafts move.
    let (dir, _held) = held_dir(root, SCRATCHPAD_DIR)?;
    let _held_derived = platform::hold_directory(&derived)?;
    let (real_dir, real_derived) = (dir.canonicalize()?, derived.canonicalize()?);
    if !real_dir.starts_with(root) || !real_derived.starts_with(root) {
        return Err(Error::OutsideFolder);
    }
    for (old, new) in moves {
        let (from, to) = (real_derived.join(old), real_dir.join(new));
        if let Err(error) = platform::move_new(&from, &to) {
            // Taken meanwhile, or already moved: both files stay as they are. Anything else, an
            // unreadable target included, is reported so the pad never opens empty over the draft.
            if present(&to)?.is_none() {
                return Err(error.into());
            }
        }
    }
    Ok(())
}

fn scratchpad_open_at(root: &Path, pad: u8) -> Result<OpenNote, Error> {
    let name = scratchpad_file(pad)?;
    let real = root.canonicalize()?;
    let dir = real.join(SCRATCHPAD_DIR);
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(OpenNote {
                created: 0,
                text: String::new(),
                version: String::new(),
            });
        }
        Err(error) => return Err(error.into()),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err(Error::OutsideFolder);
        }
        Ok(_) => {}
    }
    let _held_dir = platform::hold_directory(&dir).map_err(|_| Error::OutsideFolder)?;
    let dir_real = dir.canonicalize()?;
    if !dir_real.starts_with(&real) {
        return Err(Error::OutsideFolder);
    }
    let candidate = dir_real.join(name);
    match fs::symlink_metadata(&candidate) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(OpenNote {
                created: 0,
                text: String::new(),
                version: String::new(),
            });
        }
        Err(error) => return Err(error.into()),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            return Err(Error::OutsideFolder);
        }
        Ok(_) => {}
    }
    let target = candidate.canonicalize()?;
    if !target.starts_with(&dir_real) || !target.is_file() {
        return Err(Error::OutsideFolder);
    }
    let mut file = platform::open_plain_file(&target)?;
    if platform::final_path(&file)? != target {
        return Err(Error::OutsideFolder);
    }
    too_large(file.metadata()?.len())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8(bytes).map_err(|_| Error::NotUtf8)?;
    Ok(OpenNote {
        created: note_created(&target)?,
        version: version(text.as_bytes()),
        text,
    })
}

/// The primary space's folder, which holds the Scratchpad (decision 0017), as `folder` gives the
/// active one's; `active` tells whether they are the same space.
#[derive(Serialize)]
pub struct ScratchpadFolder {
    path: String,
    state: Availability,
    space: String,
    active: bool,
}
pub fn scratchpad_folder(app: &AppHandle) -> Result<Option<ScratchpadFolder>, Error> {
    let config = config(app)?;
    let settings = load(&config);
    let Some(space) = settings.space(Which::Primary) else {
        return Ok(None);
    };
    let Some((path, state)) = folder_in(&config, Which::Id(&space.id)) else {
        return Ok(None);
    };
    Ok(Some(ScratchpadFolder {
        path: path.to_string_lossy().into_owned(),
        state,
        space: space.id.clone(),
        active: settings.primary_space_id == settings.active_space_id,
    }))
}
/// As `trust`, for the primary space's folder; floating windows close first only when it is the
/// active space's.
/// `space`: the primary space the user confirmed; each branch checks it again under its locks.
pub fn scratchpad_trust(app: &AppHandle, space: &str) -> Result<Option<ScratchpadFolder>, Error> {
    let settings = load(&config(app)?);
    if settings.active_space_id.as_deref() == Some(space) {
        trust_active(app, space, true)?;
    } else {
        accept_in(&config(app)?, space)?;
        // Trusted again, the primary may carry another marker: its notes kept in memory go.
        crate::watch::prune_cached(app);
    }
    scratchpad_folder(app)
}
/// Trusts the folder of the primary space `space` while another is active, under `ISSUED` and
/// `SAVING`, where `space` must still be the primary and not the active one. Not counted as a
/// choice: the active folder, its listing, watch and windows stay what they were, and the
/// Scratchpad's saves name the folder they read from.
fn accept_in(config: &Path, space: &str) -> Result<(), Error> {
    let _issued = ISSUED.write().unwrap_or_else(|e| e.into_inner());
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let settings = load(config);
    if settings.primary_space_id.as_deref() != Some(space)
        || settings.active_space_id.as_deref() == Some(space)
    {
        return Err(Error::FolderChanged);
    }
    trust_in(config, Which::Id(space))
}
/// The primary space's folder, never created, with the drafts of an earlier version moved in; while
/// another space is active, its Scratchpad gets a watch of its own. A move that fails is an error, so
/// an empty pad is never shown, and then saved, in place of a draft that did not move.
fn scratchpad_root(app: &AppHandle, expected: Option<&Path>) -> Result<Root, Error> {
    let config = config(app)?;
    let root = primary_root_in(&config, expected)?;
    migrate_scratchpad(&root.real()?)?;
    let settings = load(&config);
    let elsewhere = settings.primary_space_id != settings.active_space_id;
    crate::watch::scratchpad(app, elsewhere.then_some(root.path.as_path()));
    Ok(root)
}
/// The primary space's folder, only while it is still at `expected`, the folder the text to save
/// was read from: after a primary change, a late save never lands in the new primary's file.
fn primary_root_in(config: &Path, expected: Option<&Path>) -> Result<Root, Error> {
    let root = space_root(config, Which::Primary)?;
    if expected.is_some_and(|expected| root.path != expected) {
        return Err(Error::FolderChanged);
    }
    Ok(root)
}
/// The Scratchpad's text with the folder it was read from, which its saves name: the two come
/// from the same answer, whatever the primary space became meanwhile.
#[derive(Serialize)]
pub struct ScratchpadNote {
    #[serde(flatten)]
    note: OpenNote,
    folder: String,
}
pub fn scratchpad_open(app: &AppHandle, pad: u8) -> Result<ScratchpadNote, Error> {
    scratchpad_file(pad)?;
    let root = scratchpad_root(app, None)?;
    Ok(ScratchpadNote {
        note: scratchpad_open_at(&root.real()?, pad)?,
        folder: root.path.to_string_lossy().into_owned(),
    })
}

#[derive(Serialize)]
pub struct ScratchpadContents {
    folder: String,
    contents: [bool; 5],
}

fn scratchpad_contents_at(root: &Path) -> [bool; 5] {
    let mut contents = [false; 5];
    for pad in 1..=5 {
        // An unreadable draft may contain user content; do not hide it or fail the other dots.
        contents[usize::from(pad - 1)] = scratchpad_open_at(root, pad)
            .map(|note| !note.text.trim().is_empty())
            .unwrap_or(true);
    }
    contents
}

/// Reads only the five drafts, with the same folder and file protections as opening one.
pub fn scratchpad_contents(app: &AppHandle) -> Result<ScratchpadContents, Error> {
    let root = scratchpad_root(app, None)?;
    Ok(ScratchpadContents {
        contents: scratchpad_contents_at(&root.real()?),
        folder: root.path.to_string_lossy().into_owned(),
    })
}

fn scratchpad_save_in(root: &Path, pad: u8, content: &str, base: &str) -> Result<Saved, Error> {
    let name = scratchpad_file(pad)?;
    too_large(content.len() as u64)?;
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let real_root = root.canonicalize()?;
    if content.is_empty() && base.is_empty() && !exists(&real_root.join(SCRATCHPAD_DIR).join(name))
    {
        return Ok(Saved::Saved {
            version: String::new(),
        });
    }
    let (dir, _held) = held_dir(&real_root, SCRATCHPAD_DIR)?;
    let real_dir = dir.canonicalize()?;
    if !real_dir.starts_with(&real_root) {
        return Err(Error::OutsideFolder);
    }
    let target = real_dir.join(name);
    let create_new = |path: &Path| -> Result<Saved, Error> {
        let temp = write_temp(path, content.as_bytes())?;
        if let Err(error) = platform::move_new(&temp, path) {
            let _ = fs::remove_file(&temp);
            return if exists(path) {
                Ok(Saved::Conflict)
            } else {
                Err(error.into())
            };
        }
        Ok(Saved::Saved {
            version: version(content.as_bytes()),
        })
    };
    match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return create_new(&target),
        Err(error) => return Err(error.into()),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            return Err(Error::OutsideFolder);
        }
        Ok(_) => {}
    }
    let real_target = target.canonicalize()?;
    if !real_target.starts_with(&real_dir) || !real_target.is_file() {
        return Err(Error::OutsideFolder);
    }
    if base.is_empty() {
        return Ok(Saved::Conflict);
    }
    let current = match read_bytes(&real_target) {
        Ok(current) => current,
        Err(_) if !exists(&real_target) => return create_new(&real_target),
        Err(error) => return Err(error),
    };
    if current == content.as_bytes() {
        return Ok(Saved::Saved {
            version: version(&current),
        });
    }
    if version(&current) != base {
        return Ok(Saved::Conflict);
    }
    replace_note(&real_target, content.as_bytes(), base, false)
}

/// The floating Scratchpad's saved place, if any.
pub fn scratchpad_place(app: &AppHandle) -> Option<crate::floats::ScratchpadPlace> {
    config(app)
        .ok()
        .and_then(|path| load(&path).scratchpad_window)
        .and_then(crate::floats::ScratchpadPlace::valid)
}
/// Changes the floating Scratchpad's saved place.
pub fn set_scratchpad_place(
    app: &AppHandle,
    change: impl FnOnce(&mut Option<crate::floats::ScratchpadPlace>),
) -> Result<(), Error> {
    update(app, |settings| change(&mut settings.scratchpad_window))
}

/// Saves the Scratchpad read from `folder`, refused once the primary space is elsewhere.
pub fn scratchpad_save(
    app: &AppHandle,
    pad: u8,
    folder: &str,
    content: &str,
    base: &str,
) -> Result<Saved, Error> {
    scratchpad_file(pad)?;
    let root = scratchpad_root(app, Some(Path::new(folder)))?;
    scratchpad_save_in(&root.real()?, pad, content, base)
}

/// The floating windows open on the notes folder (`floats.rs`), derived from it like the rest of
/// `DERIVED`: their image paths stay inside the folder, a vault included.
const FLOATING_FILE: &str = "floating.json";
/// Serializes reads and writes of `FLOATING_FILE`, so concurrent changes never undo each other.
static FLOATING: Mutex<()> = Mutex::new(());
/// The store in `root`, empty when there is none or it is corrupt; `None` when another version of
/// DocDock wrote it, so nothing opens from it or overwrites it.
fn load_floating(root: &Path) -> Result<Option<crate::floats::Store>, Error> {
    use crate::floats::{Store, Unreadable};
    match fs::read(root.join(DERIVED).join(FLOATING_FILE)) {
        Ok(bytes) => match crate::floats::parse(&bytes) {
            Ok(store) => Ok(Some(store)),
            Err(Unreadable::Corrupt) => {
                eprintln!("[floating] the saved windows do not read; starting over");
                Ok(Some(Store::default()))
            }
            Err(Unreadable::Version(version)) => {
                eprintln!("[floating] saved windows of version {version} are left as they are");
                Ok(None)
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Some(Store::default())),
        Err(error) => Err(error.into()),
    }
}
/// The notes folder floating windows belong to: its path and its marker id. Every read and write
/// of their state names it, so work started on one folder never lands in another, even one chosen
/// at the same path, nor in a folder that left and came back as something else.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(test, derive(Default))]
pub struct FolderIdentity {
    path: PathBuf,
    id: String,
}
impl FolderIdentity {
    /// No notes folder's: the floating Scratchpad's, which belongs to none (decision 0023).
    pub fn none() -> Self {
        Self {
            path: PathBuf::new(),
            id: String::new(),
        }
    }
    /// The folder was chosen at `path`, as the watcher names it.
    pub fn is_at(&self, path: &Path) -> bool {
        self.path == path
    }
    /// The folder of marker `id` at `path`.
    #[cfg(test)]
    pub(crate) fn for_tests(path: &str, id: &str) -> Self {
        Self {
            path: path.into(),
            id: id.to_owned(),
        }
    }
}
fn identity_of(root: &Root) -> Result<FolderIdentity, Error> {
    Ok(FolderIdentity {
        path: root.path.clone(),
        id: read_marker(root)?.ok_or(Error::FolderUnrecognized)?,
    })
}
/// The configured notes folder, only while it is still `identity` (`FolderChanged` otherwise).
fn root_matching(config: &Path, identity: &FolderIdentity) -> Result<Root, Error> {
    let root = root_in(config)?;
    if root.path != identity.path || read_marker(&root)?.as_deref() != Some(identity.id.as_str()) {
        return Err(Error::FolderChanged);
    }
    Ok(root)
}
/// What a floating window of `kind` may show: an image `note-asset` would serve, or a note.
fn floating_kind(kind: crate::floats::Kind) -> fn(&Path) -> bool {
    match kind {
        crate::floats::Kind::Image => is_image,
        crate::floats::Kind::Note => markdown,
        // It shows no file of the notes folder.
        crate::floats::Kind::Scratchpad => |_| false,
    }
}
/// The notes folder, if `path`, relative to it, is what a floating window of `kind` may show.
pub fn floating_folder(
    app: &AppHandle,
    kind: crate::floats::Kind,
    path: &str,
) -> Result<FolderIdentity, Error> {
    let root = root(app)?;
    resolve(&root, path, floating_kind(kind))?;
    identity_of(&root)
}
/// The note a post-it shows, with its version for `floating_save`, from the notes folder
/// `identity` only while it is still the configured one; `None` once the note is gone, as after a
/// rename the post-it did not follow.
pub fn floating_note(
    app: &AppHandle,
    identity: &FolderIdentity,
    path: &str,
) -> Result<Option<OpenNote>, Error> {
    floating_note_in(&root_matching(&config(app)?, identity)?.real()?, path)
}
/// `real`: the folder's real path (`Root::real`).
fn floating_note_in(real: &Path, path: &str) -> Result<Option<OpenNote>, Error> {
    if !present_in(real, path, markdown)? {
        return Ok(None);
    }
    let text = read_resolved_note(real, path)?;
    Ok(Some(OpenNote {
        created: note_created(&resolve_below(real, path, markdown)?)?,
        version: version(text.as_bytes()),
        text,
    }))
}
/// The folded headings of a post-it's note, only in the notes folder `identity` while it is still
/// the configured one.
/// The folded headings of a post-it's note, only in the notes folder `identity` while it is still
/// the configured one, at the path `current_path` names under `SAVING` (as `floating_save`).
pub fn floating_folds(
    app: &AppHandle,
    identity: &FolderIdentity,
    current_path: impl FnOnce() -> Result<String, Error>,
) -> Result<Vec<String>, Error> {
    folds::get_in(
        &root_matching(&config(app)?, identity)?.real()?,
        current_path,
    )
}
pub fn floating_set_folds(
    app: &AppHandle,
    identity: &FolderIdentity,
    current_path: impl FnOnce() -> Result<String, Error>,
    keys: Vec<String>,
) -> Result<(), Error> {
    folds::set_in(
        &root_matching(&config(app)?, identity)?.real()?,
        current_path,
        keys,
    )
}
/// Saves the note a post-it edits, as `write_note_in` does, only into the notes folder `identity`
/// while it is still the configured one, at the path `current_path` names under `SAVING`, which may
/// refuse: the post-it's note now, after any rename, while it still edits it. Lock order: `SAVING`,
/// then the floating registry. A missing note answers `Conflict` unless `recreate`.
pub fn floating_save(
    app: &AppHandle,
    identity: &FolderIdentity,
    content: &str,
    base: &str,
    recreate: bool,
    current_path: impl FnOnce() -> Result<String, Error>,
) -> Result<Saved, Error> {
    floating_save_at(
        &config(app)?,
        identity,
        content,
        base,
        recreate,
        current_path,
    )
}

/// Changes one ASCII task marker in the displayed version and passes it to the floating writer.
/// A current version with an invalid marker offset is a caller error.
pub fn floating_save_task(
    app: &AppHandle,
    identity: &FolderIdentity,
    path: &str,
    base: &str,
    offset: usize,
    current_path: impl FnOnce() -> Result<String, Error>,
) -> Result<Saved, Error> {
    floating_save_task_at(&config(app)?, identity, path, base, offset, current_path)
}

fn floating_save_task_at(
    config: &Path,
    identity: &FolderIdentity,
    path: &str,
    base: &str,
    offset: usize,
    current_path: impl FnOnce() -> Result<String, Error>,
) -> Result<Saved, Error> {
    let root = root_matching(config, identity)?;
    let Some(mut note) = floating_note_in(&root.real()?, path)? else {
        return Ok(Saved::Conflict);
    };
    if note.version != base {
        return Ok(Saved::Conflict);
    }
    let mark = offset..offset.saturating_add(3);
    let next = match note.text.get(mark) {
        Some("[ ]") => "x",
        Some("[x]" | "[X]") => " ",
        _ => return Err(Error::unexpected("invalid task marker offset")),
    };
    note.text.replace_range(offset + 1..offset + 2, next);
    floating_save_at(config, identity, &note.text, base, false, current_path)
}

fn floating_save_at(
    config: &Path,
    identity: &FolderIdentity,
    content: &str,
    base: &str,
    recreate: bool,
    current_path: impl FnOnce() -> Result<String, Error>,
) -> Result<Saved, Error> {
    too_large(content.len() as u64)?;
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root_matching(config, identity)?;
    let path = current_path()?;
    write_note_locked(&root, &path, content, base, recreate)
}
/// Puts a pasted image beside the note a post-it edits, as `paste_image` does for the panel, only
/// in the notes folder `identity` it opened on and beside the note `editing` names under `SAVING`,
/// so a rename or the end of the edit in between is seen. What `editing` returns with the path,
/// the floating registry's guard, is held until the image is written, so the edit cannot end
/// meanwhile. Lock order: `SAVING`, then the floating registry.
pub fn floating_paste_image<Held>(
    app: &AppHandle,
    identity: &FolderIdentity,
    bytes: &[u8],
    editing: impl FnOnce() -> Result<(String, Held), Error>,
) -> Result<String, Error> {
    floating_paste_image_at(&config(app)?, identity, bytes, editing)
}
fn floating_paste_image_at<Held>(
    config: &Path,
    identity: &FolderIdentity,
    bytes: &[u8],
    editing: impl FnOnce() -> Result<(String, Held), Error>,
) -> Result<String, Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root_matching(config, identity)?;
    let (path, _held) = editing()?;
    paste_image_in(&root, &path, bytes)
}
/// The floating windows saved in the configured notes folder, with its identity, if it is
/// available and the one chosen; see `load_floating`. Under `SAVING`, as every write.
pub fn read_floating(
    app: &AppHandle,
) -> Result<(FolderIdentity, Option<crate::floats::Store>), Error> {
    read_floating_at(&config(app)?)
}
fn read_floating_at(
    config: &Path,
) -> Result<(FolderIdentity, Option<crate::floats::Store>), Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root_in(config)?;
    let identity = identity_of(&root)?;
    let _guard = FLOATING.lock().unwrap_or_else(|e| e.into_inner());
    Ok((identity, load_floating(&root)?))
}
/// Changes the floating windows saved in the notes folder `identity`, only while it is still the
/// configured one, checked under `SAVING`, which the cleanup of attachments that reads them also
/// holds; `change` may still refuse. Never creates the folder, and never overwrites another
/// version's file (`FloatingVersion`).
pub fn update_floating(
    app: &AppHandle,
    identity: &FolderIdentity,
    change: impl FnOnce(&mut crate::floats::Store) -> Result<(), Error>,
) -> Result<(), Error> {
    update_floating_at(&config(app)?, identity, change)
}
fn update_floating_at(
    config: &Path,
    identity: &FolderIdentity,
    change: impl FnOnce(&mut crate::floats::Store) -> Result<(), Error>,
) -> Result<(), Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root_matching(config, identity)?;
    write_floating(&root, change)
}
/// Saves a floating window for `entry`'s image or note in the notes folder `identity`, only while
/// it is still there and `admit` agrees: all under `SAVING`, so neither sending unused images
/// away nor a folder change slips in between.
pub fn add_floating(
    app: &AppHandle,
    identity: &FolderIdentity,
    entry: crate::floats::Entry,
    admit: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    add_floating_at(&config(app)?, identity, entry, admit)
}
fn add_floating_at(
    config: &Path,
    identity: &FolderIdentity,
    entry: crate::floats::Entry,
    admit: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root_matching(config, identity)?;
    resolve(&root, &entry.path, floating_kind(entry.kind))?;
    admit()?;
    write_floating(&root, |store| {
        store.add(entry);
        Ok(())
    })
}
fn write_floating(
    root: &Path,
    change: impl FnOnce(&mut crate::floats::Store) -> Result<(), Error>,
) -> Result<(), Error> {
    let _guard = FLOATING.lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_floating(root)?.ok_or(Error::FloatingVersion)?;
    change(&mut store)?;
    let (dir, _held) = held_derived_dir(root)?;
    write_atomic(&dir.join(FLOATING_FILE), &store.to_bytes())?;
    Ok(())
}
/// The paths floating windows saved in the canonical `root` show, which count as in use: as
/// written and, for those that resolve, as the file they reach, so another spelling of the same
/// file (case, `//`, `./`, a short name) matches too. A file that does not read names none; one
/// that cannot be read stops the caller, as an unreadable note does.
fn floating_paths(root: &Path) -> Result<Vec<String>, Error> {
    let bytes = match fs::read(root.join(DERIVED).join(FLOATING_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut paths = crate::floats::paths(&bytes);
    let resolved: Vec<_> = paths
        .iter()
        .filter_map(|path| resolve_below(root, path, is_image).ok())
        .map(|target| relative(root, &target))
        .collect();
    paths.extend(resolved);
    Ok(paths)
}
/// Called under SETTINGS, before changing the configured folder. Unavailable folders leave legacy
/// bytes untouched and unread. Destination files win after a crash between write and cleanup.
fn try_migrate_derived(root: &Path, settings: &Path) {
    if migrate_derived(root, settings).is_err() {
        // Legacy restoration data must never lock the user out of ordinary notes/preferences.
        eprintln!("[pinned] derived-state migration deferred");
    }
}
/// Runs as every command opens the notes folder, so it costs one read and one look when there is
/// nothing left to move.
fn migrate_derived(root: &Path, settings: &Path) -> Result<(), Error> {
    let bytes = fs::read(settings).unwrap_or_default();
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
    let collapsed = value
        .as_ref()
        .and_then(|value| value.get("collapsed"))
        .cloned();
    let legacy = settings.with_file_name(PINNED_COPY_FILE);
    if collapsed.is_none() && !legacy.try_exists()? {
        return Ok(());
    }
    // Only into the folder chosen: a locked vault's empty mount point must stay empty.
    let chosen = parse(&bytes);
    let expected = chosen
        .space(Which::Active)
        .filter(|space| space.folder == root)
        .and_then(|space| space.folder_id.clone());
    if expected.is_none() || read_marker(root).ok().flatten() != expected {
        return Ok(());
    }
    let _held = hold_ancestry(root)?;
    if legacy.try_exists()? {
        let copy =
            read_copy(&legacy).ok_or_else(|| Error::unexpected("invalid legacy pinned copy"))?;
        // A copy for an earlier folder stays until that folder is selected and available again.
        if copy.folder == root {
            let (dir, _held) = held_derived_dir(root)?;
            let dest = dir.join(PINNED_COPY_FILE);
            if !dest.try_exists()? {
                write_atomic(
                    &dest,
                    &serde_json::to_vec(&copy).map_err(Error::unexpected)?,
                )?;
            }
            read_copy(&dest).ok_or_else(|| Error::unexpected("invalid destination pinned copy"))?;
            fs::remove_file(&legacy)?;
        }
    }
    if let (Some(value), Some(old)) = (value.as_mut(), collapsed) {
        let (dir, _held) = held_derived_dir(root)?;
        let dest = dir.join(COLLAPSED_FILE);
        let targets: BTreeSet<String> = serde_json::from_value(old).map_err(Error::unexpected)?;
        if !dest.try_exists()? {
            write_atomic(
                &dest,
                &serde_json::to_vec(&targets).map_err(Error::unexpected)?,
            )?;
        }
        read_collapsed(&dir)?;
        value
            .as_object_mut()
            .ok_or_else(|| Error::unexpected("invalid settings"))?
            .remove("collapsed");
        write_atomic(
            settings,
            &serde_json::to_vec(value).map_err(Error::unexpected)?,
        )?;
    }
    Ok(())
}
fn read_copy(store: &Path) -> Option<PinnedCopy> {
    serde_json::from_slice(&fs::read(store).ok()?).ok()
}
/// The stored copy, if it holds anything worth restoring.
fn restorable_copy(store: &Path) -> Option<String> {
    read_copy(store)
        .filter(|copy| !copy.text.trim().is_empty())
        .map(|copy| copy.text)
}
/// Best effort: a copy that cannot be written only means a deleted file cannot be restored.
fn keep_copy(store: &Path, root: &Path, text: &str) {
    if read_copy(store).is_some_and(|copy| copy.text == text) {
        return;
    }
    let copy = PinnedCopy {
        folder: root.to_owned(),
        text: text.to_owned(),
    };
    let written = hold_ancestry(store.parent().unwrap_or(root))
        .and_then(|_held| write_atomic(store, &serde_json::to_vec(&copy)?));
    if let Err(error) = written {
        eprintln!("[pinned] failed to keep a copy: {error}");
    }
}
/// The text and version of `_pinned.md`, or `None` if it does not exist.
fn read_pinned(root: &Path) -> Result<Option<(String, String)>, Error> {
    if !exists(&root.join(PINNED)) {
        return Ok(None);
    }
    let text = read_note(&resolve(root, PINNED, markdown)?)?;
    let version = version(text.as_bytes());
    Ok(Some((text, version)))
}
/// Serializes reading `_pinned.md` with updating its copy, so a slower read cannot replace the copy of
/// a newer one.
static PINNED_COPY: Mutex<()> = Mutex::new(());
fn pinned_state(root: &Path, store: &Path, collapsed: &BTreeSet<String>) -> Result<Pinned, Error> {
    let guard = PINNED_COPY.lock().unwrap_or_else(|e| e.into_inner());
    let _held = hold_ancestry(store.parent().ok_or(Error::InvalidPath)?)?;
    let Some((text, version)) = read_pinned(root)? else {
        return Ok(Pinned {
            version: String::new(),
            items: Vec::new(),
            restorable: restorable_copy(store).is_some(),
        });
    };
    keep_copy(store, root, &text);
    drop(guard);
    let canonical = root.canonicalize()?;
    let items = pinned::parse(&text)
        .into_iter()
        .map(|item| PinnedItem {
            missing: item.kind == Kind::Note
                && resolve_below(&canonical, &item.target, markdown).is_err(),
            collapsed: collapsed.contains(&item.target),
            item,
        })
        .collect();
    Ok(Pinned {
        version,
        items,
        restorable: false,
    })
}
/// Applies a line edit to the current `_pinned.md` and saves it against the version it was read at. If
/// the file changed in between, it is read again and the edit applied to the new text; after
/// `PINNED_TRIES` such losses the edit is abandoned. A missing file is created.
fn edit_pinned(root: &Path, edit: impl Fn(&str) -> String) -> Result<(), Error> {
    for _ in 0..PINNED_TRIES {
        let (text, base) = read_pinned(root)?.unwrap_or_default();
        let edited = edit(&text);
        if edited == text {
            return Ok(());
        }
        if let Saved::Saved { .. } = save_note_in(root, PINNED, &edited, &base)? {
            return Ok(());
        }
    }
    Err(Error::PinnedChanged)
}
/// Brings back the last version read, only if `_pinned.md` is absent: an empty base never replaces.
fn restore_pinned_in(root: &Path, store: &Path) -> Result<(), Error> {
    let _held = hold_ancestry(store.parent().ok_or(Error::InvalidPath)?)?;
    if let Some(text) = restorable_copy(store) {
        save_note_in(root, PINNED, &text, "")?;
    }
    Ok(())
}
/// The pinned list of `root` as the UI shows it. Each pinned command opens the notes folder once and
/// answers this, so the UI needs no second call.
fn pinned_in(root: &Path) -> Result<Pinned, Error> {
    let (dir, _held) = held_derived_dir(root)?;
    pinned_state(root, &dir.join(PINNED_COPY_FILE), &read_collapsed(&dir)?)
}
pub fn pinned(app: &AppHandle) -> Result<Pinned, Error> {
    pinned_in(&root(app)?)
}
/// Whether `_pinned.md` of the notes folder `identity`, while it is still the configured one, pins
/// the note at `path`: by its exact target, as the panel's list matches its items.
pub fn floating_pinned(
    app: &AppHandle,
    identity: &FolderIdentity,
    path: &str,
) -> Result<bool, Error> {
    let root = root_matching(&config(app)?, identity)?;
    Ok(read_pinned(&root)?.is_some_and(|(text, _)| {
        pinned::parse(&text)
            .iter()
            .any(|item| item.kind == Kind::Note && item.target == path)
    }))
}
/// `target` is a note's path (it must exist) or an http(s) URL. `title` is the link text.
pub fn pin(app: &AppHandle, target: &str, title: &str) -> Result<Pinned, Error> {
    let root = root(app)?;
    pin_in(&root, target, title)?;
    pinned_in(&root)
}
fn pin_in(root: &Path, target: &str, title: &str) -> Result<(), Error> {
    let (kind, target) = match pinned_kind(target) {
        Kind::Url => {
            let url = tauri::Url::parse(target).map_err(|e| Error::InvalidUrl {
                detail: e.to_string(),
            })?;
            (Kind::Url, url.to_string())
        }
        Kind::Note => {
            resolve(root, target, markdown)?;
            (Kind::Note, target.to_owned())
        }
    };
    edit_pinned(root, |text| pinned::pin(text, kind, &target, title))
}
fn pinned_kind(target: &str) -> Kind {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Kind::Url
    } else {
        Kind::Note
    }
}
/// Works for a missing note too: that is what "remove" is for.
pub fn unpin(app: &AppHandle, target: &str) -> Result<Pinned, Error> {
    let root = root(app)?;
    edit_pinned(&root, |text| pinned::unpin(text, target))?;
    update_collapsed(&root, |collapsed| {
        collapsed.remove(target);
    })?;
    pinned_in(&root)
}
/// Reorder only the version the UI displayed; never silently apply a stale positional intent.
fn move_pinned_in(root: &Path, target: &str, to: &str, base: &str) -> Result<(), Error> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let (text, current) = read_pinned(root)?.ok_or(Error::PinnedChanged)?;
    if current != base {
        return Err(Error::PinnedChanged);
    }
    let edited = pinned::move_item(&text, target, to);
    if edited == text {
        return Ok(());
    }
    let path = resolve(root, PINNED, markdown)?;
    match replace_note(&path, edited.as_bytes(), base, false)? {
        Saved::Saved { .. } => Ok(()),
        Saved::Conflict => Err(Error::PinnedChanged),
    }
}
pub fn move_pinned(app: &AppHandle, target: &str, to: &str, base: &str) -> Result<Pinned, Error> {
    let root = root(app)?;
    move_pinned_in(&root, target, to, base)?;
    pinned_in(&root)
}
pub fn set_collapsed(app: &AppHandle, target: &str, collapsed: bool) -> Result<Pinned, Error> {
    let root = root(app)?;
    update_collapsed(&root, |targets| {
        if collapsed {
            targets.insert(target.to_owned());
        } else {
            targets.remove(target);
        }
    })?;
    pinned_in(&root)
}
pub fn restore_pinned(app: &AppHandle) -> Result<Pinned, Error> {
    let root = root(app)?;
    {
        let (dir, _held) = held_derived_dir(&root)?;
        restore_pinned_in(&root, &dir.join(PINNED_COPY_FILE))?;
    }
    pinned_in(&root)
}
/// Bound IPC writes and disk use for accidental large clipboard images (10 MiB).
pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
pub const fn image_too_large() -> Error {
    Error::ImageTooLarge {
        limit_mb: (MAX_ATTACHMENT_BYTES / (1024 * 1024)) as u64,
    }
}
/// The image without the zeros some sources pad it with after its end, as Edge does when an image
/// is dragged out of it: after a JPEG's end marker or a PNG's end chunk. Anything else stays whole.
fn without_padding(bytes: &[u8]) -> &[u8] {
    // An image over the limit is refused next, without being searched first.
    if bytes.last() != Some(&0) || bytes.len() > MAX_ATTACHMENT_BYTES {
        return bytes;
    }
    let end = if bytes.starts_with(b"\xff\xd8\xff") {
        bytes
            .windows(2)
            .rposition(|pair| pair == b"\xff\xd9")
            .map(|at| at + 2)
    } else if bytes.starts_with(b"\x89PNG") {
        // The end chunk's type, then its 4-byte checksum.
        bytes
            .windows(4)
            .rposition(|four| four == b"IEND")
            .map(|at| at + 8)
    } else {
        None
    };
    match end {
        Some(end) if end <= bytes.len() && bytes[end..].iter().all(|&b| b == 0) => &bytes[..end],
        _ => bytes,
    }
}
fn attachment_extension(bytes: &[u8]) -> Result<&'static str, Error> {
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(image_too_large());
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Ok("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Ok("webp")
    } else {
        Err(Error::UnsupportedImage)
    }
}

fn attachment_path(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    is_attachment(path)
        && parent
            .iter()
            .any(|name| name.eq_ignore_ascii_case("attachments"))
        && !parent
            .iter()
            .any(|name| name.to_string_lossy().starts_with('.'))
}

/// This scan must fail if a note might have been missed. Unlike the display list, a skipped
/// directory cannot be taken as evidence that a file is unused. Hold each directory while
/// visiting it, so a link cannot be swapped in during the scan.
fn scan_notes(dir: &Path, visit: &mut impl FnMut(&Path) -> Result<(), Error>) -> Result<(), Error> {
    let _held = platform::hold_directory(dir)?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_file() {
            visit(&entry.path())?;
        } else if kind.is_dir() && !entry.file_name().eq_ignore_ascii_case(DERIVED) {
            scan_notes(&entry.path(), visit)?;
        }
    }
    Ok(())
}

fn attachment_note(path: &Path) -> Result<String, Error> {
    let mut text = String::new();
    platform::open_plain_file(path)?.read_to_string(&mut text)?;
    Ok(text)
}

/// Finds available attachments and checks references against live and trashed notes, but those of
/// trash entry `except`. With a selection, only those exact paths are considered, even when another
/// name aliases a real file.
fn unused_images_in(
    root: &Path,
    selection: Option<&BTreeSet<&str>>,
    except: Option<&str>,
) -> Result<Vec<String>, Error> {
    let root = root.canonicalize()?;
    let _held = hold_ancestry(&root)?;
    let mut candidates = Vec::new();
    let mut notes = Vec::new();
    scan_notes(&root, &mut |file| {
        let path = file.strip_prefix(&root).map_err(|_| Error::OutsideFolder)?;
        if markdown(file) {
            notes.push((relative(&root, file), attachment_note(file)?));
        } else if attachment_path(path) {
            let path = relative(&root, file);
            if selection.is_none_or(|selected| selected.contains(path.as_str())) {
                candidates.push(path);
            }
        }
        Ok(())
    })?;
    if candidates.is_empty() {
        return Ok(candidates);
    }

    let dir = root.join(DERIVED).join(trash::DIR);
    match hold_ancestry(&dir) {
        Ok(_held) => scan_notes(&dir, &mut |file| {
            if markdown(file) {
                // Each entry holds what was deleted at its original path. For a deleted folder,
                // that includes every note below it.
                let path = file.strip_prefix(&dir).map_err(|_| Error::OutsideFolder)?;
                if except.is_some_and(|id| path.starts_with(id)) {
                    return Ok(());
                }
                let original: PathBuf = path.iter().skip(1).collect();
                let original = if original.as_os_str().is_empty() {
                    path
                } else {
                    &original
                };
                notes.push((relative(Path::new(""), original), attachment_note(file)?));
            }
            Ok(())
        })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(trash_error(&dir, error)),
    }

    let mut used = attachments::referenced(
        &candidates,
        notes
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    // A floating window shows it, open or saved to reopen.
    used.extend(attachments::listed(&candidates, &floating_paths(&root)?));
    let mut unused: Vec<_> = candidates
        .iter()
        .filter(|p| !used.contains(p.as_str()))
        .cloned()
        .collect();
    sort_paths(&mut unused, |path| path);
    Ok(unused)
}

/// The images in `attachments` folders below the canonical `root`, which the caller holds, that the
/// note at `note` references (`attachments::referenced`).
fn images_of(root: &Path, note: &Path) -> Result<Vec<String>, Error> {
    let mut candidates = Vec::new();
    scan_notes(root, &mut |file| {
        let path = file.strip_prefix(root).map_err(|_| Error::OutsideFolder)?;
        if is_image(path) && attachment_path(path) {
            candidates.push(relative(root, file));
        }
        Ok(())
    })?;
    let text = attachment_note(note)?;
    let path = relative(root, note);
    let mine = attachments::referenced(&candidates, [(path.as_str(), text.as_str())]);
    Ok(mine.into_iter().map(str::to_owned).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnusedImages {
    folder_id: String,
    paths: Vec<String>,
}

pub fn unused_images(app: &AppHandle) -> Result<UnusedImages, Error> {
    let root = root(app)?;
    let folder_id = read_marker(&root)?.ok_or(Error::FolderUnrecognized)?;
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    Ok(UnusedImages {
        folder_id,
        paths: unused_images_in(&root, None, None)?,
    })
}

/// Sends away those of `paths` that no note references, live or in the trash but in entry `entry`:
/// into that entry of the notes folder's own trash, under `.images` (decision 0013), otherwise as
/// `send_away` does, but only once the entry is known to be gone: any other failure keeps the image
/// where it is. Only while `root`'s marker still holds `folder_id` (`ImagesFolderChanged`).
fn send_images_in(
    root: &Path,
    paths: &[String],
    entry: Option<&str>,
    (folder_id, chosen): (&str, u64),
    recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
) -> Result<(), Error> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    if folder_choices() != chosen || read_marker(root)?.as_deref() != Some(folder_id) {
        return Err(Error::ImagesFolderChanged);
    }
    let root = root.canonicalize()?;
    let selection = paths.iter().map(String::as_str).collect();
    for path in unused_images_in(&root, Some(&selection), entry)? {
        let path = checked(&path, attachment_path)?;
        let parent = path.parent().ok_or(Error::InvalidPath)?;
        let (dir, _held) = hold_folder(&root, parent)?;
        let target = dir.join(path.file_name().ok_or(Error::InvalidPath)?);
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        }
        if target.canonicalize()? != target {
            continue;
        }
        if let Some(id) = entry {
            let put = trash_dir(&root).and_then(|(trash, _held)| {
                trash::put_image(&trash, id, path, &target).map_err(Error::from)
            });
            let Err(error) = put else { continue };
            eprintln!("[delete] image not in its note's entry: {error:?}");
            let gone = trash_path(&root).map(|trash| fs::symlink_metadata(trash.join(id)));
            if !matches!(gone, Ok(Err(e)) if e.kind() == io::ErrorKind::NotFound) {
                continue;
            }
        }
        send_away(&root, &target, &recycle)?;
    }
    Ok(())
}

pub fn recycle_images(app: &AppHandle, folder_id: &str, paths: &[String]) -> Result<(), Error> {
    let chosen = folder_choices();
    let root = root(app)?;
    send_images_in(
        &root,
        paths,
        None,
        (folder_id, chosen),
        recycler(cached_reach(&root)),
    )
}

fn paste_image_in(root: &Path, path: &str, bytes: &[u8]) -> Result<String, Error> {
    let bytes = without_padding(bytes);
    let ext = attachment_extension(bytes)?;
    let note = resolve(root, path, markdown)?;
    let parent = note.parent().ok_or(Error::InvalidPath)?;
    if root
        .join(path)
        .parent()
        .ok_or(Error::InvalidPath)?
        .canonicalize()?
        != parent
    {
        return Err(Error::AttachmentFolderUnsafe);
    }
    // Lock canonical ancestry so no component can be swapped for a junction during the write.
    let held = hold_ancestry(parent).map_err(|_| Error::AttachmentFolderUnsafe)?;
    // Revalidate after locking: resolve may have raced with an ancestor rename.
    if resolve(root, path, markdown)? != note {
        return Err(Error::AttachmentFolderUnsafe);
    }
    let image = attach(&note, held, bytes, ext)?;
    Ok(attachment_link(&image))
}
/// The longest name an image takes from its note, before its counter and extension.
const IMAGE_STEM: usize = 30;

/// An image's name from its note's: lowercase, without accents, words joined by hyphens and cut at
/// one within `IMAGE_STEM`, so its link reads without escapes; "image" when nothing is left.
fn image_stem(note: &str) -> String {
    let mut slug = String::new();
    for c in note.chars().flat_map(char::to_lowercase) {
        let folded = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'ç' | 'ć' | 'č' => "c",
            'ď' | 'đ' => "d",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'ğ' => "g",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
            'ł' | 'ľ' => "l",
            'ñ' | 'ń' | 'ň' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
            'ř' => "r",
            'ś' | 'š' | 'ş' => "s",
            'ť' | 'ţ' => "t",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            'æ' => "ae",
            'œ' => "oe",
            'ß' => "ss",
            // Combining accents, as in a decomposed "é", fold away with nothing.
            '\u{300}'..='\u{36f}' => "",
            c if c.is_alphanumeric() => {
                slug.push(c);
                continue;
            }
            _ => "-",
        };
        slug.push_str(folded);
    }
    let mut stem = String::new();
    for word in slug.split('-').filter(|word| !word.is_empty()) {
        let joined = stem.chars().count() + usize::from(!stem.is_empty()) + word.chars().count();
        if joined > IMAGE_STEM {
            // A first word too long to fit is cut rather than leaving nothing.
            if stem.is_empty() {
                stem = word.chars().take(IMAGE_STEM).collect();
            }
            break;
        }
        if !stem.is_empty() {
            stem.push('-');
        }
        stem.push_str(word);
    }
    if stem.is_empty() {
        "image".to_owned()
    } else {
        stem
    }
}

/// Writes an image named after `note` into its canonical parent's `attachments` folder, holding
/// the ancestry in `held`. Adds a counter when the name is taken. Answers the new file's path.
fn attach(note: &Path, mut held: Vec<fs::File>, bytes: &[u8], ext: &str) -> Result<PathBuf, Error> {
    let parent = note.parent().ok_or(Error::InvalidPath)?;
    let stem = note.file_stem().ok_or(Error::InvalidPath)?;
    let mut name = std::ffi::OsString::from(image_stem(&stem.to_string_lossy()));
    name.push(format!(".{ext}"));
    let folder = parent.join("attachments");
    match fs::create_dir(&folder) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    held.push(platform::hold_directory(&folder).map_err(|_| Error::AttachmentFolderUnsafe)?);
    let temp = write_temp(&folder.join(&name), bytes)?;
    let numbered = (2..=u32::MAX).map(|n| format!("-{n}"));
    let placed = place(&temp, &folder, &name, false, numbered, |_| false);
    if placed.is_err() {
        let _ = fs::remove_file(&temp);
    }
    placed
}
/// The link from a note to an image `attach` put beside it.
fn attachment_link(image: &Path) -> String {
    const ENCODE: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    let name = image.file_name().unwrap_or_default().to_string_lossy();
    format!("attachments/{}", utf8_percent_encode(&name, ENCODE))
}
pub fn paste_image(app: &AppHandle, path: &str, bytes: &[u8]) -> Result<String, Error> {
    paste_image_in(&root(app)?, path, bytes)
}
/// Creates the note `path` holding `content` and then a link to `image`, which goes into the
/// attachments beside it as a pasted image does, in the folder whose marker holds `folder_id`, the
/// one the capture started in; another answers `FolderChanged` before anything is written. A taken
/// name answers `Conflict`, also before anything is written. Then the image is written and the note
/// created whole by `publish`, in one write and only while its name is still free: nothing writes
/// the note again, so a note deleted meanwhile cannot come back and the note never exists without its
/// link. Nothing is ever deleted: if the note is not created, the image stays and `ImageKept` names it.
fn create_with_image_in(
    root: &Path,
    folder_id: &str,
    path: &str,
    content: &str,
    image: &[u8],
    publish: fn(&Path, &str, &[u8]) -> Result<Saved, Error>,
) -> Result<Saved, Error> {
    let image = without_padding(image);
    let ext = attachment_extension(image)?;
    too_large(content.len() as u64)?;
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    if read_marker(root)?.as_deref() != Some(folder_id) {
        return Err(Error::FolderChanged);
    }
    // Reservations name the folder as configured, not canonical.
    if reserved(root, path) {
        return Ok(Saved::Conflict);
    }
    let target = root.canonicalize()?.join(checked(path, markdown)?);
    if exists(&target) {
        return Ok(Saved::Conflict);
    }
    let parent = target.parent().ok_or(Error::InvalidPath)?;
    // No link on the way: the image must land beside the note, inside the folder.
    if parent.canonicalize()? != parent {
        return Err(Error::AttachmentFolderUnsafe);
    }
    let held = hold_ancestry(parent).map_err(|_| Error::AttachmentFolderUnsafe)?;
    let attached = attach(&target, held, image, ext)?;
    let note = format!("{content}![]({})", attachment_link(&attached));
    match publish(root, path, note.as_bytes()) {
        Ok(saved @ Saved::Saved { .. }) => Ok(saved),
        // Another app took the name since the check, or the write failed.
        _ => Err(Error::ImageKept {
            path: display(&attached),
        }),
    }
}
/// The notes folder a capture goes into, as the path and marker id it has now: `create_with_image`
/// writes only there.
pub fn capture_folder(app: &AppHandle) -> Result<(String, String), Error> {
    let root = root(app)?;
    let id = read_marker(&root)?.ok_or(Error::FolderUnrecognized)?;
    Ok((root.to_string_lossy().into_owned(), id))
}
/// `create_with_image_in` in the notes folder, if it is still the one `capture_folder` answered
/// `folder` and `folder_id` for when the capture started.
pub fn create_with_image(
    app: &AppHandle,
    folder: &str,
    folder_id: &str,
    path: &str,
    content: &str,
    image: &[u8],
) -> Result<Saved, Error> {
    let root = root(app)?;
    if root.to_string_lossy() != folder {
        return Err(Error::FolderChanged);
    }
    create_with_image_in(&root, folder_id, path, content, image, recreate_note)
}
/// A backup a save left behind, for example when the app closed between the two renames that put an
/// external version back.
#[derive(Serialize, Debug, PartialEq)]
pub struct Leftover {
    /// The backup itself.
    path: String,
    /// The note it came from, which may no longer exist.
    note: String,
    /// Last write, in milliseconds since the Unix epoch; 0 if unknown.
    modified: u64,
}
/// The note a backup came from: `<note>.<pid>-<n>.docdock-bak`, where `<note>` is a `.md` file.
fn leftover_note(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let (note, id) = name
        .strip_suffix(BACKUP_SUFFIX)?
        .strip_suffix('.')?
        .rsplit_once('.')?;
    let (pid, n) = id.split_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let note = path.with_file_name(note);
    (digits(pid) && digits(n) && markdown(&note)).then_some(note)
}
fn is_leftover(path: &Path) -> bool {
    leftover_note(path).is_some()
}
/// Milliseconds since the Unix epoch, if the time is known.
fn millis(time: io::Result<std::time::SystemTime>) -> Option<u64> {
    let since = time.ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(since.as_millis() as u64)
}
fn modified(path: &Path) -> u64 {
    millis(fs::metadata(path).and_then(|m| m.modified())).unwrap_or(0)
}
/// Taken under the save lock: a save in progress owns its backup for a moment, and that is not a
/// leftover.
fn leftovers_in(root: &Path) -> Result<Vec<Leftover>, Error> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = Vec::new();
    walk(root, &mut |entry, folder| {
        if folder {
            return;
        }
        let path = entry.path();
        if let Some(note) = leftover_note(&path) {
            found.push(Leftover {
                path: relative(root, &path),
                note: relative(root, &note),
                modified: entry
                    .metadata()
                    .ok()
                    .and_then(|m| millis(m.modified()))
                    .unwrap_or(0),
            });
        }
    })?;
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}
pub fn leftovers(app: &AppHandle) -> Result<Vec<Leftover>, Error> {
    leftovers_in(&root(app)?)
}
/// Renames a leftover to its note's name or, if that is taken, to `<stem> (<label>).md`,
/// `<stem> (<label> 2).md` and so on, as `place` does. Never overwrites, never deletes and never takes
/// a name a Recycle Bin Undo reserves. Returns the new note's path.
fn restore_in(root: &Path, leftover: &str, label: &str) -> Result<String, Error> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let canonical = root.canonicalize()?;
    let source = resolve(&canonical, leftover, is_leftover)?;
    let note = leftover_note(&source).ok_or(Error::InvalidPath)?;
    let (folder, name) = (note.parent(), note.file_name());
    let (folder, name) = folder.zip(name).ok_or(Error::InvalidPath)?;
    let numbered = (2..=100).map(|n| match n {
        2 => format!(" ({label})"),
        _ => format!(" ({label} {})", n - 1),
    });
    let target = place(&source, folder, name, false, numbered, |candidate| {
        reserved(root, &relative(&canonical, candidate))
    })?;
    Ok(relative(&canonical, &target))
}
pub fn restore(app: &AppHandle, leftover: &str) -> Result<String, Error> {
    let label = match *app.state::<Locale>() {
        Locale::En => "recovered",
        Locale::PtBr => "recuperada",
    };
    restore_in(&root(app)?, leftover, label)
}
/// Whether `path`, relative to the notes folder `identity`, is still what a floating window of
/// `kind` may show: `false` when it is gone or never could be, an error when the folder or the disk
/// cannot tell, such as a locked vault, or the folder is no longer `identity`.
pub fn floating_present(
    app: &AppHandle,
    identity: &FolderIdentity,
    kind: crate::floats::Kind,
    path: &str,
) -> Result<bool, Error> {
    present_in(
        &root_matching(&config(app)?, identity)?,
        path,
        floating_kind(kind),
    )
}
fn present_in(root: &Path, path: &str, allowed: fn(&Path) -> bool) -> Result<bool, Error> {
    let Ok(relative) = checked(path, allowed) else {
        return Ok(false);
    };
    match fs::symlink_metadata(root.join(relative)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    match resolve(root, path, allowed) {
        Ok(_) => Ok(true),
        Err(Error::InvalidPath | Error::OutsideFolder) => Ok(false),
        Err(error) => Err(error),
    }
}
/// Resolves only visible notes or plain folders inside the trusted root; holds their ancestors
/// while the shell parses the path, so a folder cannot be replaced by a junction meanwhile.
fn reveal_target(root: &Path, path: &str, folder: bool) -> Result<(PathBuf, Vec<fs::File>), Error> {
    if folder {
        let relative = checked(path, |_| true)?;
        if !path
            .split('/')
            .all(|name| !name.starts_with('.') && windows_name(name))
        {
            return Err(Error::InvalidPath);
        }
        hold_folder(root, relative)
    } else {
        let target = resolve(root, path, markdown)?;
        let held = hold_ancestry(target.parent().ok_or(Error::InvalidPath)?)?;
        if resolve(root, path, markdown)? != target {
            return Err(Error::OutsideFolder);
        }
        Ok((target, held))
    }
}

/// The item checked by `reveal_target`, named below the folder's path as chosen, such as a drive
/// letter: the shell refuses the canonical path of a vault mounted by WinFsp (Cryptomator).
fn reveal_path(root: &Path, path: &str) -> PathBuf {
    root.join(path.replace('/', "\\"))
}

/// `reveal_path` once it reaches, with the validated item held, the very item `reveal_target`
/// checked: a link on the chosen path swapped before this is refused. One swapped after, while the
/// shell parses the path, is the gap writes by path accept too ("Folder and its availability"); a
/// reveal only shows a folder.
fn reveal_checked(
    root: &Path,
    path: &str,
    folder: bool,
) -> Result<(PathBuf, Vec<fs::File>), Error> {
    let (target, held) = reveal_target(root, path, folder)?;
    let shown = reveal_path(root, path);
    if shown.canonicalize()? != target.canonicalize()? {
        return Err(Error::OutsideFolder);
    }
    Ok((shown, held))
}

pub fn reveal(app: &AppHandle, path: &str, folder: bool) -> Result<(), Error> {
    let (shown, _held) = reveal_checked(&root(app)?, path, folder)?;
    platform::reveal(&shown)
}

pub fn floating_reveal(
    app: &AppHandle,
    identity: &FolderIdentity,
    path: &str,
) -> Result<(), Error> {
    let root = root_matching(&config(app)?, identity)?;
    let (shown, _held) = reveal_checked(&root, path, false)?;
    platform::reveal(&shown)
}

/// `path`, relative to the recognized notes folder, is an image `note-asset` would serve. Returns
/// the folder choices counted before the check, so the caller can tell if another folder was chosen
/// since.
pub fn check_image(app: &AppHandle, path: &str) -> Result<u64, Error> {
    let choices = folder_choices();
    resolve(&root(app)?, path, is_image)?;
    Ok(choices)
}
/// `path`, relative to the recognized notes folder, is a `.md` note inside it. Returns the folder
/// choices counted before the check and the folder's identity.
pub fn check_note(app: &AppHandle, path: &str) -> Result<(u64, FolderIdentity), Error> {
    let choices = folder_choices();
    let root = root(app)?;
    resolve(&root, path, markdown)?;
    Ok((choices, identity_of(&root)?))
}
/// The notes folder configured now is at `path`, as the watcher names it.
pub fn is_configured_folder(app: &AppHandle, path: &Path) -> bool {
    config(app).is_ok_and(|config| load(&config).active_folder() == Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tauri::http::{
        Request, Response, StatusCode,
        header::{CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
    };

    fn image_response(webview: &str, root: Option<PathBuf>, uri: &str) -> Response<Vec<u8>> {
        assets::asset_response_for(
            webview,
            || root.map(|path| (path, None, ())),
            |_| None,
            webview == "main",
            &Request::get(uri).body(Vec::new()).unwrap(),
        )
    }
    pub(super) struct Temp(pub(super) PathBuf);
    impl Temp {
        pub(super) fn new() -> Self {
            // The clock alone collides between parallel tests on Windows.
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "docdock-test-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// Refuses listing a folder to everyone, by SID, until dropped; declared after `Temp`, so the
    /// folder can be deleted.
    struct Unlistable(PathBuf);
    impl Unlistable {
        fn new(dir: &Path) -> Self {
            assert!(icacls(dir, &["/deny", "*S-1-1-0:(RD)"]));
            Self(dir.to_owned())
        }
    }
    impl Drop for Unlistable {
        fn drop(&mut self) {
            icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
        }
    }
    fn icacls(dir: &Path, args: &[&str]) -> bool {
        std::process::Command::new("icacls")
            .arg(dir)
            .args(args)
            .output()
            .is_ok_and(|out| out.status.success())
    }
    pub(super) fn mklink(flags: &[&str], link: &Path, target: &Path) -> bool {
        std::process::Command::new("cmd")
            .args(["/C", "mklink"])
            .args(flags)
            .arg(link)
            .arg(target)
            .output()
            .unwrap()
            .status
            .success()
    }

    #[test]
    fn a_field_that_does_not_parse_reads_as_its_default_and_keeps_the_others() {
        let defaults = serde_json::to_value(parse(br#"{"folder":"notes"}"#)).unwrap();
        let flags = ["null", "42", "{}", "[]", r#""true""#].as_slice();
        for (field, values) in [
            ("allowed_sites", ["42", "{}"].as_slice()),
            ("site_permissions", &["42", "{}"]),
            ("theme", &["null", "42", "{}", "true", r#""future-theme""#]),
            ("search_engine", &["null", "42", "{}", r#""future-engine""#]),
            ("custom_search_url", &["null", "42", "{}"]),
            ("note_order", &["null", "42", "{}", r#""future-order""#]),
            ("group_by_date", flags),
            ("relative_dates", flags),
            ("auto_collapse_sections", flags),
            ("record_frontmatter_dates", flags),
            ("note_search_suggestions", flags),
            ("escape_clears_search", flags),
            (
                "link_destination",
                &["null", "42", "{}", "true", r#""future-browser""#],
            ),
            (
                "note_preview",
                &["null", "42", "{}", "true", r#""future-preview""#],
            ),
            ("spelling_off", flags),
            ("group_by_folder", flags),
            ("vault_file", &["42", "{}", "[]"]),
            ("side", &[r#""top""#, "42"]),
            ("width", &[r#""wide""#, "-1", "{}"]),
            ("activation_shortcut", &["42", "{}", "[]"]),
            ("spaces", &["42", "{}", r#"[{"id":1}]"#]),
            ("active_space_id", &["42", "{}", r#""gone""#]),
            ("primary_space_id", &["42", "{}", r#""gone""#]),
        ] {
            for value in values {
                let json = format!(r#"{{"folder":"notes","{field}":{value}}}"#);
                let settings = parse(json.as_bytes());
                assert_eq!(serde_json::to_value(settings).unwrap(), defaults, "{json}");
            }
        }
    }
    #[test]
    fn search_provider_settings_read_existing_and_new_choices() {
        use crate::web::SearchEngine;
        for (name, engine) in [
            ("duckduckgo", SearchEngine::DuckDuckGo),
            ("brave", SearchEngine::Brave),
            ("startpage", SearchEngine::Startpage),
            ("ecosia", SearchEngine::Ecosia),
            ("google", SearchEngine::Google),
            ("bing", SearchEngine::Bing),
            ("custom", SearchEngine::Custom),
        ] {
            let json = serde_json::json!({"search_engine": name});
            let settings: Settings = serde_json::from_value(json).unwrap();
            assert_eq!(settings.search_engine, engine);
            assert_eq!(
                serde_json::to_value(settings).unwrap()["search_engine"],
                name
            );
        }
    }
    #[test]
    fn note_preview_settings_read_all_modes() {
        for (name, mode) in [
            ("off", NotePreviewMode::Off),
            ("hover", NotePreviewMode::Hover),
            ("alt", NotePreviewMode::Alt),
        ] {
            let json = serde_json::json!({"note_preview": name});
            let settings: Settings = serde_json::from_value(json).unwrap();
            assert_eq!(settings.note_preview, mode);
            assert_eq!(
                serde_json::to_value(settings).unwrap()["note_preview"],
                name
            );
        }
    }
    #[test]
    fn site_exceptions_keep_valid_entries_and_drop_widened_ones() {
        let settings: Settings = serde_json::from_str(
            r#"{"allowed_sites":["example.com",5,"www.other.net","x.net#.example.com"]}"#,
        )
        .unwrap();
        assert_eq!(settings.allowed_sites, ["example.com"]);
    }

    // Catch arbitrary-file launches through an edited setting or a picker with the filter bypassed.
    #[test]
    fn vault_refuses_other_extensions() {
        let t = Temp::new();
        let file = t.0.join("vault.exe");
        fs::write(&file, "").unwrap();
        assert_eq!(validate_vault_file(&file), Err(Error::InvalidVaultFile));
    }
    #[test]
    fn vault_refuses_relative_paths() {
        assert_eq!(
            validate_vault_file(Path::new("vault.cryptomator")),
            Err(Error::InvalidVaultFile)
        );
    }
    #[test]
    fn vault_reports_removed_file() {
        let t = Temp::new();
        assert_eq!(
            validate_vault_file(&t.0.join("vault.cryptomator")),
            Err(Error::VaultFileMissing)
        );
    }
    #[test]
    fn vault_refuses_directory_with_matching_extension() {
        let t = Temp::new();
        let path = t.0.join("vault.cryptomator");
        fs::create_dir(&path).unwrap();
        assert_eq!(validate_vault_file(&path), Err(Error::InvalidVaultFile));
    }
    #[test]
    fn vault_accepts_existing_file_case_insensitively() {
        let t = Temp::new();
        let file = t.0.join("vault.CRYPTOMATOR");
        fs::write(&file, "").unwrap();
        assert_eq!(
            validate_vault_file(&file).unwrap(),
            fs::canonicalize(file).unwrap()
        );
    }
    #[test]
    fn vault_refuses_link_to_another_file_type() {
        let t = Temp::new();
        let file = t.0.join("vault.exe");
        let link = t.0.join("vault.cryptomator");
        fs::write(&file, "").unwrap();
        if !mklink(&[], &link, &file) {
            return;
        }
        assert_eq!(validate_vault_file(&link), Err(Error::InvalidVaultFile));
    }
    #[test]
    fn list_filters_and_sorts() {
        let t = Temp::new();
        fs::create_dir(t.0.join(".oculta")).unwrap();
        fs::create_dir(t.0.join("sub")).unwrap();
        for p in ["z.MD", "A.md", "x.txt", ".oculta/segredo.md", "sub/b.md"] {
            fs::write(t.0.join(p), "").unwrap();
        }
        fs::write(t.0.join(".ponto.md"), "").unwrap();
        let paths: Vec<_> = list(&t.0)
            .unwrap()
            .notes
            .into_iter()
            .map(|n| n.path)
            .collect();
        assert_eq!(paths, [".ponto.md", "A.md", "sub/b.md", "z.MD"]);
    }
    #[test]
    fn the_watcher_reports_changes_to_what_is_listed_only() {
        let root = Path::new(r"C:\notes");
        let shown = |p: &str| shown_change(root, &root.join(p));
        assert!(shown(".ponto.md") && shown("sub/b.md") && shown("sub"));
        assert!(!shown(".oculta/segredo.md") && !shown("a.md.1-2.docdock-tmp"));
    }
    #[test]
    fn a_subfolder_that_cannot_be_read_is_skipped_and_reported() {
        let t = Temp::new();
        for dir in ["locked/inner", "sub"] {
            fs::create_dir_all(t.0.join(dir)).unwrap();
        }
        for note in ["a.md", "locked/b.md", "sub/c.md"] {
            fs::write(t.0.join(note), "").unwrap();
        }
        let _refused = Unlistable::new(&t.0.join("locked"));
        let listing = list(&t.0).unwrap();
        let paths: Vec<_> = listing.notes.into_iter().map(|n| n.path).collect();
        assert_eq!(paths, ["a.md", "sub/c.md"]);
        assert_eq!(listing.skipped, ["locked"]);
        assert_eq!(folders_in(&t.0).unwrap(), ["sub"]);
    }
    #[test]
    fn a_notes_folder_that_cannot_be_read_fails_the_listing() {
        let t = Temp::new();
        let notes = t.0.join("notes");
        fs::create_dir(&notes).unwrap();
        let _refused = Unlistable::new(&notes);
        assert!(list(&notes).is_err());
    }
    #[test]
    fn bulk_read_skips_unreadable_notes_and_returns_the_rest() {
        let t = Temp::new();
        fs::write(t.0.join("ok.md"), "fine").unwrap();
        fs::write(t.0.join("binary.md"), [0xff_u8, 0xfe]).unwrap();
        let ask = ["binary.md", "gone.md", "ok.md"].map(String::from);
        let got = read_many(&t.0, &ask);
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].path.as_str(), got[0].text.as_str()),
            ("ok.md", "fine")
        );
        assert!(got[0].modified > 0);
    }
    #[test]
    fn bulk_read_refuses_paths_outside_the_folder() {
        let t = Temp::new();
        let notes = t.0.join("notes");
        fs::create_dir(&notes).unwrap();
        fs::write(t.0.join("outside.md"), "secret").unwrap();
        let ask = ["../outside.md", "C:/outside.md"].map(String::from);
        assert!(read_many(&notes, &ask).is_empty());
    }
    #[test]
    fn revealing_a_folder_refuses_paths_outside_the_root() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        fs::create_dir(t.0.join("outside")).unwrap();
        for path in ["../outside", "C:/outside", "/outside", "", ".", ".docdock"] {
            assert!(reveal_target(&root, path, true).is_err(), "{path}");
        }
    }
    #[test]
    fn revealing_a_folder_refuses_a_junction_outside_the_root() {
        let t = Temp::new();
        let root = t.0.join("notes");
        let outside = t.0.join("outside");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        assert!(mklink(&["/J"], &root.join("alias"), &outside));
        assert!(reveal_target(&root, "alias", true).is_err());
    }
    #[test]
    fn revealing_keeps_commas_and_unicode_in_the_item_path() {
        let t = Temp::new();
        fs::create_dir(t.0.join("ação, work")).unwrap();
        fs::write(t.0.join("ação, work/note, one.md"), "note").unwrap();
        let (folder, held) = reveal_target(&t.0, "ação, work", true).unwrap();
        assert_eq!(folder, t.0.canonicalize().unwrap().join("ação, work"));
        drop(held);
        let (note, _) = reveal_target(&t.0, "ação, work/note, one.md", false).unwrap();
        assert_eq!(note, folder.join("note, one.md"));
    }
    #[test]
    fn rejects_unsafe_paths() {
        let t = Temp::new();
        fs::write(t.0.join("ok.md"), "ok").unwrap();
        assert!(resolve(&t.0, "ok.md", markdown).is_ok());
        for p in [
            "../ok.md",
            "/ok.md",
            "C:/ok.md",
            "//servidor/ok.md",
            "ok.md:oculto",
            "ok.txt",
            "sub\\ok.md",
        ] {
            assert!(resolve(&t.0, p, markdown).is_err(), "{p}");
        }
    }
    // Internal data must never become editable notes through a hand-written pin or alias.
    fn internal_notes(t: &Temp) -> Vec<String> {
        [".docdock", ".docdock/trash/x", "nested/.DOCDOCK"]
            .into_iter()
            .map(|dir| {
                fs::create_dir_all(t.0.join(dir)).unwrap();
                let path = format!("{dir}/x.md");
                fs::write(t.0.join(&path), "private").unwrap();
                path
            })
            .collect()
    }
    #[test]
    fn opening_internal_notes_is_refused() {
        let t = Temp::new();
        for path in internal_notes(&t) {
            assert_eq!(resolve(&t.0, &path, markdown), Err(Error::InvalidPath));
        }
    }
    #[test]
    fn saving_internal_notes_is_refused() {
        let t = Temp::new();
        for path in internal_notes(&t) {
            assert_eq!(
                save_note_in(&t.0, &path, "changed", &version(b"private")),
                Err(Error::InvalidPath)
            );
            assert_eq!(fs::read_to_string(t.0.join(path)).unwrap(), "private");
        }
    }
    #[test]
    fn recreating_internal_notes_is_refused() {
        let t = Temp::new();
        for path in internal_notes(&t) {
            fs::remove_file(t.0.join(&path)).unwrap();
            assert_eq!(
                save_note_in(&t.0, &path, "changed", ""),
                Err(Error::InvalidPath)
            );
            assert!(!t.0.join(path).exists());
        }
    }
    #[test]
    fn pinning_internal_notes_is_refused() {
        let t = Temp::new();
        for path in internal_notes(&t) {
            assert_eq!(pin_in(&t.0, &path, "private"), Err(Error::InvalidPath));
        }
        assert!(!t.0.join(PINNED).exists());
    }
    #[test]
    fn canonical_aliases_cannot_open_internal_notes() {
        let t = Temp::new();
        for (index, path) in internal_notes(&t).iter().enumerate() {
            let alias = format!("alias{index}");
            assert!(
                mklink(
                    &["/J"],
                    &t.0.join(&alias),
                    &t.0.join(path).parent().unwrap().canonicalize().unwrap()
                ),
                "could not create alias {index} for {path}"
            );
            assert_eq!(
                resolve(&t.0, &format!("{alias}/x.md"), markdown),
                Err(Error::InvalidPath)
            );
        }
    }
    #[test]
    fn does_not_follow_junction_outside_folder() {
        let t = Temp::new();
        let (notas, fora) = (t.0.join("notas"), t.0.join("fora"));
        fs::create_dir(&notas).unwrap();
        fs::create_dir(&fora).unwrap();
        fs::write(fora.join("segredo.md"), "x").unwrap();
        assert!(mklink(&["/J"], &notas.join("atalho"), &fora));
        assert!(list(&notas).unwrap().notes.is_empty());
        assert!(resolve(&notas, "atalho/segredo.md", markdown).is_err());
    }
    #[test]
    fn pasted_images_accept_only_known_formats() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("sub/a.md"), "unchanged").unwrap();
        let png = b"\x89PNG\r\n\x1a\n";
        let paste = |bytes: &[u8]| paste_image_in(&t.0, "sub/a.md", bytes);
        for (bytes, ext) in [
            (png.as_slice(), "png"),
            (b"\xff\xd8\xff", "jpg"),
            (b"GIF87a", "gif"),
            (b"GIF89a", "gif"),
            (b"RIFF1234WEBP", "webp"),
        ] {
            assert_eq!(attachment_extension(bytes), Ok(ext));
        }
        for bytes in [
            b"<svg/>".as_slice(),
            b"BM1234",
            b"RIFF",
            b"",
            b"not an image",
        ] {
            assert_eq!(paste(bytes), Err(Error::UnsupportedImage));
        }
        assert_eq!(
            paste(&vec![0; MAX_ATTACHMENT_BYTES + 1]),
            Err(Error::ImageTooLarge { limit_mb: 10 })
        );
        assert!(paste_image_in(&t.0, "../a.md", png).is_err());
        assert!(!t.0.join("sub/attachments").exists());
        assert_eq!(
            fs::read_to_string(t.0.join("sub/a.md")).unwrap(),
            "unchanged"
        );
    }
    #[test]
    fn pasted_images_never_overwrite() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("sub/a.md"), "unchanged").unwrap();
        let png = b"\x89PNG\r\n\x1a\n";
        let paste = |bytes: &[u8]| paste_image_in(&t.0, "sub/a.md", bytes);
        let first = paste(png).unwrap();
        assert_eq!(first, "attachments/a.png");
        let folder = t.0.join("sub/attachments");
        fs::write(folder.join("A-2.PNG"), "kept").unwrap();
        let next = paste(b"\x89PNG\r\n\x1a\nnext").unwrap();
        assert_eq!(next, "attachments/a-3.png");
        assert_eq!(fs::read_to_string(folder.join("A-2.PNG")).unwrap(), "kept");
        let real = t.0.canonicalize().unwrap();
        let response = image_response("main", Some(real), "/sub/attachments/a.png");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body(), png);
        assert_eq!(
            fs::read_to_string(t.0.join("sub/a.md")).unwrap(),
            "unchanged"
        );
    }
    // Catches images dragged out of Edge saved with tens of kilobytes of zeros after their end.
    #[test]
    fn padding_after_an_image_end_is_dropped() {
        let jpeg = b"\xff\xd8\xff\xe0data\x00\xff\xd9";
        assert_eq!(without_padding(&[&jpeg[..], &[0; 16]].concat()), jpeg);
        let png = b"\x89PNG\r\n\x1a\nIHDRdataIEND\xaeB`\x82";
        assert_eq!(without_padding(&[&png[..], &[0; 16]].concat()), png);
        // Zeros inside the image, before its end marker, are its own.
        let inner = b"\xff\xd8\xff\xe0\xff\xd9\x00\x00more\x00";
        assert_eq!(without_padding(inner), inner);
    }
    // Catches image links full of escapes, or image names as long as their note's.
    #[test]
    fn an_image_name_is_a_short_plain_slug_of_its_note() {
        assert_eq!(image_stem("Receitas de Pão: Ação!"), "receitas-de-pao-acao");
        assert_eq!(image_stem("Cafe\u{301} 東京"), "cafe-東京");
        assert_eq!(
            image_stem("Planilha de custos do segundo semestre"),
            "planilha-de-custos-do-segundo"
        );
        assert_eq!(image_stem(&"x".repeat(40)), "x".repeat(30));
        assert_eq!(image_stem("¿?"), "image");
    }
    /// A notes folder marked as chosen, for captures.
    fn marked() -> (Temp, String) {
        let t = Temp::new();
        let id = stamp(&t.0).unwrap();
        (t, id)
    }
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";
    #[test]
    fn a_captured_note_is_created_with_its_image_linked() {
        let (t, id) = marked();
        let created = create_with_image_in(
            &t.0,
            &id,
            "Page (%20) & fragment #1.md",
            "---\n---\n\n",
            PNG,
            recreate_note,
        );
        assert!(matches!(created, Ok(Saved::Saved { .. })));
        assert_eq!(
            fs::read_to_string(t.0.join("Page (%20) & fragment #1.md")).unwrap(),
            "---\n---\n\n![](attachments/page-20-fragment-1.png)"
        );
        assert_eq!(
            fs::read(t.0.join("attachments/page-20-fragment-1.png")).unwrap(),
            PNG
        );
    }
    #[test]
    fn a_capture_under_a_taken_name_conflicts_before_writing_its_image() {
        let (t, id) = marked();
        fs::write(t.0.join("Page.md"), "kept").unwrap();
        assert_eq!(
            create_with_image_in(&t.0, &id, "Page.md", "new", PNG, recreate_note),
            Ok(Saved::Conflict)
        );
        assert_eq!(fs::read_to_string(t.0.join("Page.md")).unwrap(), "kept");
        assert!(!t.0.join("attachments").exists());
    }
    #[test]
    fn a_capture_whose_note_fails_keeps_its_image() {
        let (t, id) = marked();
        let failed = create_with_image_in(&t.0, &id, "Page.md", "", PNG, |_, _, _| {
            Err(Error::unexpected("disk full"))
        });
        let image = t.0.canonicalize().unwrap().join("attachments/page.png");
        assert_eq!(
            failed,
            Err(Error::ImageKept {
                path: display(&image)
            })
        );
        assert_eq!(fs::read(&image).unwrap(), PNG);
    }
    #[test]
    fn a_capture_into_another_folder_at_the_same_path_writes_nothing() {
        let (t, _) = marked();
        let started = new_folder_id();
        assert_eq!(
            create_with_image_in(&t.0, &started, "Page.md", "", PNG, recreate_note),
            Err(Error::FolderChanged)
        );
        assert!(!t.0.join("Page.md").exists());
        assert!(!t.0.join("attachments").exists());
    }
    #[test]
    fn attachments_reject_junctions() {
        let t = Temp::new();
        fs::create_dir(t.0.join("notes")).unwrap();
        fs::create_dir(t.0.join("outside")).unwrap();
        fs::write(t.0.join("notes/a.md"), "").unwrap();
        assert!(mklink(
            &["/J"],
            &t.0.join("notes").join("attachments"),
            &t.0.join("outside")
        ));
        assert_eq!(
            paste_image_in(&t.0.join("notes"), "a.md", b"GIF89a"),
            Err(Error::AttachmentFolderUnsafe)
        );
        assert_eq!(fs::read_dir(t.0.join("outside")).unwrap().count(), 0);
    }
    // Regression: images were held to the note size limit, so a pasted 3 MiB photo did not show.
    #[test]
    fn images_larger_than_a_note_are_served() {
        let t = Temp::new();
        let big = vec![7u8; 3 * 1024 * 1024];
        fs::write(t.0.join("big.jpg"), &big).unwrap();
        let response = image_response("main", Some(t.0.canonicalize().unwrap()), "/big.jpg");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body().len(), big.len());
    }
    #[test]
    fn images_reach_only_app_windows() {
        let t = Temp::new();
        let (notas, fora) = (t.0.join("notas"), t.0.join("fora"));
        fs::create_dir_all(notas.join("com espaco")).unwrap();
        fs::create_dir(&fora).unwrap();
        fs::write(fora.join("segredo.png"), "x").unwrap();
        for p in [
            "com espaco/foto.PNG",
            "nota.md",
            "tabela.csv",
            "arquivo.pdf",
        ] {
            fs::write(notas.join(p), "imagem").unwrap();
        }
        assert!(mklink(&["/J"], &notas.join("atalho"), &fora));
        let real = notas.canonicalize().unwrap();
        let pedir = |webview, uri| image_response(webview, Some(real.clone()), uri);

        let ok = pedir("main", "/com%20espaco/foto.PNG");
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.body(), b"imagem");
        assert_eq!(ok.headers()[CONTENT_TYPE], "image/png");
        assert_eq!(ok.headers()[X_CONTENT_TYPE_OPTIONS], "nosniff");

        let preview = pedir("image-preview", "/com%20espaco/foto.PNG");
        assert_eq!(preview.status(), StatusCode::OK);
        for label in ["web", "tweak", "float-9"] {
            let refused = pedir(label, "/com%20espaco/foto.PNG");
            assert_eq!(refused.status(), StatusCode::FORBIDDEN, "{label}");
            assert!(refused.body().is_empty(), "{label}");
        }

        for uri in [
            "/../fora/segredo.png",
            "/%2e%2e/fora/segredo.png",
            "/..%2ffora%2fsegredo.png",
            "/..%5cfora%5csegredo.png",
            "/atalho/segredo.png",
            "/tabela.csv",
            "/arquivo.pdf",
            "/nota.md",
            "/com%20espaco/foto.PNG%3Aoculto",
            "/%FF.png",
            "/",
        ] {
            assert_eq!(pedir("main", uri).status(), StatusCode::NOT_FOUND, "{uri}");
        }
        let sem_pasta = image_response("main", None, "/com%20espaco/foto.PNG");
        assert_eq!(sem_pasta.status(), StatusCode::NOT_FOUND);

        // File symlinks require Windows developer mode; without it, this case does not apply.
        if mklink(&[], &notas.join("falso.png"), &notas.join("nota.md")) {
            assert_eq!(pedir("main", "/falso.png").status(), StatusCode::NOT_FOUND);
        }
    }
    #[test]
    fn oversized_notes_are_neither_read_nor_saved() {
        let t = Temp::new();
        let p = t.0.join("grande.md");
        fs::write(&p, vec![b'x'; MAX_NOTE_BYTES as usize]).unwrap();
        assert!(read_note(&p).is_ok());
        let grande = "x".repeat(MAX_NOTE_BYTES as usize + 1);
        assert!(save_note_in(&t.0, "grande.md", &grande, "").is_err());
        fs::write(&p, &grande).unwrap();
        assert!(read_note(&p).is_err());
    }
    #[test]
    fn recreating_a_deleted_note_never_overwrites_a_taken_name() {
        let t = Temp::new();
        let path = t.0.join("a.md");
        let text = "mine\r\n";
        assert!(matches!(
            save_note_in(&t.0, "a.md", text, "old"),
            Ok(Saved::Saved { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        fs::write(&path, "external").unwrap();
        assert_eq!(
            recreate_note(&t.0, "a.md", text.as_bytes()),
            Ok(Saved::Conflict)
        );
        assert_eq!(save_note_in(&t.0, "a.md", text, ""), Ok(Saved::Conflict));
        assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    }
    #[test]
    fn a_rewrite_never_brings_back_a_note_deleted_since_it_was_read() {
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        let base = version(b"a");
        fs::remove_file(t.0.join("a.md")).unwrap();
        assert_eq!(
            write_note_in(&t.0, "a.md", "rewritten", &base, false),
            Ok(Saved::Conflict)
        );
        assert!(!exists(&t.0.join("a.md")));
    }
    #[test]
    fn save_never_writes_outside_folder() {
        let t = Temp::new();
        let (notas, fora) = (t.0.join("notas"), t.0.join("fora.md"));
        fs::create_dir(&notas).unwrap();
        fs::write(&fora, "fora").unwrap();
        assert!(save_note_in(&notas, "../fora.md", "x", &version(b"fora")).is_err());
        assert_eq!(fs::read_to_string(&fora).unwrap(), "fora");
        assert!(save_note_in(&notas, "../escape.md", "x", "").is_err());
        assert!(save_note_in(&notas, "missing/a.md", "x", "").is_err());
        fs::create_dir(t.0.join("real")).unwrap();
        assert!(mklink(&["/J"], &notas.join("link"), &t.0.join("real")));
        assert!(save_note_in(&notas, "link/a.md", "x", "").is_err());
        assert!(!t.0.join("real/a.md").exists());
        // Junctions are refused even when they point back inside the folder.
        fs::create_dir(notas.join("real")).unwrap();
        assert!(mklink(&["/J"], &notas.join("inner"), &notas.join("real")));
        assert!(save_note_in(&notas, "inner/a.md", "x", "").is_err());
        assert!(!notas.join("real/a.md").exists());
        assert!(!t.0.join("escape.md").exists());
    }
    #[test]
    fn save_refuses_external_changes() {
        let t = Temp::new();
        let notas = t.0.join("notas");
        fs::create_dir(&notas).unwrap();
        let p = notas.join("a.md");
        fs::write(&p, "um\r\n").unwrap();
        let base = version(b"um\r\n");
        fs::write(&p, "externo").unwrap();
        let conflict = save_note_in(&notas, "a.md", "meu", &base);
        assert_eq!(conflict, Ok(Saved::Conflict));
        assert_eq!(fs::read_to_string(&p).unwrap(), "externo");

        let saved = save_note_in(&notas, "a.md", "dois\r\n", &version(b"externo"));
        let version_dois = version(b"dois\r\n");
        assert_eq!(fs::read_to_string(&p).unwrap(), "dois\r\n");
        assert_eq!(
            saved,
            Ok(Saved::Saved {
                version: version_dois.clone()
            })
        );

        // An external write between the check and the replace ends up in the backup: it goes back to
        // the note, our copy is discarded and nothing else is left.
        let backup = notas.join("a.md.0-0.docdock-bak");
        fs::write(&backup, "externo2").unwrap();
        let conflict = settle(&p, &backup, b"dois\r\n", &version(b"externo"), false);
        assert_eq!(conflict, Ok(Saved::Conflict));
        assert_eq!(fs::read_to_string(&p).unwrap(), "externo2");
        assert_eq!(fs::read_dir(&notas).unwrap().count(), 1);
        fs::write(&backup, "externo2").unwrap();
        let saved = settle(&p, &backup, b"tres", &version(b"externo2"), false);
        assert!(matches!(saved, Ok(Saved::Saved { .. })));
        assert_eq!(fs::read_dir(&notas).unwrap().count(), 1);
    }
    #[test]
    fn failed_save_keeps_original_and_removes_temp() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = Temp::new();
        let p = t.0.join("a.md");
        fs::write(&p, "original").unwrap();
        // A temp left by a crash is never deleted, reused or listed as a note.
        let leftover =
            t.0.join(format!("a.md.{}-0.{TEMP_SUFFIX}", std::process::id()));
        fs::write(&leftover, "novo").unwrap();
        // Another app holding the note without delete sharing makes the replace fail.
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&p)
            .unwrap();
        let error = save_note_in(&t.0, "a.md", "novo", &version(b"original")).unwrap_err();
        assert!(matches!(error, Error::SaveFailed { .. }), "{error:?}");
        drop(lock);
        assert_eq!(fs::read_to_string(&p).unwrap(), "original");
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 2);
        assert_eq!(fs::read_to_string(&leftover).unwrap(), "novo");
        let paths: Vec<_> = list(&t.0)
            .unwrap()
            .notes
            .into_iter()
            .map(|n| n.path)
            .collect();
        assert_eq!(paths, ["a.md"]);
    }
    #[test]
    fn reorder_rejects_a_stale_displayed_version() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        let original = "- [A](a.md)\n- [B](b.md)\n";
        fs::write(root.join(PINNED), original).unwrap();
        let base = version(original.as_bytes());
        let external = format!("# External edit\n{original}");
        fs::write(root.join(PINNED), &external).unwrap();
        assert!(matches!(
            move_pinned_in(&root, "a.md", "b.md", &base),
            Err(Error::PinnedChanged)
        ));
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), external);
    }
    #[test]
    fn reorder_does_not_recreate_an_externally_deleted_file() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        assert!(matches!(
            move_pinned_in(&root, "a.md", "b.md", "old"),
            Err(Error::PinnedChanged)
        ));
        assert!(!root.join(PINNED).exists());
    }
    #[test]
    fn reorder_atomically_preserves_handwritten_content() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        let original = "# Pins\r\n- [A](a.md)\r\n<!-- keep -->\n- [B](b.md)";
        fs::write(root.join(PINNED), original).unwrap();
        move_pinned_in(&root, "b.md", "a.md", &version(original.as_bytes())).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "# Pins\r\n- [B](b.md)\r\n<!-- keep -->\n- [A](a.md)"
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    }
    #[test]
    fn collapsed_groups_follow_folder_renames_and_deletes_without_touching_dates_or_siblings() {
        let mut keys = BTreeSet::from([
            "folder:A".into(),
            "folder:A/sub".into(),
            "folder:A-other".into(),
            "today".into(),
        ]);
        remap_collapsed_folders(&mut keys, "a", Some("Renamed"));
        assert_eq!(
            keys,
            BTreeSet::from([
                "folder:Renamed".into(),
                "folder:Renamed/sub".into(),
                "folder:A-other".into(),
                "today".into()
            ])
        );
        remap_collapsed_folders(&mut keys, "Renamed", None);
        assert_eq!(
            keys,
            BTreeSet::from(["folder:A-other".into(), "today".into()])
        );
    }

    #[test]
    fn collapsed_groups_roundtrip_inside_the_notes_folder() {
        let t = Temp::new();
        update_collapsed_groups(&t.0, |keys| {
            keys.insert("folder:Private".into());
        })
        .unwrap();
        assert_eq!(
            read_collapsed_groups(&t.0).unwrap(),
            BTreeSet::from(["folder:Private".into()])
        );
    }

    #[test]
    fn collapsed_groups_refuse_to_overwrite_corrupt_state() {
        let t = Temp::new();
        let (dir, _held) = held_derived_dir(&t.0).unwrap();
        let file = dir.join(COLLAPSED_GROUPS_FILE);
        fs::write(&file, "broken").unwrap();
        assert!(update_collapsed_groups(&t.0, BTreeSet::clear).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "broken");
    }

    #[test]
    fn folder_grouping_wins_and_older_settings_keep_date_grouping() {
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap().grouping();
        assert_eq!(read(r#"{"group_by_date":true}"#), Grouping::Date);
        assert_eq!(
            read(r#"{"group_by_date":true,"group_by_folder":true}"#),
            Grouping::Folder
        );
    }
    /// A notes folder and a separate place for the copy of `_pinned.md`.
    pub(super) fn pinned_setup(t: &Temp) -> (PathBuf, PathBuf) {
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        let store = held_derived_dir(&root).unwrap().0.join(PINNED_COPY_FILE);
        (root, store)
    }
    #[test]
    fn collapsed_groups_never_recreate_a_missing_notes_folder() {
        let t = Temp::new();
        let missing = t.0.join("missing");
        assert!(
            update_collapsed_groups(&missing, |keys| {
                keys.insert("today".into());
            })
            .is_err()
        );
        assert!(!missing.exists());
    }

    fn no_collapsed() -> BTreeSet<String> {
        BTreeSet::new()
    }
    /// `settings.json` in `t` after choosing `root`, with `extra` fields added.
    fn chosen(t: &Temp, root: &Path, extra: serde_json::Value) -> PathBuf {
        let settings = t.0.join("settings.json");
        choose_in(&settings, root.to_owned()).unwrap();
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        for (key, field) in extra.as_object().unwrap() {
            value[key] = field.clone();
        }
        fs::write(&settings, serde_json::to_vec(&value).unwrap()).unwrap();
        settings
    }
    /// The active space in `settings`.
    fn active(settings: &Path) -> Space {
        load(settings).space(Which::Active).cloned().unwrap()
    }
    fn load_value(settings: &Path) -> serde_json::Value {
        serde_json::from_slice(&fs::read(settings).unwrap()).unwrap()
    }
    /// `settings.json` in `t` as written before markers existed: `fields` without an id.
    fn earlier_settings(t: &Temp, fields: serde_json::Value) -> PathBuf {
        let settings = t.0.join("settings.json");
        fs::write(&settings, serde_json::to_vec(&fields).unwrap()).unwrap();
        settings
    }
    /// Every path below `dir`, relative to it.
    fn tree(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        fn visit(root: &Path, dir: &Path, found: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                found.push(relative(root, &path));
                if path.is_dir() {
                    visit(root, &path, found);
                }
            }
        }
        visit(dir, dir, &mut found);
        found.sort();
        found
    }
    fn rename(root: &Path, from: &str, to: &str) -> Result<(), Error> {
        let base = version(&fs::read(root.join(from)).unwrap());
        rename_note_in(root, from, to, &base, ("A", "B"))
    }
    #[test]
    fn renaming_never_takes_an_existing_name() {
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        fs::write(t.0.join("b.md"), "b").unwrap();
        assert_eq!(rename(&t.0, "a.md", "B.md"), Err(Error::RenameConflict));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "a");
        assert_eq!(fs::read_to_string(t.0.join("b.md")).unwrap(), "b");
    }
    #[test]
    fn renaming_a_note_changed_since_it_was_read_does_nothing() {
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        let base = version(b"a");
        fs::write(t.0.join("a.md"), "external").unwrap();
        let renamed = rename_note_in(&t.0, "a.md", "b.md", &base, ("A", "B"));
        assert_eq!(renamed, Err(Error::RenameConflict));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "external");
        assert!(!exists(&t.0.join("b.md")));
    }
    #[test]
    fn renaming_moves_the_note_and_its_pinned_items() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub/a.md"), "body").unwrap();
        fs::write(
            root.join(PINNED),
            "- [A](sub/a.md)
- [C](c.md)
",
        )
        .unwrap();
        assert_eq!(rename(&root, "sub/a.md", "sub/B.md"), Ok(()));
        assert!(!exists(&root.join("sub/a.md")));
        assert_eq!(fs::read_to_string(root.join("sub/B.md")).unwrap(), "body");
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [B](sub/B.md)
- [C](c.md)
"
        );
    }
    #[test]
    fn renaming_reports_the_new_name_when_the_pinned_list_cannot_follow() {
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        // A folder under the pinned name cannot be read or written as the list.
        fs::create_dir(t.0.join(PINNED)).unwrap();
        let renamed = rename(&t.0, "a.md", "b.md");
        assert_eq!(
            renamed,
            Err(Error::PinnedNotRenamed {
                path: "b.md".into()
            })
        );
        assert_eq!(fs::read_to_string(t.0.join("b.md")).unwrap(), "a");
    }
    #[test]
    fn deleting_an_empty_folder_removes_only_that_directory() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("parent/empty")).unwrap();
        assert_eq!(
            delete_folder_in(&t.0, "parent/empty", |_| panic!(
                "empty folder must not recycle"
            )),
            Ok(Removal::default())
        );
        assert!(!t.0.join("parent/empty").exists());
        assert!(t.0.join("parent").is_dir());
    }
    #[test]
    fn deleting_a_folder_takes_hidden_content_to_the_recycle_bin() {
        let t = Temp::new();
        fs::create_dir(t.0.join("folder")).unwrap();
        fs::write(t.0.join("folder/.hidden"), "keep").unwrap();
        let bin = t.0.join("bin");
        assert_eq!(
            delete_folder_in(&t.0, "folder", |p| to_bin(p, &bin)),
            Ok(Removal::default())
        );
        assert_eq!(
            fs::read_to_string(bin.join("folder/.hidden")).unwrap(),
            "keep"
        );
    }
    #[test]
    fn deleting_a_folder_removes_only_pins_inside_it() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("folder/sub")).unwrap();
        fs::write(t.0.join("folder/sub/a.md"), "keep in bin").unwrap();
        fs::write(t.0.join(PINNED), "# Pins\n- [A](FOLDER/sub/a.md)\n- [B](folder-other/a.md)\n- [Web](https://example.com/folder/a.md)\n").unwrap();
        let bin = t.0.join("bin");
        assert_eq!(
            delete_folder_in(&t.0, "folder", |p| to_bin(p, &bin)),
            Ok(Removal::default())
        );
        assert_eq!(
            fs::read_to_string(t.0.join(PINNED)).unwrap(),
            "# Pins\n- [B](folder-other/a.md)\n- [Web](https://example.com/folder/a.md)\n"
        );
        assert_eq!(
            fs::read_to_string(bin.join("folder/sub/a.md")).unwrap(),
            "keep in bin"
        );
    }
    #[test]
    fn deleting_a_folder_blocks_late_saves_from_recreating_it() {
        let t = Temp::new();
        fs::create_dir(t.0.join("folder")).unwrap();
        fs::write(t.0.join("folder/a.md"), "before").unwrap();
        let base = version(b"before");
        let bin = t.0.join("bin");
        delete_folder_in(&t.0, "folder", |p| to_bin(p, &bin)).unwrap();
        assert!(save_note_in(&t.0, "folder/a.md", "late save", &base).is_err());
        assert!(!t.0.join("folder").exists());
    }
    #[test]
    fn a_deleted_folder_can_be_explicitly_recreated_and_used() {
        let t = Temp::new();
        fs::create_dir(t.0.join("folder")).unwrap();
        delete_folder_in(&t.0, "folder", |_| unreachable!()).unwrap();
        create_folder_in(&t.0, "folder").unwrap();
        assert!(matches!(
            save_note_in(&t.0, "folder/a.md", "new", ""),
            Ok(Saved::Saved { .. })
        ));
    }
    #[test]
    fn deleting_a_folder_refuses_root_outside_and_internal_paths() {
        let t = Temp::new();
        for path in [
            "",
            ".",
            "..",
            "../outside",
            "/",
            "C:/outside",
            "a/../../outside",
            ".hidden",
            "a/.hidden",
            "_pinned.md",
            "folder/.",
            "folder/",
            "folder//sub",
            "folder.",
            "folder ",
        ] {
            assert!(
                delete_folder_in(&t.0, path, |_| panic!("unsafe path")).is_err(),
                "{path}"
            );
        }
        assert!(t.0.is_dir());
    }
    /// `target`'s 8.3 alias, `None` on a volume without short names.
    fn short_alias(target: &Path) -> Option<String> {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("cmd")
            .args(["/D", "/C"])
            .raw_arg(format!(
                "for %I in (\"{}\") do @echo %~snxI",
                target.display()
            ))
            .output()
            .unwrap();
        assert!(output.status.success());
        let alias = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if target
            .file_name()
            .is_some_and(|name| name == alias.as_str())
        {
            eprintln!("8.3 alias unavailable on this volume; verify alias refusal manually");
            return None;
        }
        Some(alias)
    }
    #[test]
    fn deleting_a_folder_refuses_short_name_aliases() {
        let t = Temp::new();
        let target = t.0.join("Long folder name for alias");
        fs::create_dir(&target).unwrap();
        let Some(alias) = short_alias(&target) else {
            return;
        };
        assert!(
            t.0.join(&alias).is_dir(),
            "expected an existing short alias: {alias}"
        );
        assert_eq!(
            delete_folder_in(&t.0, &alias, |_| panic!("alias must not recycle")),
            Err(Error::InvalidPath)
        );
        assert!(target.is_dir());
    }
    #[test]
    fn deleting_a_folder_refuses_junctions_at_every_level() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("real/sub")).unwrap();
        assert!(mklink(&["/J"], &t.0.join("link"), &t.0.join("real")));
        for path in ["link", "link/sub"] {
            assert_eq!(
                delete_folder_in(&t.0, path, |_| panic!("junction")),
                Err(Error::OutsideFolder)
            );
        }
        assert!(t.0.join("real/sub").is_dir());
    }

    /// As `delete_note_in` where the Recycle Bin would take the note, if `recycle` lets it.
    fn delete_note_bin(
        root: &Path,
        relative: &str,
        recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>,
    ) -> Result<Removal, Error> {
        delete_note_in(root, relative, recycle, |_| Ok(true))
    }
    /// Moves a deleted note into `bin`, as the Recycle Bin would.
    /// Moves `file` into `bin`, as the Recycle Bin would, and answers where it landed.
    fn to_bin(file: &Path, bin: &Path) -> io::Result<Option<PathBuf>> {
        fs::create_dir_all(bin)?;
        let landed = bin.join(file.file_name().unwrap());
        fs::rename(file, &landed)?;
        Ok(Some(landed))
    }
    /// Whether Undo can bring the note back.
    pub(super) fn delete(root: &Path, bin: &Path, path: &str) -> Result<bool, Error> {
        delete_note_bin(root, path, |file| to_bin(file, bin)).map(|removal| removal.undo)
    }
    /// Delete and Undo tests share what Undo needs, deleted notes and moved items, which hiding the
    /// panel clears for every folder.
    pub(super) fn deleting() -> std::sync::MutexGuard<'static, ()> {
        static SERIAL: Mutex<()> = Mutex::new(());
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }
    #[test]
    fn undo_restores_what_the_recycle_bin_got_even_if_the_path_was_swapped() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "original").unwrap();
        let deleted = delete_note_bin(&t.0, "a.md", |file| {
            // Another app moves the note away and puts a different file at its path.
            fs::rename(file, t.0.join("moved.md"))?;
            fs::write(file, "replacement")?;
            to_bin(file, &t.0.join("bin"))
        });
        assert_eq!(deleted.map(|removal| removal.undo), Ok(true));
        assert_eq!(undo_delete_in(&t.0, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "replacement");
        assert_eq!(
            fs::read_to_string(t.0.join("moved.md")).unwrap(),
            "original"
        );
    }
    #[test]
    fn a_delete_finishing_after_the_panel_hid_keeps_nothing_for_undo() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        let deleted = delete_note_bin(&t.0, "a.md", |file| {
            forget_deleted();
            to_bin(file, &t.0.join("bin"))
        });
        assert_eq!(deleted.map(|removal| removal.undo), Ok(false));
        assert_eq!(undo_delete_in(&t.0, "a.md"), Err(Error::UndoUnavailable));
        assert!(!reserved(&t.0, "a.md"));
    }
    #[test]
    fn undoing_a_delete_brings_back_the_note_and_its_pinned_items() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body\r\n").unwrap();
        let list = "# Mine\r\n- [A](a.md)\r\n- [C](c.md)\r\n";
        fs::write(root.join(PINNED), list).unwrap();
        assert_eq!(delete(&root, &t.0.join("bin"), "a.md"), Ok(true));
        assert!(!exists(&root.join("a.md")));
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "# Mine\r\n- [C](c.md)\r\n"
        );
        assert_eq!(undo_delete_in(&root, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "body\r\n");
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), list);
    }
    #[test]
    fn undoing_a_delete_never_overwrites_a_note_that_took_the_name() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "deleted").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        fs::write(t.0.join("a.md"), "new").unwrap();
        assert_eq!(
            undo_delete_in(&t.0, "a.md"),
            Err(Error::RestoreTaken {
                path: "a.md".into()
            })
        );
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "new");
        // Once the name is free again, Undo still has the note.
        fs::remove_file(t.0.join("a.md")).unwrap();
        assert_eq!(undo_delete_in(&t.0, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "deleted");
    }
    #[test]
    fn an_editor_saving_a_deleted_note_does_not_recreate_it() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        for base in [version(b"a"), String::new()] {
            assert_eq!(
                save_note_in(&t.0, "A.md", "late edit", &base),
                Ok(Saved::Conflict)
            );
        }
        assert!(!exists(&t.0.join("a.md")));
    }
    #[test]
    fn renaming_cannot_take_the_name_of_a_deleted_note() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "a").unwrap();
        fs::write(t.0.join("b.md"), "b").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        assert_eq!(rename(&t.0, "b.md", "a.md"), Err(Error::RenameConflict));
        assert!(exists(&t.0.join("b.md")));
    }
    /// The Recycle Bin refusing, as on a vault: the item goes to the notes folder's own trash.
    pub(super) fn refused_bin(_: &Path) -> io::Result<Option<PathBuf>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn trash_of(root: &Path) -> PathBuf {
        root.join(DERIVED).join(trash::DIR)
    }
    /// Deletes the note at `path` to the trash and answers its entry id.
    pub(super) fn trash_note(root: &Path, path: &str) -> String {
        delete_note_bin(root, path, refused_bin)
            .unwrap()
            .trash
            .unwrap()
    }
    #[test]
    fn unused_candidates_are_supported_files_inside_visible_attachment_folders() {
        let t = Temp::new();
        let candidates = [
            "sub/ATTACHMENTS/deeper/cover.JPEG",
            "other/cover.png",
            ".hidden/attachments/hidden.png",
            "sub/ATTACHMENTS/.hidden/hidden.png",
            "sub/ATTACHMENTS/unsupported.exe",
        ];
        for path in candidates {
            let file = t.0.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"fixture").unwrap();
        }
        assert_eq!(unused_images_in(&t.0, None, None).unwrap(), [candidates[0]]);
    }
    #[test]
    fn unused_scan_protects_referenced_media_and_lists_every_new_type() {
        let t = Temp::new();
        fs::create_dir(t.0.join("attachments")).unwrap();
        let extensions = [
            "svg", "mp3", "m4a", "ogg", "wav", "mp4", "webm", "csv", "pdf",
        ];
        let mut expected = Vec::new();
        let mut text = String::new();
        for ext in extensions {
            let unused = format!("attachments/unused.{ext}");
            let used = format!("attachments/in use.{ext}");
            fs::write(t.0.join(&unused), b"fixture").unwrap();
            fs::write(t.0.join(&used), b"fixture").unwrap();
            text.push_str(&format!("![](attachments/in%20use.{ext})\n"));
            expected.push(unused);
        }
        fs::write(t.0.join("note.md"), text).unwrap();
        sort_paths(&mut expected, |path| path);
        assert_eq!(unused_images_in(&t.0, None, None).unwrap(), expected);
    }
    #[test]
    fn a_note_in_a_trashed_folder_resolves_links_from_its_original_path() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir_all(t.0.join("sub/attachments")).unwrap();
        fs::create_dir_all(t.0.join("sub/folder")).unwrap();
        fs::write(t.0.join("sub/attachments/a&b.png"), "fixture").unwrap();
        fs::write(
            t.0.join("sub/folder/note.md"),
            "[Map](../attachments/a&amp;b.png)",
        )
        .unwrap();
        delete_folder_in(&t.0, "sub/folder", refused_bin).unwrap();
        assert!(unused_images_in(&t.0, None, None).unwrap().is_empty());
    }
    #[test]
    fn recycling_skips_an_attachment_referenced_since_it_was_listed() {
        let t = Temp::new();
        let path = "attachments/new.png";
        fs::create_dir(t.0.join("attachments")).unwrap();
        fs::write(t.0.join(path), b"fixture").unwrap();
        let selected = unused_images_in(&t.0, None, None).unwrap();
        assert_eq!(selected, [path]);
        fs::write(t.0.join("note.md"), "Look at NEW.PNG.").unwrap();
        let id = stamp(&t.0).unwrap();
        send_images_in(&t.0, &selected, None, (&id, folder_choices()), |_| {
            panic!("image is in use")
        })
        .unwrap();
        assert!(exists(&t.0.join(path)));
    }
    #[test]
    fn recycling_ignores_paths_outside_attachment_folders() {
        let t = Temp::new();
        fs::create_dir(t.0.join("attachments")).unwrap();
        fs::write(t.0.join("other.png"), b"fixture").unwrap();
        let selected = ["other.png".into(), "attachments/../other.png".into()];
        let id = stamp(&t.0).unwrap();
        send_images_in(&t.0, &selected, None, (&id, folder_choices()), |_| {
            panic!("image is outside attachments")
        })
        .unwrap();
        assert!(exists(&t.0.join("other.png")));
    }
    #[test]
    fn an_image_sent_to_the_folder_trash_restores_to_its_attachment_folder() {
        let t = Temp::new();
        let path = "topic/Attachments/maps/chart.webp";
        let image = t.0.join(path);
        fs::create_dir_all(image.parent().unwrap()).unwrap();
        fs::write(&image, b"image bytes").unwrap();
        let id = stamp(&t.0).unwrap();
        send_images_in(
            &t.0,
            &[path.into()],
            None,
            (&id, folder_choices()),
            refused_bin,
        )
        .unwrap();
        assert!(!exists(&image));
        let [item] = &trash_items_in(&t.0).unwrap()[..] else {
            panic!("one image should be in the trash");
        };
        assert_eq!(restore_trashed_in(&t.0, &item.id, false), Ok(path.into()));
        assert_eq!(fs::read(image).unwrap(), b"image bytes");
    }
    #[test]
    fn a_note_the_recycle_bin_refuses_goes_to_the_trash_inside_the_folder() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "secret").unwrap();
        fs::write(t.0.join("b.md"), "b").unwrap();
        let removal = delete_note_bin(&t.0, "a.md", refused_bin).unwrap();
        assert!(!removal.undo);
        let id = removal.trash.unwrap();
        assert!(!exists(&t.0.join("a.md")));
        assert_eq!(
            fs::read_to_string(trash_of(&t.0).join(&id).join("a.md")).unwrap(),
            "secret"
        );
        let listed: Vec<_> = list(&t.0)
            .unwrap()
            .notes
            .into_iter()
            .map(|n| n.path)
            .collect();
        assert_eq!(listed, ["b.md"]);
    }
    #[test]
    fn the_trash_lists_each_items_path_kind_and_date_newest_first() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir_all(t.0.join("sub/folder")).unwrap();
        fs::write(t.0.join("sub/a.md"), "a").unwrap();
        fs::write(t.0.join("sub/folder/b.md"), "b").unwrap();
        let before = trash::now_ms();
        let note = trash_note(&t.0, "sub/a.md");
        let folder = delete_folder_in(&t.0, "sub/folder", refused_bin)
            .unwrap()
            .trash
            .unwrap();
        let after = trash::now_ms();
        let items = trash_items_in(&t.0).unwrap();
        let shape: Vec<_> = items
            .iter()
            .map(|i| (i.id.as_str(), i.path.as_deref(), i.folder))
            .collect();
        assert_eq!(
            shape,
            [
                (folder.as_str(), Some("sub/folder"), true),
                (note.as_str(), Some("sub/a.md"), false)
            ]
        );
        assert!(items.iter().all(|i| (before..=after).contains(&i.deleted)));
    }
    #[test]
    fn undo_brings_a_trashed_note_and_its_pinned_items_back_after_the_panel_hides() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body").unwrap();
        let list = "- [A](a.md)\n- [C](c.md)\n";
        fs::write(root.join(PINNED), list).unwrap();
        let id = trash_note(&root, "a.md");
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [C](c.md)\n"
        );
        forget_deleted();
        assert_eq!(restore_trashed_in(&root, &id, true), Ok("a.md".into()));
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "body");
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), list);
        assert!(!exists(&trash_of(&root).join(&id)));
        assert_eq!(
            restore_trashed_in(&root, &id, true),
            Err(Error::TrashItemMissing)
        );
    }
    #[test]
    fn an_entry_that_fails_to_empty_keeps_its_pinned_items_for_undo() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body").unwrap();
        let list = "- [A](a.md)\n";
        fs::write(root.join(PINNED), list).unwrap();
        let id = trash_note(&root, "a.md");
        // An open handle without delete sharing makes the removal fail.
        let open =
            std::os::windows::fs::OpenOptionsExt::share_mode(fs::OpenOptions::new().read(true), 0)
                .open(trash_of(&root).join(&id).join("a.md"))
                .unwrap();
        assert!(empty_trash_in(&root, std::slice::from_ref(&id)).is_err());
        drop(open);
        assert_eq!(restore_trashed_in(&root, &id, true), Ok("a.md".into()));
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), list);
    }
    #[test]
    fn undo_brings_a_trashed_folder_back_with_its_content_and_pins() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::create_dir_all(root.join("folder/attachments")).unwrap();
        fs::write(root.join("folder/a.md"), "a").unwrap();
        fs::write(root.join("folder/attachments/image.png"), "png").unwrap();
        let list = "- [A](folder/a.md)\n- [C](c.md)\n";
        fs::write(root.join(PINNED), list).unwrap();
        let id = delete_folder_in(&root, "folder", refused_bin)
            .unwrap()
            .trash
            .unwrap();
        assert!(!exists(&root.join("folder")));
        assert_eq!(restore_trashed_in(&root, &id, true), Ok("folder".into()));
        assert_eq!(fs::read_to_string(root.join("folder/a.md")).unwrap(), "a");
        assert!(exists(&root.join("folder/attachments/image.png")));
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), list);
    }
    #[test]
    fn restoring_recreates_the_folders_gone_from_above_the_item() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir_all(t.0.join("sub/deep")).unwrap();
        fs::write(t.0.join("sub/deep/a.md"), "a").unwrap();
        let id = trash_note(&t.0, "sub/deep/a.md");
        fs::remove_dir_all(t.0.join("sub")).unwrap();
        assert_eq!(
            restore_trashed_in(&t.0, &id, false),
            Ok("sub/deep/a.md".into())
        );
        assert_eq!(fs::read_to_string(t.0.join("sub/deep/a.md")).unwrap(), "a");
    }
    #[test]
    fn restoring_takes_a_free_name_rather_than_overwrite() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "old").unwrap();
        let note = trash_note(&t.0, "a.md");
        fs::write(t.0.join("a.md"), "new").unwrap();
        assert_eq!(
            restore_trashed_in(&t.0, &note, false),
            Ok("a (2).md".into())
        );
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "new");
        assert_eq!(fs::read_to_string(t.0.join("a (2).md")).unwrap(), "old");
        fs::create_dir(t.0.join("folder")).unwrap();
        fs::write(t.0.join("folder/a.md"), "old").unwrap();
        let folder = delete_folder_in(&t.0, "folder", refused_bin)
            .unwrap()
            .trash
            .unwrap();
        fs::create_dir(t.0.join("folder")).unwrap();
        assert_eq!(
            restore_trashed_in(&t.0, &folder, false),
            Ok("folder (2)".into())
        );
        assert_eq!(
            fs::read_to_string(t.0.join("folder (2)/a.md")).unwrap(),
            "old"
        );
    }
    #[test]
    fn emptying_removes_every_entry_and_never_follows_a_link() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, outside) = (t.0.join("notes"), t.0.join("outside"));
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("other.md"), "keep").unwrap();
        fs::create_dir_all(root.join("folder")).unwrap();
        fs::write(root.join("folder/a.md"), "a").unwrap();
        let id = delete_folder_in(&root, "folder", refused_bin)
            .unwrap()
            .trash
            .unwrap();
        let entry = trash_of(&root).join(&id).join("folder");
        assert!(mklink(&["/J"], &entry.join("link"), &outside));
        let ids: Vec<_> = trash_items_in(&root)
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids.len(), 1);
        assert_eq!(empty_trash_in(&root, &ids), Ok(()));
        assert!(!exists(&trash_of(&root)));
        assert_eq!(
            fs::read_to_string(outside.join("other.md")).unwrap(),
            "keep"
        );
    }
    #[test]
    fn a_trash_that_is_a_link_is_refused() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, outside) = (t.0.join("notes"), t.0.join("outside"));
        fs::create_dir_all(root.join(DERIVED)).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("other.md"), "keep").unwrap();
        assert!(mklink(&["/J"], &trash_of(&root), &outside));
        fs::write(root.join("a.md"), "a").unwrap();
        let deleted = delete_note_bin(&root, "a.md", refused_bin);
        assert!(
            matches!(deleted, Err(Error::DeleteFailed { .. })),
            "{deleted:?}"
        );
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "a");
        assert_eq!(trash_items_in(&root), Err(Error::OutsideFolder));
        assert!(empty_trash_in(&root, &["x".into()]).is_err());
        trash::purge(&trash_of(&root), u64::MAX);
        assert_eq!(
            fs::read_to_string(outside.join("other.md")).unwrap(),
            "keep"
        );
        assert!(
            fs::symlink_metadata(trash_of(&root))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
    #[test]
    fn purging_removes_only_entries_older_than_thirty_days() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "recent").unwrap();
        let recent = trash_note(&t.0, "a.md");
        // Deleted at 1 ms after the Unix epoch, by a computer whose clock ran late: it arrived here
        // just now, so it stays until it has also been here 30 days.
        let late = trash_of(&t.0).join("1-0-0-0");
        fs::create_dir_all(&late).unwrap();
        fs::write(late.join("late.md"), "late").unwrap();
        let old = trash_of(&t.0).join("1-1-0-0");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("old.md"), "old").unwrap();
        age(&old, trash::KEEP_MS + 60_000);
        fs::write(trash_of(&t.0).join("dropped here.md"), "not ours").unwrap();
        trash::purge(&trash_of(&t.0), trash::now_ms());
        assert!(!exists(&old));
        assert!(exists(&late.join("late.md")));
        assert!(exists(&trash_of(&t.0).join(&recent).join("a.md")));
        assert!(exists(&trash_of(&t.0).join("dropped here.md")));
    }
    /// Sets `dir`'s last change `ms` in the past.
    fn age(dir: &Path, ms: u64) {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS to open a folder.
        let handle = fs::OpenOptions::new()
            .access_mode(0x100)
            .custom_flags(0x0200_0000)
            .open(dir)
            .unwrap();
        let when = SystemTime::now() - std::time::Duration::from_millis(ms);
        handle.set_modified(when).unwrap();
    }
    /// Puts `content` in a hand-made trash entry of `root` at `path`, through a verbatim path so that
    /// names Windows would otherwise change, such as `con.md` or `folder.`, are made as written.
    fn plant(root: &Path, id: &str, path: &str, content: &str) {
        fs::create_dir_all(trash_of(root)).unwrap();
        let file = trash_of(&root.canonicalize().unwrap()).join(id).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    #[test]
    fn restoring_refuses_internal_unsafe_and_device_names_from_a_hand_made_entry() {
        let _serial = deleting();
        let t = Temp::new();
        for (n, path) in [
            (0, "_pinned.md"),
            (1, ".docdock/x.md"),
            (2, "image.png"),
            (3, "con.md"),
            (4, "nul.txt.md"),
        ] {
            let depth = path.matches('/').count();
            let id = format!("{n}-0-0-{depth}");
            plant(&t.0, &id, path, "planted");
            assert_eq!(
                restore_trashed_in(&t.0, &id, false),
                Err(Error::InvalidPath),
                "{path}"
            );
        }
        plant(&t.0, "5-0-0-0", "folder./a.md", "planted");
        assert_eq!(
            restore_trashed_in(&t.0, "5-0-0-0", false),
            Err(Error::InvalidPath)
        );
        assert!(!exists(&t.0.join(PINNED)));
        assert!(!exists(&t.0.join("image.png")));
        // Names Windows would change can only go through a verbatim path.
        fs::remove_dir_all(trash_of(&t.0.canonicalize().unwrap())).unwrap();
    }
    #[test]
    fn a_link_in_an_entry_is_neither_listed_as_an_item_nor_restored() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, outside) = (t.0.join("notes"), t.0.join("outside"));
        fs::create_dir_all(outside.join("inner")).unwrap();
        fs::write(outside.join("inner/secret.md"), "outside").unwrap();
        // A link in the chain of folders, then a link as the item itself.
        fs::create_dir_all(trash_of(&root).join("1-0-0-1")).unwrap();
        assert!(mklink(
            &["/J"],
            &trash_of(&root).join("1-0-0-1").join("sub"),
            &outside
        ));
        fs::create_dir_all(trash_of(&root).join("2-0-0-0")).unwrap();
        assert!(mklink(
            &["/J"],
            &trash_of(&root).join("2-0-0-0").join("item"),
            &outside
        ));
        let items = trash_items_in(&root).unwrap();
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|i| i.path.is_none()), "{items:?}");
        for id in ["1-0-0-1", "2-0-0-0"] {
            assert_eq!(
                restore_trashed_in(&root, id, false),
                Err(Error::InvalidPath)
            );
        }
        assert!(!exists(&root.join("sub")) && !exists(&root.join("item")));
        assert!(exists(&outside.join("inner/secret.md")));
    }
    #[test]
    fn shell_noise_beside_an_item_does_not_hide_it() {
        let _serial = deleting();
        let t = Temp::new();
        plant(&t.0, "1-0-0-1", "sub/a.md", "a");
        fs::write(trash_of(&t.0).join("1-0-0-1/desktop.ini"), "").unwrap();
        fs::write(trash_of(&t.0).join("1-0-0-1/sub/Thumbs.db"), "").unwrap();
        let items = trash_items_in(&t.0).unwrap();
        assert_eq!(items[0].path.as_deref(), Some("sub/a.md"));
        assert_eq!(
            restore_trashed_in(&t.0, "1-0-0-1", false),
            Ok("sub/a.md".into())
        );
        assert!(!exists(&trash_of(&t.0).join("1-0-0-1")));
    }
    #[test]
    fn two_items_in_one_entry_are_listed_as_unrecognized_and_emptied_only_when_listed() {
        let _serial = deleting();
        let t = Temp::new();
        plant(&t.0, "1-0-0-0", "a.md", "a");
        plant(&t.0, "1-0-0-0", "a (conflict).md", "b");
        let items = trash_items_in(&t.0).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, None);
        // Synced in after the list was shown: Empty leaves it.
        plant(&t.0, "2-0-0-0", "late.md", "late");
        assert_eq!(empty_trash_in(&t.0, &["1-0-0-0".into()]), Ok(()));
        assert!(!exists(&trash_of(&t.0).join("1-0-0-0")));
        assert!(exists(&trash_of(&t.0).join("2-0-0-0/late.md")));
    }
    #[test]
    fn restoring_keeps_an_existing_parent_whose_name_the_app_would_not_give() {
        let _serial = deleting();
        let t = Temp::new();
        let parent = format!(" {}", "p".repeat(120));
        fs::create_dir(t.0.join(&parent)).unwrap();
        fs::write(t.0.join(&parent).join("a.md"), "a").unwrap();
        let id = trash_note(&t.0, &format!("{parent}/a.md"));
        assert_eq!(
            restore_trashed_in(&t.0, &id, false),
            Ok(format!("{parent}/a.md"))
        );
        // A missing one is still created only under the rules.
        let id = trash_note(&t.0, &format!("{parent}/a.md"));
        fs::remove_dir_all(t.0.join(&parent)).unwrap();
        assert_eq!(
            restore_trashed_in(&t.0, &id, false),
            Err(Error::InvalidFolderName)
        );
    }
    #[test]
    fn folders_made_for_a_restore_stay_held_until_released() {
        let t = Temp::new();
        let root = t.0.canonicalize().unwrap();
        let held = ensure_folders(&root, Path::new("a/b")).unwrap();
        assert!(fs::rename(root.join("a/b"), root.join("moved")).is_err());
        drop(held);
        assert!(fs::rename(root.join("a/b"), root.join("moved")).is_ok());
    }
    #[test]
    fn restoring_does_not_take_a_name_a_recycle_bin_undo_reserves() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "trashed").unwrap();
        let id = trash_note(&t.0, "a.md");
        fs::write(t.0.join("a.md"), "recycled").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        assert_eq!(restore_trashed_in(&t.0, &id, false), Ok("a (2).md".into()));
        assert_eq!(undo_delete_in(&t.0, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "recycled");
    }
    #[test]
    fn a_numbered_name_near_the_length_limit_is_cut_to_fit() {
        let _serial = deleting();
        let t = Temp::new();
        let name = format!("{}.md", "n".repeat(250));
        fs::write(t.0.join(&name), "old").unwrap();
        let id = trash_note(&t.0, &name);
        fs::write(t.0.join(&name), "new").unwrap();
        let restored = restore_trashed_in(&t.0, &id, false).unwrap();
        assert!(
            restored.ends_with(" (2).md") && restored.len() <= 255,
            "{restored}"
        );
        assert_eq!(fs::read_to_string(t.0.join(&restored)).unwrap(), "old");
    }
    /// A notes folder in `t`, with its marker, and `files` in it, each with the folders above it; the
    /// Recycle Bin of `to_bin` stays outside, so what lands there is no note of the folder.
    fn folder_with(t: &Temp, files: &[(&str, &[u8])]) -> PathBuf {
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        stamp(&root).unwrap();
        for (path, content) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        root
    }
    /// A notes folder where `a.md` uses the one image `attachments/map.png`.
    fn note_with_image(t: &Temp) -> PathBuf {
        folder_with(
            t,
            &[
                ("a.md", b"![](attachments/map.png)"),
                ("attachments/map.png", b"map"),
            ],
        )
    }
    fn delete_to(root: &Path, bin: &Path, path: &str) -> Removal {
        delete_note_bin(root, path, |file| to_bin(file, bin)).unwrap()
    }
    /// The UI saved what the panel left open and asks for the images pending, which go through
    /// `recycle`.
    fn send(root: &Path, session: u64, recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>) {
        send_pending_in(root, ended_pending(session), folder_choices(), recycle);
    }
    /// The panel hides, then the UI asks for the images pending.
    fn hide(root: &Path, recycle: impl Fn(&Path) -> io::Result<Option<PathBuf>>) {
        let session = forget_deleted();
        send(root, session, recycle);
    }
    fn nothing_moves(_: &Path) -> io::Result<Option<PathBuf>> {
        panic!("nothing should move")
    }
    /// Deletes `a.md` to the trash and hides the panel, so its image joins its entry, whose id it
    /// answers.
    fn trash_with_image(root: &Path) -> String {
        let id = trash_note(root, "a.md");
        hide(root, refused_bin);
        id
    }
    /// `root` with a floating window saved for `path`.
    fn floating_on(root: &Path, path: &str) {
        let file = serde_json::json!({ "version": 1, "entries": [{ "path": path }] });
        let dir = root.join(DERIVED);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FLOATING_FILE), serde_json::to_vec(&file).unwrap()).unwrap();
    }
    // Catches Unused images offering to send away the image a floating window shows.
    #[test]
    fn an_image_a_floating_window_shows_is_in_use() {
        let t = Temp::new();
        let root = folder_with(&t, &[("attachments/map.png", b"map")]);
        assert_eq!(
            unused_images_in(&root, None, None).unwrap(),
            ["attachments/map.png"]
        );
        floating_on(&root, "Attachments/MAP.png");
        assert!(unused_images_in(&root, None, None).unwrap().is_empty());
        floating_on(&root, "attachments//map.png");
        assert!(unused_images_in(&root, None, None).unwrap().is_empty());
    }
    // Catches deleting a note sending the image a floating window shows after it.
    #[test]
    fn a_deleted_note_leaves_an_image_a_floating_window_shows() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        floating_on(&root, "attachments/map.png");
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 0);
        hide(&root, nothing_moves);
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
    }
    fn floating_entry(path: &str) -> crate::floats::Entry {
        crate::floats::Entry {
            id: new_folder_id(),
            kind: crate::floats::Kind::Image,
            path: path.into(),
            x: 0,
            y: 0,
            width: 200,
            height: 100,
            opacity: 1.0,
            text_scale: None,
            section: None,
            section_folds: None,
            collapsed: false,
        }
    }
    /// A chosen notes folder holding `attachments/a.png`, its settings and its identity.
    fn floating_folder_in(t: &Temp) -> (PathBuf, PathBuf, FolderIdentity) {
        let root = t.0.join("notes");
        fs::create_dir_all(root.join("attachments")).unwrap();
        fs::write(root.join("attachments/a.png"), b"a").unwrap();
        let settings = chosen(t, &root, serde_json::json!({}));
        let (identity, _) = read_floating_at(&settings).unwrap();
        (root, settings, identity)
    }
    /// `floating_folder_in` with the note `a.md` holding `text`, and that text's version.
    fn floating_note_folder(t: &Temp, text: &str) -> (PathBuf, PathBuf, FolderIdentity, String) {
        let (root, settings, identity) = floating_folder_in(t);
        fs::write(root.join("a.md"), text).unwrap();
        (root, settings, identity, version(text.as_bytes()))
    }
    /// A post-it editing `path` saves `content` over `base`.
    fn post_it_save(
        settings: &Path,
        identity: &FolderIdentity,
        path: &str,
        (content, base): (&str, &str),
        recreate: bool,
    ) -> Result<Saved, Error> {
        floating_save_at(settings, identity, content, base, recreate, || {
            Ok(path.to_owned())
        })
    }
    #[test]
    fn a_post_it_saves_its_note() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        let saved = post_it_save(&settings, &identity, "a.md", ("after", &base), false);
        assert_eq!(
            saved,
            Ok(Saved::Saved {
                version: version(b"after")
            })
        );
        assert_eq!(fs::read(root.join("a.md")).unwrap(), b"after");
    }
    #[test]
    fn a_post_it_task_uses_the_byte_offset_after_multibyte_text() {
        let t = Temp::new();
        let text = "Café\r\n- [ ] task\n- [X] next";
        let (root, settings, identity, base) = floating_note_folder(&t, text);
        let offset = "Café\r\n- ".len();
        let saved = floating_save_task_at(&settings, &identity, "a.md", &base, offset, || {
            Ok("a.md".into())
        });
        let changed = "Café\r\n- [x] task\n- [X] next";
        assert_eq!(
            saved,
            Ok(Saved::Saved {
                version: version(changed.as_bytes())
            })
        );
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), changed);
    }
    #[test]
    fn a_post_it_task_rejects_an_offset_inside_a_multibyte_character() {
        let t = Temp::new();
        let text = "é\n- [ ] task";
        let (root, settings, identity, base) = floating_note_folder(&t, text);
        let saved =
            floating_save_task_at(&settings, &identity, "a.md", &base, 1, || Ok("a.md".into()));
        assert!(matches!(saved, Err(Error::Unexpected { .. })));
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), text);
    }
    #[test]
    fn a_post_it_task_rejects_an_offset_without_a_task_marker() {
        let t = Temp::new();
        let text = "- [n] task";
        let (root, settings, identity, base) = floating_note_folder(&t, text);
        let saved =
            floating_save_task_at(&settings, &identity, "a.md", &base, 2, || Ok("a.md".into()));
        assert!(matches!(saved, Err(Error::Unexpected { .. })));
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), text);
    }
    #[test]
    fn a_post_it_task_conflicts_after_the_note_version_changes() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "- [ ] task");
        let external = "- [ ] task edited elsewhere";
        fs::write(root.join("a.md"), external).unwrap();
        let saved =
            floating_save_task_at(&settings, &identity, "a.md", &base, 2, || Ok("a.md".into()));
        assert_eq!(saved, Ok(Saved::Conflict));
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), external);
    }
    // Catches a post-it's late save landing in a folder chosen meanwhile, or in another
    // folder that took the path, as a vault trusted anew.
    #[test]
    fn a_post_it_saves_only_into_the_folder_it_opened_on() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        let other = t.0.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("a.md"), "before").unwrap();
        choose_in(&settings, other.clone()).unwrap();
        let save = || post_it_save(&settings, &identity, "a.md", ("late", &base), true);
        assert_eq!(save(), Err(Error::FolderChanged));
        assert_eq!(fs::read(other.join("a.md")).unwrap(), b"before");
        choose_in(&settings, root.clone()).unwrap();
        fs::write(root.join(DERIVED).join(MARKER), new_folder_id()).unwrap();
        trust_in(&settings, Which::Active).unwrap();
        assert_eq!(save(), Err(Error::FolderChanged));
        assert_eq!(fs::read(root.join("a.md")).unwrap(), b"before");
    }
    #[test]
    fn a_post_it_pastes_an_image_beside_the_note_it_edits() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub/b.md"), "").unwrap();
        let link = floating_paste_image_at(&settings, &identity, b"GIF89a", || {
            Ok(("sub/b.md".into(), ()))
        })
        .unwrap();
        assert_eq!(fs::read(root.join("sub").join(&link)).unwrap(), b"GIF89a");
    }
    // Catches the edit's guard being let go before the image lands, which would let the edit end,
    // the window close or the note move between the check and the write.
    #[test]
    fn a_post_it_paste_holds_the_edit_until_the_image_is_written() {
        struct Held<'a>(PathBuf, &'a std::cell::Cell<bool>);
        impl Drop for Held<'_> {
            fn drop(&mut self) {
                let gifs = fs::read_dir(&self.0).into_iter().flatten().flatten();
                let written = gifs
                    .into_iter()
                    .any(|entry| entry.path().extension().is_some_and(|ext| ext == "gif"));
                self.1.set(written);
            }
        }
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        fs::write(root.join("a.md"), "").unwrap();
        let written_while_held = std::cell::Cell::new(false);
        floating_paste_image_at(&settings, &identity, b"GIF89a", || {
            Ok((
                "a.md".into(),
                Held(root.join("attachments"), &written_while_held),
            ))
        })
        .unwrap();
        assert!(written_while_held.get());
    }
    // Catches a post-it's late paste landing in a folder chosen meanwhile.
    #[test]
    fn a_post_it_pastes_only_into_the_folder_it_opened_on() {
        let t = Temp::new();
        let (_, settings, identity) = floating_folder_in(&t);
        let other = t.0.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("a.md"), "").unwrap();
        choose_in(&settings, other.clone()).unwrap();
        let pasted =
            floating_paste_image_at(&settings, &identity, b"GIF89a", || Ok(("a.md".into(), ())));
        assert_eq!(pasted, Err(Error::FolderChanged));
        assert!(!other.join("attachments").exists());
    }
    // Catches a post-it overwriting what another app wrote since it read the note.
    #[test]
    fn a_post_it_save_over_a_stale_version_conflicts() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        fs::write(root.join("a.md"), "external").unwrap();
        let saved = post_it_save(&settings, &identity, "a.md", ("mine", &base), false);
        assert_eq!(saved, Ok(Saved::Conflict));
        assert_eq!(fs::read(root.join("a.md")).unwrap(), b"external");
    }
    // Catches a post-it bringing back a note deleted or renamed elsewhere unless asked to.
    #[test]
    fn a_post_it_recreates_a_missing_note_only_when_asked() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        fs::remove_file(root.join("a.md")).unwrap();
        let save = |recreate| post_it_save(&settings, &identity, "a.md", ("mine", &base), recreate);
        assert_eq!(save(false), Ok(Saved::Conflict));
        assert!(!exists(&root.join("a.md")));
        assert!(matches!(save(true), Ok(Saved::Saved { .. })));
        assert_eq!(fs::read(root.join("a.md")).unwrap(), b"mine");
    }
    // Catches a save going ahead for a post-it that stopped editing or closed while it waited.
    #[test]
    fn a_post_it_save_the_registry_refuses_writes_nothing() {
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        let saved = floating_save_at(&settings, &identity, "mine", &base, true, || {
            Err(Error::unexpected("post-it not editing"))
        });
        assert!(saved.is_err());
        assert_eq!(fs::read(root.join("a.md")).unwrap(), b"before");
    }
    // Catches a post-it's save recreating a note whose delete Undo can still reverse.
    #[test]
    fn a_post_it_never_saves_over_a_pending_delete() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, settings, identity, base) = floating_note_folder(&t, "before");
        delete_to(&root, &t.0.join("bin"), "a.md");
        let saved = post_it_save(&settings, &identity, "a.md", ("mine", &base), true);
        assert_eq!(saved, Ok(Saved::Conflict));
        assert!(!exists(&root.join("a.md")));
    }
    // Catches a post-it's registered path reaching outside the notes folder or DocDock's state.
    #[test]
    fn a_post_it_saves_nothing_outside_the_notes() {
        let t = Temp::new();
        let (root, settings, identity, _) = floating_note_folder(&t, "before");
        fs::write(t.0.join("x.md"), "outside").unwrap();
        fs::write(root.join(DERIVED).join("x.md"), "state").unwrap();
        let outside = version(b"outside");
        let state = version(b"state");
        let derived = format!("{DERIVED}/x.md");
        for (path, base) in [("../x.md", &outside), (derived.as_str(), &state)] {
            let saved = post_it_save(&settings, &identity, path, ("mine", base), true);
            assert!(saved.is_err(), "{path}");
        }
        assert_eq!(fs::read(t.0.join("x.md")).unwrap(), b"outside");
        assert_eq!(fs::read(root.join(DERIVED).join("x.md")).unwrap(), b"state");
    }
    #[test]
    fn floating_windows_are_saved_in_the_notes_folder() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let entry = floating_entry("attachments/a.png");
        add_floating_at(&settings, &identity, entry.clone(), || Ok(())).unwrap();
        let (_, store) = read_floating_at(&settings).unwrap();
        assert_eq!(store.unwrap().entries().collect::<Vec<_>>(), [&entry]);
        assert!(exists(&root.join(DERIVED).join(FLOATING_FILE)));
    }
    // Catches a locked vault's mount point, or a folder that went missing, receiving image paths
    // in plaintext, or being created.
    #[test]
    fn floating_windows_are_never_saved_while_the_folder_is_away() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let away = t.0.join("away");
        fs::rename(&root, &away).unwrap();
        let add = |store: &mut crate::floats::Store| {
            store.add(floating_entry("a.png"));
            Ok(())
        };
        assert_eq!(
            update_floating_at(&settings, &identity, add),
            Err(Error::FolderMissing)
        );
        assert_eq!(
            read_floating_at(&settings).err(),
            Some(Error::FolderMissing)
        );
        assert!(!exists(&root));
        fs::rename(&away, &root).unwrap();
        // Another folder at the path, such as the one a locked vault's mount point shows.
        fs::write(root.join(DERIVED).join(MARKER), new_folder_id()).unwrap();
        assert_eq!(
            update_floating_at(&settings, &identity, add),
            Err(Error::FolderUnrecognized)
        );
        assert!(!exists(&root.join(DERIVED).join(FLOATING_FILE)));
    }
    // Regression: a save or opening started on one folder wrote into the floating windows of the
    // folder chosen meanwhile, or of a vault trusted anew at the same path.
    #[test]
    fn floating_windows_are_never_saved_into_another_folder() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let other = t.0.join("other");
        fs::create_dir_all(other.join("attachments")).unwrap();
        fs::write(other.join("attachments/a.png"), b"a").unwrap();
        choose_in(&settings, other.clone()).unwrap();
        let add = |store: &mut crate::floats::Store| {
            store.add(floating_entry("a.png"));
            Ok(())
        };
        assert_eq!(
            update_floating_at(&settings, &identity, add),
            Err(Error::FolderChanged)
        );
        let entry = floating_entry("attachments/a.png");
        assert_eq!(
            add_floating_at(&settings, &identity, entry.clone(), || Ok(())),
            Err(Error::FolderChanged)
        );
        assert!(!exists(&other.join(DERIVED).join(FLOATING_FILE)));

        choose_in(&settings, root.clone()).unwrap();
        fs::write(root.join(DERIVED).join(MARKER), new_folder_id()).unwrap();
        trust_in(&settings, Which::Active).unwrap();
        assert_eq!(
            add_floating_at(&settings, &identity, entry, || Ok(())),
            Err(Error::FolderChanged)
        );
        assert!(!exists(&root.join(DERIVED).join(FLOATING_FILE)));
    }
    // Catches a window saved for an image sent away while it opened, or this build overwriting
    // the floating windows a newer one saved.
    #[test]
    fn a_floating_window_is_saved_only_for_an_image_still_there() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let gone = floating_entry("attachments/gone.png");
        assert!(add_floating_at(&settings, &identity, gone, || Ok(())).is_err());
        let file = root.join(DERIVED).join(FLOATING_FILE);
        assert!(!exists(&file));
        fs::write(&file, br#"{"version":2,"entries":[]}"#).unwrap();
        assert_eq!(read_floating_at(&settings), Ok((identity.clone(), None)));
        let entry = floating_entry("attachments/a.png");
        assert_eq!(
            add_floating_at(&settings, &identity, entry, || Ok(())),
            Err(Error::FloatingVersion)
        );
        assert_eq!(fs::read(&file).unwrap(), br#"{"version":2,"entries":[]}"#);
    }
    // Catches sending unused images away, which holds `SAVING`, racing a floating window saved
    // for one of them.
    #[test]
    fn saving_a_floating_window_waits_for_the_attachment_cleanup() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let file = root.join(DERIVED).join(FLOATING_FILE);
        let saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let entry = floating_entry("attachments/a.png");
        let adding = thread::spawn(move || add_floating_at(&settings, &identity, entry, || Ok(())));
        thread::sleep(Duration::from_millis(100));
        assert!(!exists(&file));
        drop(saving);
        assert_eq!(adding.join().unwrap(), Ok(()));
        assert!(exists(&file));
    }
    // Catches `note-asset` answering a floating window from another folder than the one it
    // opened on, or after it closed or its folder left.
    #[test]
    fn note_images_answer_a_floating_window_only_from_its_own_folder() {
        let t = Temp::new();
        let (root, settings, identity) = floating_folder_in(&t);
        let other = t.0.join("other");
        fs::create_dir_all(other.join("attachments")).unwrap();
        fs::write(other.join("attachments/a.png"), b"b").unwrap();
        choose_in(&settings, other.clone()).unwrap();
        let (elsewhere, _) = read_floating_at(&settings).unwrap();
        let label = crate::floating::register_for_tests(&identity);
        let status = |root: &Path, identity: &FolderIdentity| {
            assets::asset_response_for(
                &label,
                || Some((root.canonicalize().unwrap(), Some(identity.clone()), ())),
                crate::floating::folder_of,
                false,
                &Request::get("/attachments/a.png").body(Vec::new()).unwrap(),
            )
            .status()
        };
        assert_eq!(status(&root, &identity), StatusCode::OK);
        assert_eq!(status(&other, &elsewhere), StatusCode::FORBIDDEN);
        crate::floating::take_for_tests(&label);
        assert_eq!(status(&root, &identity), StatusCode::FORBIDDEN);
    }
    // Catches a floating window kept for an image that is gone, or dropped for one still there.
    #[test]
    fn only_a_missing_image_is_gone() {
        let t = Temp::new();
        let root = folder_with(&t, &[("attachments/a.png", b"a"), ("a.md", b"a")]);
        let present = |path| present_in(&root, path, is_image);
        assert_eq!(present("attachments/a.png"), Ok(true));
        assert_eq!(present("attachments/b.png"), Ok(false));
        assert_eq!(present("gone/b.png"), Ok(false));
        assert_eq!(present("a.md"), Ok(false));
        assert_eq!(present("../a.png"), Ok(false));
    }
    // Catches a post-it reading an image, a file outside the folder or DocDock's own state as a
    // note, or failing instead of telling its note is gone.
    #[test]
    fn a_post_it_reads_only_its_note() {
        let t = Temp::new();
        let root = folder_with(&t, &[("attachments/a.png", b"a"), ("Inbox/a.md", b"# A")])
            .canonicalize()
            .unwrap();
        let text = |path| floating_note_in(&root, path).map(|note| note.map(|note| note.text));
        assert_eq!(text("Inbox/a.md"), Ok(Some("# A".into())));
        assert_eq!(text("Inbox/b.md"), Ok(None));
        assert_eq!(text("attachments/a.png"), Ok(None));
        assert_eq!(text("../a.md"), Ok(None));
        fs::create_dir_all(root.join(DERIVED)).unwrap();
        fs::write(root.join(DERIVED).join("x.md"), b"x").unwrap();
        let derived = format!("{DERIVED}/x.md");
        assert!(!matches!(floating_note_in(&root, &derived), Ok(Some(_))));
    }
    #[test]
    fn the_images_only_a_deleted_note_used_go_when_the_panel_hides() {
        let _serial = deleting();
        let t = Temp::new();
        let root = folder_with(
            &t,
            &[
                (
                    "a.md",
                    b"![](attachments/only.png) ![](attachments/shared.png) ![](other/loose.png)",
                ),
                ("b.md", b"Also see SHARED.png."),
                ("attachments/only.png", b"only"),
                ("attachments/shared.png", b"shared"),
                ("other/loose.png", b"loose"),
            ],
        );
        let bin = t.0.join("bin");
        assert_eq!(delete_to(&root, &bin, "a.md").images, 1);
        assert!(exists(&root.join("attachments/only.png")));
        hide(&root, |file| to_bin(file, &bin));
        assert!(!exists(&root.join("attachments/only.png")));
        assert_eq!(fs::read(bin.join("only.png")).unwrap(), b"only");
        assert!(exists(&root.join("attachments/shared.png")));
        assert!(exists(&root.join("other/loose.png")));
    }
    #[test]
    fn a_pdf_stays_when_its_only_note_is_deleted() {
        let _serial = deleting();
        let t = Temp::new();
        let root = folder_with(
            &t,
            &[
                ("a.md", b"![](attachments/manual.pdf)"),
                ("attachments/manual.pdf", b"pdf"),
            ],
        );
        let bin = t.0.join("bin");
        assert_eq!(delete_to(&root, &bin, "a.md").images, 0);
        hide(&root, |file| to_bin(file, &bin));
        assert_eq!(
            fs::read(root.join("attachments/manual.pdf")).unwrap(),
            b"pdf"
        );
    }
    #[test]
    fn undo_before_the_panel_hides_moves_no_image() {
        let _serial = deleting();
        for to_trash in [false, true] {
            let t = Temp::new();
            let root = note_with_image(&t);
            if to_trash {
                let id = trash_note(&root, "a.md");
                assert_eq!(restore_trashed_in(&root, &id, true), Ok("a.md".into()));
            } else {
                assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 1);
                assert_eq!(undo_delete_in(&root, "a.md"), Ok(()));
            }
            hide(&root, nothing_moves);
            assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
        }
    }
    #[test]
    fn an_image_another_note_uses_when_the_panel_hides_stays() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 1);
        fs::write(root.join("b.md"), "![](attachments/map.png)").unwrap();
        hide(&root, nothing_moves);
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
    }
    #[test]
    fn an_image_a_note_in_the_trash_references_stays() {
        let _serial = deleting();
        let t = Temp::new();
        let link = b"![](attachments/map.png)" as &[u8];
        let root = folder_with(
            &t,
            &[
                ("a.md", link),
                ("old.md", link),
                ("attachments/map.png", b"map"),
            ],
        );
        trash_note(&root, "old.md");
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 0);
        hide(&root, nothing_moves);
        assert!(exists(&root.join("attachments/map.png")));
    }
    #[test]
    fn a_note_that_cannot_be_read_keeps_the_images() {
        let _serial = deleting();
        let t = Temp::new();
        let root = folder_with(
            &t,
            &[
                ("a.md", b"![](attachments/map.png)"),
                ("b.md", b"\xff not UTF-8"),
                ("attachments/map.png", b"map"),
            ],
        );
        let removal = delete_to(&root, &t.0.join("bin"), "a.md");
        assert_eq!((removal.undo, removal.images), (true, 0));
        hide(&root, nothing_moves);
        assert!(exists(&root.join("attachments/map.png")));
    }
    #[test]
    fn the_folder_going_away_keeps_the_pending_images() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 1);
        forget_unavailable();
        hide(&root, nothing_moves);
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
    }
    #[test]
    fn a_note_in_the_trash_takes_its_images_into_its_entry_and_brings_them_back() {
        let _serial = deleting();
        let t = Temp::new();
        let root = folder_with(
            &t,
            &[
                ("sub/a.md", b"![](attachments/map.png)"),
                ("sub/attachments/map.png", b"map"),
            ],
        );
        let removal = delete_note_bin(&root, "sub/a.md", refused_bin).unwrap();
        assert_eq!(removal.images, 1);
        let id = removal.trash.unwrap();
        hide(&root, refused_bin);
        assert!(!exists(&root.join("sub/attachments/map.png")));
        let image = trash_of(&root)
            .join(&id)
            .join(".images/sub/attachments/map.png");
        assert_eq!(fs::read(image).unwrap(), b"map");
        let items = trash_items_in(&root).unwrap();
        let shape: Vec<_> = items
            .iter()
            .map(|i| (i.id.as_str(), i.path.as_deref()))
            .collect();
        assert_eq!(shape, [(id.as_str(), Some("sub/a.md"))]);
        assert_eq!(restore_trashed_in(&root, &id, false), Ok("sub/a.md".into()));
        assert!(exists(&root.join("sub/a.md")));
        assert_eq!(
            fs::read(root.join("sub/attachments/map.png")).unwrap(),
            b"map"
        );
        assert!(!exists(&trash_of(&root).join(&id)));
    }
    #[test]
    fn an_image_whose_name_is_taken_stays_in_its_entry_which_lists_and_restores_it() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let id = trash_with_image(&root);
        fs::write(root.join("attachments/map.png"), "other").unwrap();
        assert_eq!(
            restore_trashed_in(&root, &id, false),
            Err(Error::ImagesLeftInTrash {
                path: "a.md".into(),
                images: "attachments/map.png".into(),
                count: 1,
            })
        );
        assert!(exists(&root.join("a.md")));
        assert_eq!(
            fs::read(root.join("attachments/map.png")).unwrap(),
            b"other"
        );
        assert!(!exists(&root.join("attachments/map (2).png")));
        let [item] = &trash_items_in(&root).unwrap()[..] else {
            panic!("the image should stay as one item");
        };
        assert_eq!(item.path.as_deref(), Some("attachments/map.png"));
        fs::remove_file(root.join("attachments/map.png")).unwrap();
        assert_eq!(
            restore_trashed_in(&root, &item.id, false),
            Ok("attachments/map.png".into())
        );
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
        assert!(trash_items_in(&root).unwrap().is_empty());
    }
    #[test]
    fn restoring_never_looks_through_a_link_that_took_an_images_folder() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let id = trash_with_image(&root);
        fs::remove_dir(root.join("attachments")).unwrap();
        fs::create_dir(t.0.join("outside")).unwrap();
        assert!(mklink(
            &["/J"],
            &root.join("attachments"),
            &t.0.join("outside")
        ));
        assert_eq!(
            restore_trashed_in(&root, &id, false),
            Err(Error::ImagesLeftInTrash {
                path: "a.md".into(),
                images: "attachments/map.png".into(),
                count: 1,
            })
        );
        assert_eq!(fs::read_dir(t.0.join("outside")).unwrap().count(), 0);
    }
    #[test]
    fn images_wait_for_the_panel_session_of_their_delete_to_end() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let bin = t.0.join("bin");
        let earlier = deleted().session.wrapping_sub(1);
        assert_eq!(delete_to(&root, &bin, "a.md").images, 1);
        // A late request for a session that ended before this delete.
        send(&root, earlier, nothing_moves);
        assert!(exists(&root.join("attachments/map.png")));
        hide(&root, |file| to_bin(file, &bin));
        assert!(!exists(&root.join("attachments/map.png")));
    }
    #[test]
    fn a_late_request_leaves_the_images_of_a_later_session() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let first = forget_deleted();
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 1);
        // The second hide ended; the first hide's request arrives only now.
        let _ = forget_deleted();
        send(&root, first, nothing_moves);
        assert!(exists(&root.join("attachments/map.png")));
    }
    #[test]
    fn a_send_that_started_before_a_folder_was_chosen_moves_nothing() {
        let t = Temp::new();
        let id = stamp(&t.0).unwrap();
        fs::create_dir(t.0.join("attachments")).unwrap();
        fs::write(t.0.join("attachments/map.png"), b"map").unwrap();
        // A count from before a choice; changing the real one would race the other tests.
        let before = folder_choices().wrapping_sub(1);
        let paths = ["attachments/map.png".to_owned()];
        assert_eq!(
            send_images_in(&t.0, &paths, None, (&id, before), nothing_moves),
            Err(Error::ImagesFolderChanged)
        );
        assert!(exists(&t.0.join("attachments/map.png")));
    }
    #[test]
    fn a_folder_whose_marker_changed_keeps_the_pending_images() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        assert_eq!(delete_to(&root, &t.0.join("bin"), "a.md").images, 1);
        fs::write(root.join(DERIVED).join(MARKER), new_folder_id()).unwrap();
        hide(&root, nothing_moves);
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
    }
    #[test]
    fn an_image_its_notes_entry_cannot_take_stays_in_place() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let id = trash_note(&root, "a.md");
        // A file where the entry's `.images` folder would go.
        fs::write(trash_of(&root).join(&id).join(".images"), "").unwrap();
        hide(&root, nothing_moves);
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
        assert_eq!(trash_items_in(&root).unwrap().len(), 1);
    }
    #[test]
    fn a_stray_file_among_an_entrys_images_never_holds_back_the_rest() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let id = trash_with_image(&root);
        let images = trash_of(&root).join(&id).join(".images/attachments");
        fs::write(images.join("map.png.tmp"), "partial").unwrap();
        assert_eq!(
            restore_trashed_in(&root, &id, false),
            Err(Error::ImagesLeftInTrash {
                path: "a.md".into(),
                images: "attachments/map.png.tmp".into(),
                count: 1,
            })
        );
        assert!(exists(&root.join("a.md")));
        assert_eq!(fs::read(root.join("attachments/map.png")).unwrap(), b"map");
    }
    #[test]
    fn images_left_by_a_partial_restore_start_their_30_days_again() {
        let _serial = deleting();
        let t = Temp::new();
        let root = note_with_image(&t);
        let id = trash_with_image(&root);
        let before = trash::now_ms();
        fs::write(root.join("attachments/map.png"), "other").unwrap();
        assert!(restore_trashed_in(&root, &id, false).is_err());
        let [item] = &trash_items_in(&root).unwrap()[..] else {
            panic!("the image should stay as one item");
        };
        assert_ne!(item.id, id);
        assert!(item.deleted >= before);
    }
    #[test]
    fn an_entry_from_before_images_still_lists_and_restores_its_one_item() {
        let _serial = deleting();
        let t = Temp::new();
        plant(&t.0, "1-0-0-1", "sub/a.md", "a");
        let items = trash_items_in(&t.0).unwrap();
        let shape: Vec<_> = items
            .iter()
            .map(|i| (i.id.as_str(), i.path.as_deref()))
            .collect();
        assert_eq!(shape, [("1-0-0-1", Some("sub/a.md"))]);
        assert_eq!(
            restore_trashed_in(&t.0, "1-0-0-1", false),
            Ok("sub/a.md".into())
        );
        assert_eq!(fs::read_to_string(t.0.join("sub/a.md")).unwrap(), "a");
    }
    #[test]
    fn a_too_large_note_goes_to_the_trash_but_not_to_the_recycle_bin() {
        let _serial = deleting();
        let t = Temp::new();
        let big = vec![b'a'; MAX_NOTE_BYTES as usize + 1];
        fs::write(t.0.join("big.md"), &big).unwrap();
        let refused = delete_note_in(&t.0, "big.md", |_| unreachable!(), |_| Ok(true));
        assert!(
            matches!(refused, Err(Error::TooLarge { .. })),
            "{refused:?}"
        );
        let removal = delete_note_in(&t.0, "big.md", refused_bin, |_| Ok(false)).unwrap();
        assert!(removal.trash.is_some());
        assert!(!exists(&t.0.join("big.md")));
    }
    #[test]
    fn a_vault_locking_forgets_the_pinned_items_kept_for_undo() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "a").unwrap();
        fs::write(root.join(PINNED), "- [A](a.md)\n").unwrap();
        let id = trash_note(&root, "a.md");
        forget_unavailable();
        assert!(deleted().trashed.is_empty());
        // The item still comes back; only its pinned items do not.
        assert_eq!(restore_trashed_in(&root, &id, true), Ok("a.md".into()));
        assert!(
            !fs::read_to_string(root.join(PINNED))
                .unwrap()
                .contains("a.md")
        );
    }
    #[test]
    fn a_folder_in_the_recycle_bin_offers_no_undo() {
        let t = Temp::new();
        fs::create_dir(t.0.join("folder")).unwrap();
        fs::write(t.0.join("folder/a.md"), "a").unwrap();
        let bin = t.0.join("bin");
        assert_eq!(
            delete_folder_in(&t.0, "folder", |p| to_bin(p, &bin)),
            Ok(Removal::default())
        );
        assert!(exists(&bin.join("folder/a.md")));
    }
    #[test]
    fn renaming_only_the_case_keeps_the_same_file() {
        let t = Temp::new();
        fs::write(t.0.join("note.md"), "text").unwrap();
        assert_eq!(rename(&t.0, "note.md", "Note.md"), Ok(()));
        let paths: Vec<_> = list(&t.0)
            .unwrap()
            .notes
            .into_iter()
            .map(|n| n.path)
            .collect();
        assert_eq!(paths, ["Note.md"]);
    }
    #[test]
    fn renaming_stays_in_the_note_folder_and_away_from_the_pinned_list() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("a.md"), "a").unwrap();
        for to in ["sub/a.md", "../a.md", "_PINNED.md", "a.txt"] {
            assert_eq!(rename(&t.0, "a.md", to), Err(Error::InvalidPath), "{to}");
        }
        assert!(exists(&t.0.join("a.md")));
    }
    fn moving(root: &Path, from: &str, to: &str) -> Result<(), Error> {
        let base = version(&fs::read(root.join(from)).unwrap());
        move_note_in(root, from, to, &base, None).map(|_| ())
    }
    #[test]
    fn moving_never_takes_a_name_in_the_target_folder() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("a.md"), "a").unwrap();
        fs::write(t.0.join("sub/A.md"), "b").unwrap();
        assert_eq!(moving(&t.0, "a.md", "sub/a.md"), Err(Error::RenameConflict));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "a");
        assert_eq!(fs::read_to_string(t.0.join("sub/A.md")).unwrap(), "b");
    }
    /// Moves the note `a/n.md`, holding `body`, to `x/n.md` and answers the identity for its Undo.
    fn moved_note(root: &Path) -> String {
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir(root.join("x")).unwrap();
        fs::write(root.join("a/n.md"), "body").unwrap();
        let base = version(b"body");
        move_note_in(root, "a/n.md", "x/n.md", &base, None)
            .unwrap()
            .unwrap()
    }
    #[test]
    fn moving_back_as_undo_creates_again_the_folder_the_note_left() {
        let _serial = deleting();
        let t = Temp::new();
        let moved = moved_note(&t.0);
        fs::remove_dir(t.0.join("a")).unwrap();
        let base = version(b"body");
        let undone = move_note_in(&t.0, "x/n.md", "a/n.md", &base, Some(&moved));
        assert!(undone.is_ok());
        assert_eq!(fs::read_to_string(t.0.join("a/n.md")).unwrap(), "body");
    }
    #[test]
    fn undo_never_takes_back_another_note_that_took_the_path_with_the_same_text() {
        let _serial = deleting();
        let t = Temp::new();
        let moved = moved_note(&t.0);
        fs::rename(t.0.join("x/n.md"), t.0.join("x/away.md")).unwrap();
        fs::write(t.0.join("x/n.md"), "body").unwrap();
        let base = version(b"body");
        let undone = move_note_in(&t.0, "x/n.md", "a/n.md", &base, Some(&moved));
        assert_eq!(undone, Err(Error::MovedSince));
        assert!(exists(&t.0.join("x/n.md")));
        assert!(!exists(&t.0.join("a/n.md")));
    }
    #[test]
    fn undo_takes_back_a_note_the_app_saved_since_its_move() {
        let _serial = deleting();
        let t = Temp::new();
        let moved = moved_note(&t.0);
        // A save replaces the file (`ReplaceFileW`), which gives the note another identity.
        let saved = save_note_in(&t.0, "x/n.md", "edited", &version(b"body"));
        assert!(matches!(saved, Ok(Saved::Saved { .. })));
        let base = version(b"edited");
        let undone = move_note_in(&t.0, "x/n.md", "a/n.md", &base, Some(&moved));
        assert!(undone.is_ok());
        assert_eq!(fs::read_to_string(t.0.join("a/n.md")).unwrap(), "edited");
    }
    #[test]
    fn undo_never_takes_back_a_note_once_the_panel_hid() {
        let _serial = deleting();
        let t = Temp::new();
        let moved = moved_note(&t.0);
        forget_deleted();
        let base = version(b"body");
        let undone = move_note_in(&t.0, "x/n.md", "a/n.md", &base, Some(&moved));
        assert_eq!(undone, Err(Error::MovedSince));
    }
    #[test]
    fn a_note_held_for_its_move_cannot_be_swapped_before_the_rename() {
        let t = Temp::new();
        fs::write(t.0.join("n.md"), "mine").unwrap();
        let note = hold_moved(&t.0.join("n.md"), false, None).unwrap();
        assert_eq!(read_held(&note).unwrap(), b"mine");
        // Another process moving it away to put a substitute at its path is refused meanwhile.
        assert!(fs::rename(t.0.join("n.md"), t.0.join("away.md")).is_err());
        rename_held(&note, &t.0.join("n.md"), &t.0.join("moved.md")).unwrap();
        assert_eq!(fs::read_to_string(t.0.join("moved.md")).unwrap(), "mine");
    }
    #[test]
    fn moving_waits_a_moment_for_another_process_to_close_the_note() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("a.md"), "just saved").unwrap();
        let base = version(b"just saved");
        // As a scanner opening the note just saved without sharing its deletion.
        let open = std::os::windows::fs::OpenOptionsExt::share_mode(
            fs::OpenOptions::new().read(true),
            1, // FILE_SHARE_READ
        )
        .open(t.0.join("a.md"))
        .unwrap();
        let held = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            drop(open);
        });
        assert!(move_note_in(&t.0, "a.md", "sub/a.md", &base, None).is_ok());
        held.join().unwrap();
        assert_eq!(
            fs::read_to_string(t.0.join("sub/a.md")).unwrap(),
            "just saved"
        );
    }
    #[test]
    fn moving_takes_the_pinned_items_along_and_keeps_their_text() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("a.md"), "body").unwrap();
        fs::write(root.join(PINNED), "- [My a](a.md)\n- [C](c.md)\n").unwrap();
        assert_eq!(moving(&root, "a.md", "sub/a.md"), Ok(()));
        assert!(!exists(&root.join("a.md")));
        assert_eq!(fs::read_to_string(root.join("sub/a.md")).unwrap(), "body");
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [My a](sub/a.md)\n- [C](c.md)\n"
        );
    }
    #[test]
    fn moving_only_reaches_visible_folders_that_exist_inside_the_notes_folder() {
        let t = Temp::new();
        let root = t.0.join("notes");
        let outside = t.0.join("outside");
        for dir in [&root, &outside, &root.join(".hidden")] {
            fs::create_dir(dir).unwrap();
        }
        assert!(mklink(&["/J"], &root.join("link"), &outside));
        fs::write(root.join("a.md"), "a").unwrap();
        for to in [
            "../a.md",
            ".hidden/a.md",
            "missing/a.md",
            "link/a.md",
            "A.md",
            PINNED,
        ] {
            assert!(moving(&root, "a.md", to).is_err(), "{to}");
        }
        assert_eq!(fs::read_to_string(root.join("a.md")).unwrap(), "a");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }
    #[test]
    fn moving_refuses_a_link_to_a_folder_inside_the_notes_folder() {
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("sub/a.md"), "a").unwrap();
        assert!(mklink(&["/J"], &t.0.join("dest"), &t.0));
        assert!(moving(&t.0, "sub/a.md", "dest/a.md").is_err());
        assert_eq!(fs::read_to_string(t.0.join("sub/a.md")).unwrap(), "a");
        assert!(!exists(&t.0.join("a.md")));
    }
    #[test]
    fn moving_through_a_link_cannot_take_the_name_of_a_deleted_note() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("a.md"), "deleted").unwrap();
        fs::write(t.0.join("sub/a.md"), "a").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        assert!(mklink(&["/J"], &t.0.join("dest"), &t.0));
        assert!(moving(&t.0, "sub/a.md", "dest/a.md").is_err());
        assert!(!exists(&t.0.join("a.md")));
        assert_eq!(undo_delete_in(&t.0, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "deleted");
    }
    #[test]
    fn a_file_with_the_folder_name_is_reported_as_such() {
        let t = Temp::new();
        fs::write(t.0.join("Work"), "").unwrap();
        assert_eq!(
            create_folder_in(&t.0, "Work/Clients"),
            Err(Error::FolderNameTaken {
                name: "Work".into()
            })
        );
    }
    #[test]
    fn folder_names_stay_inside_and_are_kept_as_typed() {
        let t = Temp::new();
        for name in [
            "",
            "..",
            "../x",
            "a/../b",
            "C:/x",
            "/x",
            "a//b",
            "a\\b",
            ".git",
            "a.",
            "a ",
            " a",
            "a:b",
            "CON",
            "nul.txt",
            "COM1",
            "lpt9.x",
            "_pinned.md",
            "x\u{1}",
        ] {
            assert_eq!(
                create_folder_in(&t.0, name),
                Err(Error::InvalidFolderName),
                "{name:?}"
            );
        }
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 0);
        assert_eq!(create_folder_in(&t.0, "Projects/2026 Q1"), Ok(()));
        assert_eq!(create_folder_in(&t.0, "Projects"), Ok(()));
        assert!(t.0.join("Projects/2026 Q1").is_dir());
    }
    #[test]
    fn creating_a_folder_never_goes_through_a_link() {
        let t = Temp::new();
        let root = t.0.join("notes");
        let outside = t.0.join("outside");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        assert!(mklink(&["/J"], &root.join("link"), &outside));
        assert!(create_folder_in(&root, "link/x").is_err());
        assert!(!outside.join("x").exists());
    }
    #[test]
    fn folders_are_the_ones_listing_visits() {
        let t = Temp::new();
        let root = t.0.join("notes");
        for dir in ["notes/b", "notes/a/c", "notes/.h/x", "outside/d"] {
            fs::create_dir_all(t.0.join(dir)).unwrap();
        }
        assert!(mklink(&["/J"], &root.join("link"), &t.0.join("outside")));
        assert_eq!(folders_in(&root).unwrap(), ["a", "a/c", "b"]);
    }
    #[test]
    fn pinning_creates_a_missing_file() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        edit_pinned(&root, |text| pinned::pin(text, Kind::Note, "a b.md", "A")).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [A](a%20b.md)\n"
        );
    }
    #[test]
    fn external_change_between_read_and_write_is_kept() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        let path = root.join(PINNED);
        fs::write(&path, "- [A](a.md)\r\n").unwrap();
        let calls = std::cell::Cell::new(0);
        edit_pinned(&root, |text| {
            if calls.replace(calls.get() + 1) == 0 {
                fs::write(&path, "# Mine\r\n- [A](a.md)\r\n- [X](x.md)\r\n").unwrap();
            }
            pinned::pin(text, Kind::Note, "b.md", "B")
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# Mine\r\n- [A](a.md)\r\n- [X](x.md)\r\n- [B](b.md)\r\n"
        );
    }
    #[test]
    fn edit_that_keeps_losing_the_race_writes_nothing() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        let path = root.join(PINNED);
        fs::write(&path, "- [A](a.md)\n").unwrap();
        let calls = std::cell::Cell::new(0);
        let result = edit_pinned(&root, |text| {
            calls.set(calls.get() + 1);
            fs::write(&path, format!("external {}", calls.get())).unwrap();
            pinned::pin(text, Kind::Note, "b.md", "B")
        });
        assert_eq!(result, Err(Error::PinnedChanged));
        assert_eq!(fs::read_to_string(&path).unwrap(), "external 3");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    }
    #[test]
    fn pinned_state_flags_missing_notes_and_collapsed_items() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        fs::write(root.join("a.md"), "").unwrap();
        fs::write(
            root.join(PINNED),
            "- [A](a.md)\n- [Gone](gone.md)\n- [Page](https://example.com/)\n",
        )
        .unwrap();
        let collapsed = BTreeSet::from(["a.md".to_owned()]);
        let state = pinned_state(&root, &store, &collapsed).unwrap();
        let flags: Vec<_> = state
            .items
            .iter()
            .map(|i| (&*i.item.target, i.missing, i.collapsed))
            .collect();
        assert_eq!(
            flags,
            [
                ("a.md", false, true),
                ("gone.md", true, false),
                ("https://example.com/", false, false)
            ]
        );
        assert!(!state.restorable);
    }
    // Catch plaintext migration loss, writes under locked mounts, and retry overwrites.
    #[test]
    fn legacy_derived_data_moves_before_sources_are_removed() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let settings = chosen(
            &t,
            &root,
            serde_json::json!({ "collapsed": ["secret.md"], "theme": "dark" }),
        );
        let legacy = settings.with_file_name(PINNED_COPY_FILE);
        fs::write(
            &legacy,
            serde_json::to_vec(&PinnedCopy {
                folder: root.clone(),
                text: "- [Secret](secret.md)\n".into(),
            })
            .unwrap(),
        )
        .unwrap();
        migrate_derived(&root, &settings).unwrap();
        assert!(!legacy.exists());
        assert_eq!(read_copy(&store).unwrap().text, "- [Secret](secret.md)\n");
        assert_eq!(
            read_collapsed(store.parent().unwrap()).unwrap(),
            BTreeSet::from(["secret.md".into()])
        );
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(settings).unwrap()).unwrap();
        assert!(value.get("collapsed").is_none());
        assert_eq!(value["theme"], "dark");
    }
    /// Regression: migrating into another folder at the chosen path, such as the empty local folder a
    /// locked vault leaves at its mount point, wrote pinned names in plaintext outside the vault.
    #[test]
    fn migration_skips_a_folder_with_another_marker() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        let settings = chosen(&t, &root, serde_json::json!({ "collapsed": ["secret.md"] }));
        let other = new_folder_id();
        fs::write(root.join(DERIVED).join(MARKER), &other).unwrap();
        migrate_derived(&root, &settings).unwrap();
        assert_eq!(tree(&root), [".docdock", ".docdock/folder-id"]);
        assert_eq!(
            load_value(&settings)["collapsed"],
            serde_json::json!(["secret.md"])
        );
    }
    #[test]
    fn unavailable_migration_keeps_sources_and_creates_nothing() {
        let t = Temp::new();
        let settings = t.0.join("settings.json");
        let legacy = t.0.join(PINNED_COPY_FILE);
        // Invalid bytes prove the copy was not read/deserialized while the folder was away.
        fs::write(&legacy, "unread legacy content").unwrap();
        fs::write(&settings, r#"{"collapsed":["secret.md"]}"#).unwrap();
        for root in [t.0.join("missing"), t.0.join("offline/notes")] {
            migrate_derived(&root, &settings).unwrap();
            assert!(!root.exists());
            assert!(!root.parent().unwrap().join(".docdock").exists());
        }
        assert_eq!(fs::read_to_string(legacy).unwrap(), "unread legacy content");
        assert_eq!(
            fs::read_to_string(settings).unwrap(),
            r#"{"collapsed":["secret.md"]}"#
        );
    }
    #[test]
    fn preference_save_retains_pending_collapsed_migration() {
        let t = Temp::new();
        let settings = t.0.join("settings.json");
        let root = t.0.join("offline/notes");
        fs::write(
            &settings,
            serde_json::to_vec(&serde_json::json!({
                "folder": root, "collapsed": ["secret.md"]
            }))
            .unwrap(),
        )
        .unwrap();
        let mut prefs = load(&settings);
        prefs.theme = Theme::Dark;
        save(&settings, &prefs).unwrap();
        let before = fs::read(&settings).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&before).unwrap();
        assert_eq!(value["collapsed"], serde_json::json!(["secret.md"]));
        assert!(!root.exists());
    }
    #[test]
    fn changing_folders_discards_pending_collapsed_migration() {
        let t = Temp::new();
        let settings = t.0.join("settings.json");
        let root = t.0.join("offline/notes");
        fs::write(
            &settings,
            serde_json::to_vec(&serde_json::json!({
                "folder": root, "collapsed": ["secret.md"]
            }))
            .unwrap(),
        )
        .unwrap();
        let mut prefs = load(&settings);
        prefs.spaces[0].folder = t.0.join("other");
        save(&settings, &prefs).unwrap();
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert!(value.get("collapsed").is_none());
        assert!(!root.exists());
    }
    #[test]
    fn migration_retry_preserves_newer_destination_state() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let settings = chosen(&t, &root, serde_json::json!({ "collapsed": ["old.md"] }));
        let dir = store.parent().unwrap();
        fs::write(dir.join(COLLAPSED_FILE), r#"["new.md"]"#).unwrap();
        migrate_derived(&root, &settings).unwrap();
        assert_eq!(
            read_collapsed(dir).unwrap(),
            BTreeSet::from(["new.md".into()])
        );
    }
    #[test]
    fn synced_copy_from_another_mount_wins_over_legacy_copy() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let settings = chosen(&t, &root, serde_json::json!({}));
        let legacy = settings.with_file_name(PINNED_COPY_FILE);
        fs::write(
            &legacy,
            serde_json::to_vec(&PinnedCopy {
                folder: root.clone(),
                text: "old".into(),
            })
            .unwrap(),
        )
        .unwrap();
        fs::write(
            &store,
            serde_json::to_vec(&PinnedCopy {
                folder: PathBuf::from("another-computer"),
                text: "synced".into(),
            })
            .unwrap(),
        )
        .unwrap();
        migrate_derived(&root, &settings).unwrap();
        assert!(!legacy.exists());
        assert_eq!(restorable_copy(&store).unwrap(), "synced");
    }
    #[test]
    fn failed_migration_keeps_legacy_copy() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let settings = chosen(&t, &root, serde_json::json!({}));
        let legacy = t.0.join(PINNED_COPY_FILE);
        fs::write(
            &legacy,
            serde_json::to_vec(&PinnedCopy {
                folder: root.clone(),
                text: "secret".into(),
            })
            .unwrap(),
        )
        .unwrap();
        fs::create_dir(&store).unwrap();
        assert!(migrate_derived(&root, &settings).is_err());
        assert!(legacy.exists());
    }
    #[test]
    fn deleted_pinned_file_is_restorable_and_comes_back_unchanged() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let text = "# Mine\r\n- [A](a.md)\r\n";
        fs::write(root.join(PINNED), text).unwrap();
        pinned_state(&root, &store, &no_collapsed()).unwrap();
        fs::remove_file(root.join(PINNED)).unwrap();
        let state = pinned_state(&root, &store, &no_collapsed()).unwrap();
        assert!(state.items.is_empty() && state.restorable);
        restore_pinned_in(&root, &store).unwrap();
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), text);
    }
    #[test]
    fn restore_never_overwrites_an_existing_file() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        fs::write(root.join(PINNED), "- [Old](old.md)\n").unwrap();
        pinned_state(&root, &store, &no_collapsed()).unwrap();
        fs::write(root.join(PINNED), "- [New](new.md)\n").unwrap();
        restore_pinned_in(&root, &store).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [New](new.md)\n"
        );
    }
    #[test]
    fn pinning_after_a_deletion_replaces_the_restorable_copy() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        fs::write(root.join(PINNED), "- [Old](old.md)\n").unwrap();
        pinned_state(&root, &store, &no_collapsed()).unwrap();
        fs::remove_file(root.join(PINNED)).unwrap();
        edit_pinned(&root, |text| pinned::pin(text, Kind::Note, "new.md", "New")).unwrap();
        let state = pinned_state(&root, &store, &no_collapsed()).unwrap();
        assert!(!state.restorable);
        assert_eq!(state.items.len(), 1);
    }
    #[test]
    fn a_copy_is_not_offered_for_another_folder() {
        let t = Temp::new();
        let (root, store) = pinned_setup(&t);
        let other = t.0.join("other");
        fs::create_dir(&other).unwrap();
        fs::write(root.join(PINNED), "- [A](a.md)\n").unwrap();
        pinned_state(&root, &store, &no_collapsed()).unwrap();
        assert!(
            !pinned_state(
                &other,
                &held_derived_dir(&other).unwrap().0.join(PINNED_COPY_FILE),
                &no_collapsed()
            )
            .unwrap()
            .restorable
        );
        restore_pinned_in(
            &other,
            &held_derived_dir(&other).unwrap().0.join(PINNED_COPY_FILE),
        )
        .unwrap();
        assert!(!other.join(PINNED).exists());
    }
    #[test]
    fn missing_or_corrupt_settings_read_as_the_defaults() {
        let t = Temp::new();
        let p = t.0.join("settings.json");
        assert!(read_settings(&p).is_none());
        fs::write(&p, "{").unwrap();
        assert!(read_settings(&p).is_none());
    }
    // Catches an unknown size, as from a newer build, resetting the font choices with it.
    #[test]
    fn note_text_reads_each_field_on_its_own() {
        let settings =
            parse(br#"{"note_font":"Georgia","note_mono_font":7,"note_text_size":"huge"}"#);
        assert_eq!(
            settings.note_text(),
            crate::note_text::NoteText {
                font: Some("Georgia".into()),
                ..Default::default()
            }
        );
    }
    #[test]
    fn saving_settings_replaces_the_previous_file() {
        let t = Temp::new();
        let p = t.0.join("settings.json");
        let settings = |name| {
            let mut settings = Settings {
                folder: Some(t.0.join(name)),
                ..Settings::default()
            };
            settings.normalize();
            settings
        };
        save(&p, &settings("a")).unwrap();
        save(&p, &settings("b")).unwrap();
        assert_eq!(read_settings(&p), Some(t.0.join("b")));
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 1);
    }
    /// Catches the shared walker handing folders to the leftover scan: a folder named like a backup
    /// was listed as recoverable, and restoring it could only fail.
    #[test]
    fn a_folder_named_like_a_backup_is_not_a_leftover() {
        let t = Temp::new();
        fs::create_dir(t.0.join("a.md.7-1.docdock-bak")).unwrap();
        fs::write(t.0.join("b.md.7-2.docdock-bak"), "b").unwrap();
        let found = leftovers_in(&t.0).unwrap();
        let paths: Vec<_> = found.iter().map(|l| &*l.path).collect();
        assert_eq!(paths, ["b.md.7-2.docdock-bak"]);
    }
    #[test]
    fn restores_leftovers_without_overwriting() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("sub")).unwrap();
        fs::create_dir(t.0.join(".oculta")).unwrap();
        for (p, text) in [
            ("a.md", "atual"),
            ("a.md.7-1.docdock-bak", "antiga"),
            ("sub/b.md.7-2.docdock-bak", "b"),
            ("a.md.7-3.docdock-tmp", "x"),
            ("a.md.docdock-bak", "x"),
            ("x.txt.7-4.docdock-bak", "x"),
            (".oculta/c.md.7-5.docdock-bak", "x"),
        ] {
            fs::write(t.0.join(p), text).unwrap();
        }
        let found = leftovers_in(&t.0).unwrap();
        let pairs: Vec<_> = found.iter().map(|l| (&*l.path, &*l.note)).collect();
        assert_eq!(
            pairs,
            [
                ("a.md.7-1.docdock-bak", "a.md"),
                ("sub/b.md.7-2.docdock-bak", "sub/b.md")
            ]
        );
        // Only leftovers can be restored, and only from inside the folder.
        assert_eq!(restore_in(&t.0, "a.md", "r"), Err(Error::InvalidPath));
        assert!(restore_in(&t.0, "../a.md.7-1.docdock-bak", "r").is_err());

        assert_eq!(
            restore_in(&t.0, "sub/b.md.7-2.docdock-bak", "r"),
            Ok("sub/b.md".into())
        );
        assert_eq!(fs::read_to_string(t.0.join("sub/b.md")).unwrap(), "b");
        // The note exists: the leftover takes a new name and the note stays as it was.
        assert_eq!(
            restore_in(&t.0, "a.md.7-1.docdock-bak", "r"),
            Ok("a (r).md".into())
        );
        fs::write(t.0.join("a.md.7-6.docdock-bak"), "outra").unwrap();
        assert_eq!(
            restore_in(&t.0, "a.md.7-6.docdock-bak", "r"),
            Ok("a (r 2).md".into())
        );
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "atual");
        assert_eq!(fs::read_to_string(t.0.join("a (r).md")).unwrap(), "antiga");
        assert_eq!(fs::read_to_string(t.0.join("a (r 2).md")).unwrap(), "outra");
        assert!(leftovers_in(&t.0).unwrap().is_empty());
    }
    #[test]
    fn a_restored_leftover_does_not_take_a_name_a_recycle_bin_undo_reserves() {
        let _serial = deleting();
        let t = Temp::new();
        fs::write(t.0.join("a.md"), "recycled").unwrap();
        fs::write(t.0.join("a.md.7-1.docdock-bak"), "backup").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a.md"), Ok(true));
        assert_eq!(
            restore_in(&t.0, "a.md.7-1.docdock-bak", "r"),
            Ok("a (r).md".into())
        );
        assert_eq!(undo_delete_in(&t.0, "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "recycled");
    }
    #[test]
    fn a_folder_is_missing_only_when_its_parent_lists_without_it() {
        use Availability::*;
        use Probe::*;
        assert_eq!(availability(Folder, None, true), Available);
        assert_eq!(availability(Absent, Some(Folder), false), Missing);
        // The parent lists the name, but it does not open: a link or mount point whose target left.
        assert_eq!(availability(Absent, Some(Folder), true), Unavailable);
        // A vault's mount point or another folder above it is gone.
        assert_eq!(availability(Absent, Some(Absent), false), Unavailable);
        // The volume root itself: a drive letter or share that left.
        assert_eq!(availability(Absent, None, false), Unavailable);
        assert_eq!(availability(Unreadable, Some(Folder), false), Unavailable);
        assert_eq!(availability(Absent, Some(Unreadable), false), Unavailable);
    }
    #[test]
    fn probing_tells_a_deleted_folder_from_one_whose_parent_left() {
        let t = Temp::new();
        assert_eq!(folder_availability(&t.0), Availability::Available);
        assert_eq!(
            folder_availability(&t.0.join("notes")),
            Availability::Missing
        );
        assert_eq!(
            folder_availability(&t.0.join("vault/notes")),
            Availability::Unavailable
        );
        fs::write(t.0.join("file"), "").unwrap();
        assert_eq!(
            folder_availability(&t.0.join("file")),
            Availability::Unavailable
        );
    }
    #[test]
    fn a_junction_whose_target_left_is_unavailable_not_missing() {
        let t = Temp::new();
        fs::create_dir(t.0.join("vault")).unwrap();
        assert!(mklink(&["/J"], &t.0.join("notes"), &t.0.join("vault")));
        fs::remove_dir(t.0.join("vault")).unwrap();
        assert_eq!(
            folder_availability(&t.0.join("notes")),
            Availability::Unavailable
        );
    }
    /// Regression: an ACL can allow reading attributes but refuse listing; such a folder was available.
    #[test]
    fn a_folder_that_refuses_listing_is_unavailable() {
        let t = Temp::new();
        let notes = t.0.join("notes");
        fs::create_dir(&notes).unwrap();
        let _refused = Unlistable::new(&notes);
        assert_eq!(folder_availability(&notes), Availability::Unavailable);
    }
    #[test]
    fn choosing_a_folder_adopts_its_marker() {
        let t = Temp::new();
        let id = new_folder_id();
        fs::create_dir(t.0.join(DERIVED)).unwrap();
        fs::write(t.0.join(DERIVED).join(MARKER), &id).unwrap();
        let settings = t.0.join("config").join("settings.json");
        choose_in(&settings, t.0.clone()).unwrap();
        assert_eq!(active(&settings).folder_id, Some(id.clone()));
        assert_eq!(read_marker(&t.0).unwrap(), Some(id));
    }
    #[test]
    fn choosing_a_folder_that_is_not_there_creates_nothing() {
        let t = Temp::new();
        let settings = t.0.join("settings.json");
        let root = t.0.join("vault").join("notes");
        choose_in(&settings, root.clone()).unwrap();
        assert_eq!(active(&settings).folder, root);
        assert_eq!(active(&settings).folder_id, None);
        assert_eq!(tree(&t.0), ["settings.json"]);
    }
    /// Regression: another folder at the chosen path, such as the empty folder a locked vault leaves
    /// at its mount point or another vault with the same file system, received plaintext.
    #[test]
    fn a_folder_with_another_marker_is_unrecognized_and_untouched() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.md"), "mine").unwrap();
        let settings = chosen(&t, &root, serde_json::json!({ "collapsed": ["secret.md"] }));
        fs::write(root.join(DERIVED).join(MARKER), new_folder_id()).unwrap();
        let before = fs::read(&settings).unwrap();
        assert_eq!(root_in(&settings).err(), Some(Error::FolderUnrecognized));
        assert_eq!(
            folder_in(&settings, Which::Active).unwrap().1,
            Availability::Unrecognized
        );
        assert_eq!(tree(&root), [".docdock", ".docdock/folder-id", "a.md"]);
        assert_eq!(fs::read(&settings).unwrap(), before);
    }
    /// Regression: settings from before markers accepted any folder at the path, so the empty folder
    /// a locked vault leaves at its mount point received the migrated pinned names in plaintext.
    #[test]
    fn an_empty_folder_from_earlier_settings_is_unrecognized_and_untouched() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        let settings = earlier_settings(
            &t,
            serde_json::json!({ "folder": root, "collapsed": ["secret.md"] }),
        );
        let before = fs::read(&settings).unwrap();
        assert_eq!(root_in(&settings).err(), Some(Error::FolderUnrecognized));
        assert!(tree(&root).is_empty());
        assert_eq!(fs::read(&settings).unwrap(), before);
    }
    /// Regression: a folder with old plaintext notes left at a locked vault's mount point was taken
    /// for the vault and received new writes in plaintext.
    #[test]
    fn an_unmarked_folder_with_notes_from_earlier_settings_is_unrecognized() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.md"), "old").unwrap();
        let settings = earlier_settings(&t, serde_json::json!({ "folder": root }));
        assert_eq!(root_in(&settings).err(), Some(Error::FolderUnrecognized));
        assert_eq!(tree(&root), ["a.md"]);
    }
    #[test]
    fn a_folder_marked_elsewhere_is_adopted_from_earlier_settings() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir_all(root.join(DERIVED)).unwrap();
        let id = new_folder_id();
        fs::write(root.join(DERIVED).join(MARKER), &id).unwrap();
        let settings = earlier_settings(&t, serde_json::json!({ "folder": root }));
        assert!(root_in(&settings).is_ok());
        assert_eq!(active(&settings).folder_id, Some(id));
    }
    #[test]
    fn trusting_the_configured_folder_marks_it() {
        let t = Temp::new();
        let root = t.0.join("notes");
        fs::create_dir(&root).unwrap();
        let settings = earlier_settings(&t, serde_json::json!({ "folder": root }));
        trust_in(&settings, Which::Active).unwrap();
        assert!(root_in(&settings).is_ok());
        assert_eq!(active(&settings).folder_id, read_marker(&root).unwrap());
    }
    /// Regression: a folder created under a locked vault's mount point puts plaintext on the
    /// unencrypted disk, and the vault can no longer mount there.
    #[test]
    fn nothing_creates_a_notes_folder_that_is_not_there() {
        let t = Temp::new();
        let store = t.0.join("config").join(PINNED_COPY_FILE);
        let png = b"\x89PNG\r\n\x1a\n";
        for root in [t.0.join("vault").join("notes"), t.0.join("notes")] {
            keep_copy(&store, &root, "- [a](a.md)\n");
            assert!(save_note_in(&root, "a.md", "secret", "").is_err());
            assert!(save_note_in(&root, "sub/a.md", "secret", "v").is_err());
            assert!(!matches!(
                write_note_in(&root, "a.md", "secret", "v", false),
                Ok(Saved::Saved { .. })
            ));
            assert!(create_folder_in(&root, "sub").is_err());
            assert!(
                edit_pinned(&root, |text| pinned::pin(
                    text,
                    Kind::Url,
                    "https://a.b/",
                    "a"
                ))
                .is_err()
            );
            assert!(restore_pinned_in(&root, &store).is_err());
            assert!(paste_image_in(&root, "a.md", png).is_err());
            assert!(restore_in(&root, "a.md.1-1.docdock-bak", "r").is_err());
            assert!(move_note_in(&root, "a.md", "sub/a.md", "v", None).is_err());
            assert!(rename_note_in(&root, "a.md", "b.md", "v", ("", "")).is_err());
            let created: Vec<_> = fs::read_dir(&t.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            assert!(created.is_empty());
        }
    }

    // Regression: every delete in a Cryptomator vault waited about two seconds for the shell to
    // refuse its path again.
    /// The shell's answers are remembered for the whole process: tests of them take turns.
    static SHELL_REACH_TESTS: Mutex<()> = Mutex::new(());
    #[test]
    fn the_shell_is_asked_once_per_folder() {
        let _turn = SHELL_REACH_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let asked = std::cell::Cell::new(0);
        let ask = |reaches: Option<bool>| {
            let asked = &asked;
            move |_: &Path| {
                asked.set(asked.get() + 1);
                reaches
            }
        };
        let vault = Path::new(r"\?\UNC\test-vault\notes");
        let local = Path::new(r"\?\Z:\test-local\notes");
        assert!(!remembered_reach(vault, &CHOSEN, ask(Some(false))));
        assert!(!remembered_reach(vault, &CHOSEN, ask(Some(false))));
        assert_eq!(asked.get(), 1);
        assert!(remembered_reach(local, &CHOSEN, ask(Some(true))));
        assert_eq!(asked.get(), 2);
    }
    // Catches a folder missing for a moment, as during a rename, sending its later deletes to the
    // folder's own trash instead of the Recycle Bin.
    // Catches the answer about the volume before a choice deciding the deletes in the next one,
    // mounted at the same path.
    #[test]
    fn a_shell_answer_arriving_after_a_choice_is_not_remembered() {
        let _turn = SHELL_REACH_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let chosen = AtomicU64::new(0);
        let folder = Path::new("Z:/test-switched/notes");
        assert!(!remembered_reach(folder, &chosen, |_| {
            chosen.fetch_add(1, Ordering::SeqCst);
            Some(false)
        }));
        assert!(remembered_reach(folder, &chosen, |_| Some(true)));
    }
    #[test]
    fn an_unsure_shell_answer_is_not_remembered() {
        let _turn = SHELL_REACH_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let folder = Path::new(
            r"\?\Z:	est-renamed
otes",
        );
        assert!(remembered_reach(folder, &CHOSEN, |_| None));
        assert!(!remembered_reach(folder, &CHOSEN, |_| Some(false)));
    }

    #[test]
    fn scratchpad_indices_map_to_only_the_five_fixed_files() {
        for pad in 1..=5 {
            assert_eq!(
                scratchpad_file(pad).unwrap(),
                format!("scratchpad_0{pad}.md")
            );
        }
        for pad in [0, 6, u8::MAX] {
            assert_eq!(scratchpad_file(pad), Err(Error::InvalidPath));
        }
    }

    #[test]
    fn scratchpad_selection_defaults_without_losing_other_preferences() {
        assert_eq!(Settings::default().selected_scratchpad, 1);
        for value in [
            serde_json::json!(null),
            serde_json::json!("5"),
            serde_json::json!(0),
            serde_json::json!(6),
            serde_json::json!(-1),
        ] {
            let settings: Settings = serde_json::from_value(serde_json::json!({
                "selected_scratchpad": value, "theme": "dark"
            }))
            .unwrap();
            assert_eq!(settings.selected_scratchpad, 1);
            assert_eq!(settings.theme, Theme::Dark);
        }
    }

    #[test]
    fn invalid_scratchpad_indices_cannot_read_or_create_files() {
        let t = Temp::new();
        for pad in [0, 6, u8::MAX] {
            assert_eq!(
                scratchpad_open_at(&t.0, pad).err(),
                Some(Error::InvalidPath)
            );
            assert_eq!(
                scratchpad_save_in(&t.0, pad, "draft", ""),
                Err(Error::InvalidPath)
            );
        }
        assert!(!t.0.join(SCRATCHPAD_DIR).exists());
    }

    #[test]
    fn scratchpad_contents_distinguish_missing_whitespace_and_written_pads() {
        let t = Temp::new();
        assert_eq!(scratchpad_contents_at(&t.0), [false; 5]);
        assert!(!t.0.join(SCRATCHPAD_DIR).exists());
        scratchpad_save_in(&t.0, 2, " \n\t\u{2003}", "").unwrap();
        scratchpad_save_in(&t.0, 5, "draft", "").unwrap();
        assert_eq!(
            scratchpad_contents_at(&t.0),
            [false, false, false, false, true]
        );
        let fifth = scratchpad_open_at(&t.0, 5).unwrap();
        scratchpad_save_in(&t.0, 5, "", &fifth.version).unwrap();
        assert_eq!(scratchpad_contents_at(&t.0), [false; 5]);
    }

    #[test]
    fn unreadable_scratchpad_counts_as_content_without_hiding_other_pads() {
        let t = Temp::new();
        scratchpad_save_in(&t.0, 1, "current draft", "").unwrap();
        fs::write(t.0.join(SCRATCHPAD_DIR).join("scratchpad_02.md"), [0xff]).unwrap();
        assert_eq!(
            scratchpad_contents_at(&t.0),
            [true, true, false, false, false]
        );
        assert_eq!(scratchpad_open_at(&t.0, 1).unwrap().text, "current draft");
    }

    #[test]
    fn scratchpad_open_missing_returns_empty_without_creating_files() {
        let t = Temp::new();
        let opened = scratchpad_open_at(&t.0, 1).unwrap();
        assert_eq!(opened.text, "");
        assert_eq!(opened.version, "");
        assert!(!t.0.join(SCRATCHPAD_DIR).exists());
        assert_eq!(
            scratchpad_save_in(&t.0, 1, "", "").unwrap(),
            Saved::Saved {
                version: String::new()
            }
        );
        assert!(!t.0.join(SCRATCHPAD_DIR).exists());
    }

    #[test]
    fn scratchpad_save_creates_and_preserves_exact_bytes() {
        let t = Temp::new();
        let first = "draft line 1\r\ndraft line 2\n";
        let Saved::Saved { version: v1 } = scratchpad_save_in(&t.0, 1, first, "").unwrap() else {
            panic!("expected initial scratchpad save");
        };
        assert_eq!(
            fs::read_to_string(t.0.join(SCRATCHPAD_DIR).join("scratchpad_01.md")).unwrap(),
            first
        );
        let opened = scratchpad_open_at(&t.0, 1).unwrap();
        assert_eq!(opened.text, first);
        assert_eq!(opened.version, v1);
    }

    #[test]
    fn scratchpad_save_updates_version_and_keeps_file_when_cleared() {
        let t = Temp::new();
        let Saved::Saved { version: v1 } = scratchpad_save_in(&t.0, 1, "first\r\n", "").unwrap()
        else {
            panic!("expected initial scratchpad save");
        };
        let Saved::Saved { version: v2 } = scratchpad_save_in(&t.0, 1, "updated\r\n", &v1).unwrap()
        else {
            panic!("expected scratchpad update");
        };
        assert_ne!(v1, v2);
        assert_eq!(
            fs::read_to_string(t.0.join(SCRATCHPAD_DIR).join("scratchpad_01.md")).unwrap(),
            "updated\r\n"
        );
        // Clearing saves an empty file rather than deleting, keeping a valid non-empty version.
        let Saved::Saved { version: v3 } = scratchpad_save_in(&t.0, 1, "", &v2).unwrap() else {
            panic!("expected scratchpad clear");
        };
        assert!(!v3.is_empty());
        let reopened = scratchpad_open_at(&t.0, 1).unwrap();
        assert_eq!(reopened.text, "");
        assert_eq!(reopened.version, v3);
    }

    #[test]
    fn scratchpad_save_detects_conflict_and_keeps_external_content() {
        let t = Temp::new();
        let Saved::Saved { version: v1 } = scratchpad_save_in(&t.0, 1, "one", "").unwrap() else {
            panic!("expected initial save");
        };
        let path = t.0.join(SCRATCHPAD_DIR).join("scratchpad_01.md");
        fs::write(&path, "external").unwrap();
        assert_eq!(
            scratchpad_save_in(&t.0, 1, "mine", &v1).unwrap(),
            Saved::Conflict
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    }

    #[test]
    fn scratchpad_save_on_another_pad_detects_conflict_and_leaves_pad_one() {
        let t = Temp::new();
        scratchpad_save_in(&t.0, 1, "first pad", "").unwrap();
        let Saved::Saved { version } = scratchpad_save_in(&t.0, 2, "two", "").unwrap() else {
            panic!("expected initial save");
        };
        let path = t.0.join(SCRATCHPAD_DIR).join("scratchpad_02.md");
        fs::write(&path, "external").unwrap();
        assert_eq!(
            scratchpad_save_in(&t.0, 2, "mine", &version).unwrap(),
            Saved::Conflict
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "external");
        assert_eq!(scratchpad_open_at(&t.0, 1).unwrap().text, "first pad");
    }

    #[test]
    fn scratchpad_save_with_empty_base_conflicts_when_file_exists() {
        let t = Temp::new();
        let dir = t.0.join(SCRATCHPAD_DIR);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scratchpad_01.md");
        fs::write(&path, "created outside").unwrap();
        assert_eq!(
            scratchpad_save_in(&t.0, 1, "mine", "").unwrap(),
            Saved::Conflict
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "created outside");
    }

    #[test]
    fn scratchpad_refuses_unavailable_missing_and_unrecognized_folders() {
        let t = Temp::new();
        let missing = t.0.join("vault").join("notes");
        assert!(scratchpad_open_at(&missing, 1).is_err());
        assert!(scratchpad_save_in(&missing, 1, "secret", "").is_err());
        assert!(!t.0.join("vault").exists());

        let notes = t.0.join("notes");
        fs::create_dir(&notes).unwrap();
        let settings = earlier_settings(&t, serde_json::json!({ "folder": notes }));
        assert_eq!(root_in(&settings).err(), Some(Error::FolderUnrecognized));
        assert!(!notes.join(DERIVED).exists());
    }

    // Catches drafts an earlier version kept in `.docdock` staying where deleting `.docdock` loses them.
    #[test]
    fn migrating_moves_the_old_drafts_into_the_scratchpad_folder() {
        let t = Temp::new();
        fs::create_dir(t.0.join(DERIVED)).unwrap();
        fs::write(t.0.join(DERIVED).join("scratchpad.md"), "one").unwrap();
        fs::write(t.0.join(DERIVED).join("scratchpad-4.md"), "four").unwrap();
        migrate_scratchpad(&t.0).unwrap();
        assert!(!exists(&t.0.join(DERIVED).join("scratchpad.md")));
        assert!(!exists(&t.0.join(DERIVED).join("scratchpad-4.md")));
        assert_eq!(scratchpad_open_at(&t.0, 1).unwrap().text, "one");
        assert_eq!(scratchpad_open_at(&t.0, 4).unwrap().text, "four");
        assert_eq!(
            scratchpad_contents_at(&t.0),
            [true, false, false, true, false]
        );
    }
    // Catches a migration creating `_scratchpad` with nothing to put in it.
    #[test]
    fn migrating_without_old_drafts_creates_nothing() {
        let t = Temp::new();
        migrate_scratchpad(&t.0).unwrap();
        fs::create_dir(t.0.join(DERIVED)).unwrap();
        fs::write(t.0.join(DERIVED).join("floating.json"), "{}").unwrap();
        migrate_scratchpad(&t.0).unwrap();
        assert!(!exists(&t.0.join(SCRATCHPAD_DIR)));
    }
    // Catches an old draft replacing one already moved, as another computer's move synced.
    #[test]
    fn migrating_never_overwrites_a_draft_already_there_and_keeps_both() {
        let t = Temp::new();
        fs::create_dir(t.0.join(DERIVED)).unwrap();
        fs::create_dir(t.0.join(SCRATCHPAD_DIR)).unwrap();
        fs::write(t.0.join(DERIVED).join("scratchpad.md"), "old").unwrap();
        fs::write(t.0.join(SCRATCHPAD_DIR).join("scratchpad_01.md"), "new").unwrap();
        migrate_scratchpad(&t.0).unwrap();
        assert_eq!(scratchpad_open_at(&t.0, 1).unwrap().text, "new");
        assert_eq!(
            fs::read_to_string(t.0.join(DERIVED).join("scratchpad.md")).unwrap(),
            "old"
        );
    }
    // Catches a note or folder written into `_scratchpad` through its 8.3 alias, where the list never
    // shows it.
    #[test]
    fn the_scratchpad_folder_is_not_reached_through_its_short_name() {
        let t = Temp::new();
        let dir = t.0.join(SCRATCHPAD_DIR);
        fs::create_dir(&dir).unwrap();
        let Some(alias) = short_alias(&dir) else {
            return;
        };
        assert!(create_folder_in(&t.0, &format!("{alias}/x")).is_err());
        assert!(recreate_note(&t.0, &format!("{alias}/a.md"), b"a").is_err());
        assert!(hold_folder(&t.0, Path::new(&alias)).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    }
    // Catches a migration interrupted after some drafts never finishing.
    #[test]
    fn an_interrupted_migration_finishes_on_the_next_run() {
        let t = Temp::new();
        fs::create_dir(t.0.join(DERIVED)).unwrap();
        fs::create_dir(t.0.join(SCRATCHPAD_DIR)).unwrap();
        // Pad 1 already moved; pad 2 not yet.
        fs::write(t.0.join(SCRATCHPAD_DIR).join("scratchpad_01.md"), "one").unwrap();
        fs::write(t.0.join(DERIVED).join("scratchpad-2.md"), "two").unwrap();
        migrate_scratchpad(&t.0).unwrap();
        assert_eq!(scratchpad_open_at(&t.0, 1).unwrap().text, "one");
        assert_eq!(scratchpad_open_at(&t.0, 2).unwrap().text, "two");
        assert!(!exists(&t.0.join(DERIVED).join("scratchpad-2.md")));
    }
    // Catches the Scratchpad's drafts showing up as notes or folders, or reachable by note commands.
    #[test]
    fn the_scratchpad_folder_is_never_listed_nor_reached_as_notes() {
        let t = Temp::new();
        scratchpad_save_in(&t.0, 1, "draft", "").unwrap();
        fs::create_dir_all(t.0.join("sub").join(SCRATCHPAD_DIR)).unwrap();
        fs::write(
            t.0.join("sub")
                .join(SCRATCHPAD_DIR)
                .join("scratchpad_01.md"),
            "note",
        )
        .unwrap();
        fs::write(t.0.join("a.md"), "").unwrap();
        let paths: Vec<_> = list(&t.0)
            .unwrap()
            .notes
            .into_iter()
            .map(|n| n.path)
            .collect();
        assert_eq!(paths, ["a.md", "sub/_scratchpad/scratchpad_01.md"]);
        assert_eq!(folders_in(&t.0).unwrap(), ["sub", "sub/_scratchpad"]);
        for path in [
            "_scratchpad/scratchpad_01.md",
            "_Scratchpad/scratchpad_01.md",
            "_scratchpad/new.md",
        ] {
            assert_eq!(checked(path, markdown).err(), Some(Error::InvalidPath));
        }
        assert!(checked("sub/_scratchpad/scratchpad_01.md", markdown).is_ok());
        assert_eq!(
            create_folder_in(&t.0, "_SCRATCHPAD"),
            Err(Error::InvalidFolderName)
        );
        let shown = |p: &str| shown_change(&t.0, &t.0.join(p));
        assert!(!shown("_scratchpad") && !shown("_scratchpad/scratchpad_01.md"));
        assert!(shown("sub/_scratchpad/scratchpad_01.md"));
    }
    // Catches an image only a Scratchpad draft shows being cleaned up as unused.
    #[test]
    fn an_image_only_a_scratchpad_draft_uses_stays_in_use() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("attachments")).unwrap();
        fs::write(t.0.join("attachments/map.png"), b"fixture").unwrap();
        scratchpad_save_in(&t.0, 1, "![Map](../attachments/map.png)", "").unwrap();
        assert!(unused_images_in(&t.0, None, None).unwrap().is_empty());
    }

    #[test]
    fn scratchpad_change_only_matches_the_scratchpad_folder_and_its_five_files() {
        let root = Path::new(
            r"C:
otes",
        );
        let change = |path: &str| scratchpad_change(root, &root.join(path));
        assert!(change("_scratchpad") && change("_SCRATCHPAD/SCRATCHPAD_01.MD"));
        for file in SCRATCHPAD_FILES {
            assert!(change(&format!("_scratchpad/{file}")), "{file}");
        }
        // Drafts an earlier version kept in `DERIVED`, which the next read moves out.
        for file in LEGACY_SCRATCHPAD_FILES {
            assert!(change(&format!(".docdock/{file}")), "{file}");
        }
        for path in [
            "_scratchpad/scratchpad_00.md",
            "_scratchpad/scratchpad_06.md",
            "_scratchpad/scratchpad_02.md.1-0.docdock-tmp",
            "_scratchpad/sub/scratchpad_01.md",
            "sub/_scratchpad/scratchpad_01.md",
            ".docdock/scratchpad_01.md",
            ".docdock/scratchpad-1.md",
            ".docdock/floating.json",
            ".docdock",
            "scratchpad_01.md",
            "scratchpad.md",
        ] {
            assert!(!change(path), "{path}");
        }
    }

    #[test]
    fn task_preferences_default_to_emoji_by_date_and_read_leniently() {
        let parsed: Settings = serde_json::from_str(
            r#"{"task_format":"dataview","task_grouping":"bogus","task_order":"position"}"#,
        )
        .unwrap();
        assert_eq!(parsed.task_format, TaskFormat::Dataview);
        assert_eq!(parsed.task_grouping, TaskGrouping::Date);
        assert_eq!(parsed.task_order, TaskOrder::Position);
        assert_eq!(Settings::default().task_format, TaskFormat::Emoji);
    }

    #[test]
    fn completed_task_view_defaults_and_reads_leniently() {
        for json in [
            r#"{}"#,
            r#"{"task_completed":"bogus"}"#,
            r#"{"task_completed":null}"#,
        ] {
            let settings: Settings = serde_json::from_str(json).unwrap();
            assert_eq!(settings.task_completed, TaskCompleted::Own);
        }
    }

    #[test]
    fn completed_task_view_round_trips_with_other_preferences() {
        let settings = Settings {
            task_completed: TaskCompleted::Each,
            task_order: TaskOrder::Position,
            ..Default::default()
        };
        let saved = serde_json::to_string(&settings).unwrap();
        let loaded: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.task_completed, TaskCompleted::Each);
        assert_eq!(loaded.task_order, TaskOrder::Position);
    }

    #[test]
    fn escape_clears_search_defaults_off() {
        let defaults: Settings = serde_json::from_str(r#"{}"#).unwrap();
        assert!(!defaults.escape_clears_search);
    }

    #[test]
    fn escape_clears_search_round_trip_preserves_other_settings() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"spelling_off":true,"note_search_suggestions":true}"#)
                .unwrap();
        settings.escape_clears_search = true;
        let saved = serde_json::to_string(&settings).unwrap();
        let loaded: Settings = serde_json::from_str(&saved).unwrap();
        assert!(loaded.escape_clears_search);
        assert!(loaded.note_search_suggestions);
        assert!(loaded.spelling_off);
    }

    #[test]
    fn tab_wheel_setting_defaults_to_modifier_and_reads_leniently() {
        assert_eq!(Settings::default().tab_wheel, TabWheelMode::Modifier);
        let parsed: Settings = serde_json::from_str(r#"{"tab_wheel":"bogus"}"#).unwrap();
        assert_eq!(parsed.tab_wheel, TabWheelMode::Modifier);
        let on: Settings = serde_json::from_str(r#"{"tab_wheel":"on"}"#).unwrap();
        assert_eq!(on.tab_wheel, TabWheelMode::On);
        let off: Settings = serde_json::from_str(r#"{"tab_wheel":"off"}"#).unwrap();
        assert_eq!(off.tab_wheel, TabWheelMode::Off);
    }

    #[test]
    fn link_destination_defaults_to_the_system_browser() {
        assert_eq!(
            Settings::default().link_destination,
            LinkDestination::System
        );
        let built_in: Settings = serde_json::from_str(r#"{"link_destination":"builtIn"}"#).unwrap();
        assert_eq!(built_in.link_destination, LinkDestination::BuiltIn);
    }

    #[test]
    fn scratchpad_refuses_junctions() {
        let t = Temp::new();
        let notes = t.0.join("notes");
        let outside = t.0.join("outside");
        fs::create_dir_all(&notes).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("scratchpad_01.md"), "secret").unwrap();
        assert!(mklink(&["/J"], &notes.join(SCRATCHPAD_DIR), &outside));
        assert!(scratchpad_open_at(&notes, 1).is_err());
        assert!(scratchpad_save_in(&notes, 1, "mine", "").is_err());
        assert_eq!(
            fs::read_to_string(outside.join("scratchpad_01.md")).unwrap(),
            "secret"
        );
    }

    // Catches an unreadable name dropping a space with its vault file, and an unreadable marker id
    // letting another folder at the same path, such as another vault, be adopted.
    #[test]
    fn an_unreadable_space_field_keeps_the_space_and_trusts_nothing() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, _) = two_spaces(&t, &a);
        let mut value = load_value(&settings);
        value["spaces"][0]["name"] = serde_json::json!(42);
        value["spaces"][0]["folder_id"] = serde_json::json!(42);
        value["spaces"][1]["folder_id"] = serde_json::Value::Null;
        value["spaces"][0]["vault_file"] = serde_json::json!("C:/v/vault.cryptomator");
        fs::write(&settings, serde_json::to_vec(&value).unwrap()).unwrap();
        let space = active(&settings);
        assert_eq!(
            (space.name.as_str(), space.folder.as_path()),
            ("a", a.as_path())
        );
        assert_eq!(space.vault_file.as_deref(), Some("C:/v/vault.cryptomator"));
        assert_eq!(
            space_root(&settings, Which::Active).err(),
            Some(Error::FolderUnrecognized)
        );
        assert_eq!(
            space_root(&settings, Which::Id(&load(&settings).spaces[1].id)).err(),
            Some(Error::FolderUnrecognized)
        );
    }
    // Catches a panel command issued on the folder before a choice acting in the folder after, and
    // a choice changing the folder while such a command is under way.
    #[test]
    fn a_panel_command_never_spans_a_folder_choice() {
        let _serial = deleting();
        let now = folder_choices();
        assert_eq!(
            issued(now.wrapping_sub(1)).err().map(|_| ()),
            Some(()),
            "a command issued before a choice is refused"
        );
        let under_way = issued(now).unwrap();
        assert!(ISSUED.try_write().is_err());
        drop(under_way);
        assert!(ISSUED.try_write().is_ok());
    }
    // Catches settings written before spaces losing their folder, id or vault file, or the space
    // they become changing id between reads before a save records it.
    #[test]
    fn single_folder_settings_become_the_first_space() {
        let t = Temp::new();
        let root = t.0.join("Notes");
        let id = new_folder_id();
        let vault = "C:/vault/vault.cryptomator";
        let settings = earlier_settings(
            &t,
            serde_json::json!({ "folder": root, "folder_id": id, "vault_file": vault }),
        );
        let first = load(&settings);
        assert_eq!(
            first.spaces,
            [Space {
                id: FIRST_SPACE.into(),
                name: "Notes".into(),
                folder: root,
                folder_id: Some(id),
                vault_file: Some(vault.into()),
            }]
        );
        assert_eq!(first.active_space_id.as_deref(), Some(FIRST_SPACE));
        assert_eq!(first.primary_space_id.as_deref(), Some(FIRST_SPACE));
        save(&settings, &first).unwrap();
        let value = load_value(&settings);
        for legacy in ["folder", "folder_id", "vault_file"] {
            assert!(value.get(legacy).is_none(), "{legacy}");
        }
        assert_eq!(load(&settings).spaces, first.spaces);
    }
    /// Settings with the spaces `a` (active and primary) and `b`, both chosen.
    fn two_spaces(t: &Temp, a: &Path) -> (PathBuf, PathBuf) {
        let settings = t.0.join("settings.json");
        let b = t.0.join("b");
        fs::create_dir_all(a).unwrap();
        fs::create_dir(&b).unwrap();
        choose_in(&settings, a.to_owned()).unwrap();
        add_space_in(&settings, b.clone()).unwrap();
        (settings, b)
    }
    fn activate_second(settings: &Path) {
        edit(settings, |s| {
            s.active_space_id = Some(s.spaces[1].id.clone());
            Ok(())
        })
        .unwrap();
    }
    // Catches the Scratchpad following the active space instead of staying in the primary one.
    #[test]
    fn the_scratchpad_stays_in_the_primary_space_while_another_is_active() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, b) = two_spaces(&t, &a);
        activate_second(&settings);
        assert_eq!(space_root(&settings, Which::Active).unwrap().path, b);
        let primary = space_root(&settings, Which::Primary).unwrap();
        assert_eq!(primary.path, a);
        scratchpad_save_in(&primary.real().unwrap(), 1, "draft", "").unwrap();
        assert!(exists(&a.join(SCRATCHPAD_DIR).join("scratchpad_01.md")));
        assert!(!exists(&b.join(SCRATCHPAD_DIR).join("scratchpad_01.md")));
    }
    // Catches a save of the text read from the primary space before a change landing in the new
    // primary's file, which it could create with the old space's text.
    #[test]
    fn a_scratchpad_save_from_the_primary_before_a_change_is_refused() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, b) = two_spaces(&t, &a);
        assert!(primary_root_in(&settings, Some(&a)).is_ok());
        edit(&settings, |s| {
            s.primary_space_id = Some(s.spaces[1].id.clone());
            Ok(())
        })
        .unwrap();
        assert_eq!(
            primary_root_in(&settings, Some(&a)).err(),
            Some(Error::FolderChanged)
        );
        assert_eq!(primary_root_in(&settings, Some(&b)).unwrap().path, b);
    }
    // Catches a locked or replaced primary space receiving the Scratchpad, or being created,
    // while another space is active (0009, 0017).
    #[test]
    fn a_locked_or_unrecognized_primary_space_refuses_the_scratchpad() {
        let t = Temp::new();
        let a = t.0.join("vault").join("notes");
        let (settings, _) = two_spaces(&t, &a);
        activate_second(&settings);
        fs::remove_dir_all(&a).unwrap();
        fs::create_dir(&a).unwrap();
        assert_eq!(
            space_root(&settings, Which::Primary).err(),
            Some(Error::FolderUnrecognized)
        );
        assert!(!exists(&a.join(DERIVED)));
        fs::remove_dir_all(t.0.join("vault")).unwrap();
        assert_eq!(
            space_root(&settings, Which::Primary).err(),
            Some(Error::FolderUnavailable)
        );
        assert!(!exists(&t.0.join("vault")));
        assert!(space_root(&settings, Which::Active).is_ok());
    }
    // Catches a new primary space left down the list instead of first.
    #[test]
    fn a_new_primary_space_goes_first() {
        let t = Temp::new();
        let (settings, _) = two_spaces(&t, &t.0.join("a"));
        let mut s = load(&settings);
        let second = s.spaces[1].id.clone();
        assert_eq!(set_primary_in(&mut s, &second), Ok(()));
        assert_eq!(s.spaces[0].id, second);
        assert_eq!(s.primary_space_id.as_deref(), Some(second.as_str()));
        assert_eq!(set_primary_in(&mut s, "nope"), Err(Error::UnknownSpace));
    }
    // Catches a removal touching the folder, or leaving no active or primary space behind.
    #[test]
    fn removing_a_space_keeps_its_folder_and_never_the_active_or_primary_one() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let mut s = load(&settings);
        let (first, second) = (s.spaces[0].id.clone(), s.spaces[1].id.clone());
        assert_eq!(remove_space_in(&mut s, &first), Err(Error::SpaceInUse));
        s.primary_space_id = Some(second.clone());
        assert_eq!(remove_space_in(&mut s, &second), Err(Error::SpaceInUse));
        s.primary_space_id = Some(first);
        assert_eq!(remove_space_in(&mut s, &second), Ok(()));
        assert_eq!(s.spaces.len(), 1);
        assert!(exists(&b.join(DERIVED).join(MARKER)));
    }
    // Catches the same folder becoming two spaces, which would share one Scratchpad and marker.
    #[test]
    fn a_folder_already_a_space_is_not_added_again() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let upper = PathBuf::from(b.to_string_lossy().to_uppercase());
        assert_eq!(add_space_in(&settings, upper), Err(Error::SpaceExists));
        assert_eq!(load(&settings).spaces.len(), 2);
    }

    fn other_space<'a>(answer: &'a OtherSpaces, folder: &str) -> Option<&'a SpaceNotes> {
        answer
            .spaces
            .iter()
            .find(|space| space.space_name == folder)
    }
    // Catches cross-space search reading the active space, which the index already covers, or
    // leaving a note out that the active space's search would find.
    #[test]
    fn other_spaces_search_reads_every_other_space_but_never_the_active_one() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, b) = two_spaces(&t, &a);
        fs::write(a.join("active.md"), "active text").unwrap();
        fs::create_dir(b.join("sub")).unwrap();
        fs::write(b.join("sub").join("other.md"), "other text").unwrap();
        let answer = search_other_spaces_in(&settings);
        assert!(other_space(&answer, "a").is_none());
        assert!(answer.skipped.is_empty());
        let notes = &other_space(&answer, "b").unwrap().notes;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].path, "sub/other.md");
        assert_eq!(notes[0].text.as_deref(), Some("other text"));
    }
    // Catches trusting the primary space while another is active invalidating the active
    // folder's work, such as a watcher's rename its post-its follow, and the space checked
    // outside the locks.
    #[test]
    fn trusting_a_primary_that_is_not_active_is_no_choice() {
        let _serial = deleting();
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, b) = two_spaces(&t, &a);
        fs::remove_dir_all(&b).unwrap();
        fs::create_dir(&b).unwrap();
        let second = load(&settings).spaces[1].id.clone();
        assert_eq!(
            accept_in(&settings, &second),
            Err(Error::FolderChanged),
            "not the primary space"
        );
        edit(&settings, |s| {
            s.primary_space_id = Some(second.clone());
            Ok(())
        })
        .unwrap();
        let before = folder_choices();
        accept_in(&settings, &second).unwrap();
        assert_eq!(folder_choices(), before);
        assert!(space_root(&settings, Which::Id(&second)).is_ok());
    }
    // Catches a folder copied with its `.docdock` becoming a second space that passes as the first
    // in every identity check.
    #[test]
    fn a_folder_carrying_another_space_marker_is_not_added() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, _) = two_spaces(&t, &a);
        let copy = t.0.join("copy");
        fs::create_dir_all(copy.join(DERIVED)).unwrap();
        fs::copy(
            a.join(DERIVED).join(MARKER),
            copy.join(DERIVED).join(MARKER),
        )
        .unwrap();
        assert_eq!(add_space_in(&settings, copy), Err(Error::SpaceExists));
        assert_eq!(load(&settings).spaces.len(), 2);
    }
    // Catches the first search of a space recorded before markers leaving it out, as still_there
    // read the settings from before the search recorded its marker.
    #[test]
    fn a_space_whose_marker_a_search_adopts_is_searched() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        fs::write(b.join("other.md"), "other text").unwrap();
        edit(&settings, |s| {
            s.spaces[1].folder_id = None;
            Ok(())
        })
        .unwrap();
        let answer = search_other_spaces_in(&settings);
        assert!(answer.skipped.is_empty());
        assert!(other_space(&answer, "b").is_some());
    }
    // Catches trusting a space whose folder now holds another space's marker, as a junction to
    // it, making two spaces write to one folder; and its adoption, for settings before markers.
    #[test]
    fn a_folder_holding_another_space_marker_is_never_recorded() {
        let t = Temp::new();
        let a = t.0.join("a");
        let (settings, b) = two_spaces(&t, &a);
        fs::remove_dir_all(&b).unwrap();
        fs::create_dir_all(b.join(DERIVED)).unwrap();
        fs::copy(a.join(DERIVED).join(MARKER), b.join(DERIVED).join(MARKER)).unwrap();
        let second = load(&settings).spaces[1].id.clone();
        assert_eq!(
            recognize_in(&settings, &second, &b),
            Err(Error::SpaceExists)
        );
        edit(&settings, |s| {
            s.spaces[1].folder_id = None;
            Ok(())
        })
        .unwrap();
        assert_eq!(
            space_root(&settings, Which::Id(&second)).err(),
            Some(Error::FolderUnrecognized)
        );
        assert_eq!(load(&settings).spaces[1].folder_id, None);
    }
    // Catches a hung read of one folder, such as the space before a switch on a share, holding up
    // a move in another, and a move not waiting for the reads of its own folder.
    #[test]
    fn a_move_waits_only_for_reads_of_its_own_folder() {
        let t = Temp::new();
        let (a, b) = (t.0.join("a"), t.0.join("b"));
        fs::create_dir_all(a.join("sub")).unwrap();
        fs::create_dir_all(&b).unwrap();
        let held = reading(&a);
        drop(writing(&b.join("note.md")));
        let (done, finished) = std::sync::mpsc::channel();
        let inside = a.join("sub");
        let mover = thread::spawn(move || {
            drop(writing(&inside));
            done.send(()).unwrap();
        });
        assert!(finished.recv_timeout(Duration::from_millis(100)).is_err());
        drop(held);
        finished.recv_timeout(Duration::from_secs(5)).unwrap();
        mover.join().unwrap();
    }
    // Catches a space whose vault locked once read, leaving a readable empty mount folder, being
    // answered as searched.
    #[test]
    fn a_space_whose_marker_changed_once_read_is_not_searched() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let mut answer = search_other_spaces_in(&settings);
        assert!(other_space(&answer, "b").is_some());
        fs::remove_dir_all(b.join(DERIVED)).unwrap();
        still_there(&load(&settings), &mut answer);
        assert!(answer.spaces.is_empty());
        assert_eq!(answer.skipped[0].reason, Availability::Unavailable);
    }
    // Catches the notes of a space that locked once read, while other spaces were still read,
    // reaching the UI after it locked.
    #[test]
    fn a_space_that_left_once_read_is_answered_as_not_searched() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        fs::write(b.join("other.md"), "other text").unwrap();
        let mut answer = search_other_spaces_in(&settings);
        assert!(other_space(&answer, "b").is_some());
        fs::remove_dir_all(&b).unwrap();
        still_there(&load(&settings), &mut answer);
        assert!(answer.spaces.is_empty());
        assert_eq!(answer.skipped.len(), 1);
        assert_eq!(answer.skipped[0].reason, Availability::Unavailable);
    }
    // Catches a locked, replaced or deleted space being read or created by a search (0009, 0017).
    #[test]
    fn other_spaces_search_skips_unavailable_missing_and_unrecognized_spaces_without_creating_them()
    {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let missing = t.0.join("missing");
        let locked = t.0.join("vault").join("notes");
        for folder in [&missing, &locked] {
            fs::create_dir_all(folder).unwrap();
            add_space_in(&settings, folder.clone()).unwrap();
        }
        fs::remove_dir_all(&missing).unwrap();
        fs::remove_dir_all(t.0.join("vault")).unwrap();
        // Another folder at b's path, as a locked vault's mount point can show.
        fs::remove_dir_all(&b).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(b.join("plain.md"), "old plaintext").unwrap();
        let answer = search_other_spaces_in(&settings);
        assert!(answer.spaces.is_empty());
        let reasons: Vec<_> = answer
            .skipped
            .iter()
            .map(|space| (space.space_name.as_str(), space.reason))
            .collect();
        assert_eq!(
            reasons,
            [
                ("b", Availability::Unrecognized),
                ("missing", Availability::Missing),
                ("notes", Availability::Unavailable),
            ]
        );
        assert!(!exists(&missing));
        assert!(!exists(&t.0.join("vault")));
        assert!(!exists(&b.join(DERIVED)));
    }
    // Catches a space's notes kept in memory after its folder was replaced, as by the empty folder
    // a locked vault leaves at its mount point, or after the space was removed (0009).
    #[test]
    fn a_kept_space_holds_only_while_its_folder_has_the_marker_and_the_space_is_recorded() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let space = load(&settings).spaces[1].clone();
        let id = space.folder_id.clone().unwrap();
        assert!(cached_holds_in(&settings, &space.id, &id));
        assert!(!cached_holds_in(&settings, &space.id, "another"));
        fs::remove_dir_all(&b).unwrap();
        fs::create_dir(&b).unwrap();
        assert!(!cached_holds_in(&settings, &space.id, &id));
        assert!(!exists(&b.join(DERIVED)));
        let mut s = load(&settings);
        remove_space_in(&mut s, &space.id).unwrap();
        assert!(recorded_folder(&s, &space.id, &id).is_none());
    }
    // Catches an oversize note reaching the UI whole, or hiding the rest of its space.
    #[test]
    fn other_spaces_search_leaves_out_the_text_of_an_oversize_note_as_the_active_space_does() {
        let t = Temp::new();
        let (settings, b) = two_spaces(&t, &t.0.join("a"));
        let large = vec![b'x'; MAX_NOTE_BYTES as usize + 1];
        fs::write(b.join("large.md"), large).unwrap();
        fs::write(b.join("small.md"), "small").unwrap();
        let answer = search_other_spaces_in(&settings);
        let notes = &other_space(&answer, "b").unwrap().notes;
        let texts: Vec<_> = notes
            .iter()
            .map(|note| (note.path.as_str(), note.text.as_deref()))
            .collect();
        assert_eq!(texts, [("large.md", None), ("small.md", Some("small"))]);
    }
}
