//! Errors the UI receives. Each serializes as `{ "code": "<variant>", ...fields }` and the UI
//! translates it by code; `detail` carries the operating system's message, already in its language.

use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Error {
    /// A failure without a specific code, such as an operating system error.
    Unexpected {
        detail: String,
    },
    NoFolder,
    /// The folder's volume, share or a folder above it is gone: a locked vault, an unplugged drive.
    FolderUnavailable,
    /// The folder above the notes folder is there, but the notes folder is not.
    FolderMissing,
    /// A folder is at the path but it is not the one chosen: its identity marker is absent or another.
    FolderUnrecognized,
    InvalidPath,
    /// No space has the id given: removed meanwhile, as from another Preferences action.
    UnknownSpace,
    /// The active or primary space cannot be removed; another must take its place first.
    SpaceInUse,
    /// The folder chosen for a new space is already a space's.
    SpaceExists,
    InvalidVaultFile,
    VaultFileMissing,
    OutsideFolder,
    TooLarge {
        size_mb: u64,
        limit_mb: u64,
    },
    NotUtf8,
    InvalidCsv,
    UnsupportedImage,
    ImageTooLarge {
        limit_mb: u64,
    },
    AttachmentFolderUnsafe,
    /// The page did not answer a screenshot in time, changed meanwhile, or answered something else.
    CaptureFailed,
    /// Another notes folder was chosen while a capture was pending; nothing was saved.
    FolderChanged,
    /// The selection came from a different notes folder.
    ImagesFolderChanged,
    /// A capture's note could not be created; its image stayed in the attachments folder at `path`.
    ImageKept {
        path: String,
    },
    SaveFailed {
        detail: String,
    },
    /// The save failed and the previous version could not return to the note's name.
    PreviousKept {
        path: String,
        detail: String,
    },
    /// The note changed outside the app and its external version could not return to the note's name.
    ExternalKept {
        path: String,
        detail: String,
    },
    /// As `ExternalKept`, and the saved text also stayed on disk under another name.
    ExternalAndOursKept {
        external: String,
        ours: String,
        detail: String,
    },
    /// The note changed outside the app while saving; the external version is back at the note and the
    /// saved text stayed under another name.
    OursKept {
        path: String,
    },
    /// `_pinned.md` kept changing outside the app while an edit was applied; nothing was written.
    PinnedChanged,
    /// The new name is taken, or the note changed since it was read; nothing moved.
    RenameConflict,
    /// A note inside the folder is being edited, in the panel or a post-it; nothing moved.
    FolderEditing,
    /// The note is being edited, in the panel or a post-it; nothing was written.
    NoteEditing,
    /// The Scratchpad floats in its own window, which alone saves it (decision 0023).
    ScratchpadFloating,
    /// A note or folder deleted from inside the folder can still come back with Undo, which needs it
    /// where it was; nothing moved.
    FolderUndoPending,
    /// Undo of a move: the item is no longer at the path the move left it, or another took that path
    /// since; nothing moved.
    MovedSince,
    /// A folder name Windows would not keep as typed, a hidden one, or one that leaves the folder.
    InvalidFolderName,
    /// A file, not a folder, already has the name `name`.
    FolderNameTaken {
        name: String,
    },
    /// The note was renamed or moved to `path`, but its pinned items still point at the old path.
    PinnedNotRenamed {
        path: String,
    },
    DeleteFailed {
        detail: String,
    },
    /// Emptying the trash stopped; what remains stays in the trash.
    EmptyFailed {
        detail: String,
    },
    /// The note or folder is deleted, but its pinned items still point at it. The fields as in
    /// `notes::Removal`.
    PinnedNotRemoved {
        undo: bool,
        trash: Option<String>,
        images: usize,
    },
    /// The panel closed since the delete, or it was already undone.
    UndoUnavailable,
    /// The item is no longer in the notes folder's own trash: restored, emptied or purged meanwhile,
    /// perhaps on another computer.
    TrashItemMissing,
    /// A file took the deleted note's or folder's name; nothing moved and Undo stays possible.
    RestoreTaken {
        path: String,
    },
    /// The note is back, but its pinned items are not.
    PinnedNotRestored,
    /// The item is back at `path`, but `images`, `count` paths joined with ", ", could not return to
    /// their paths: they stay in the notes folder's own trash, as one entry.
    ImagesLeftInTrash {
        path: String,
        images: String,
        count: usize,
    },
    InvalidUrl {
        detail: String,
    },
    SearchPathInvalid,
    UrlNotAllowed {
        url: String,
    },
    LinkNotAllowed,
    /// The page did not answer in time, was navigating or answered something unexpected.
    PageNotRead,
    /// The page has no article text to read.
    NoArticle,
    /// A shortcut key needs Ctrl, Alt or Win.
    ShortcutModifierRequired,
    /// Ctrl+Alt with a character key is AltGr on layouts such as ABNT2.
    ShortcutAltGr,
    /// A key a shortcut cannot use, such as one whose name depends on the keyboard layout.
    ShortcutKeyUnsupported,
    /// `max` floating windows are open already.
    FloatingLimit {
        max: usize,
    },
    /// `.docdock/floating.json` was written by another version of DocDock; it stays as it is.
    FloatingVersion,
    /// Registration failed, usually because another app holds `shortcut`; the previous one stays.
    ShortcutTaken {
        shortcut: String,
    },
}

impl Error {
    pub fn unexpected(detail: impl std::fmt::Display) -> Self {
        Self::Unexpected {
            detail: detail.to_string(),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::unexpected(error)
    }
}

impl From<tauri::Error> for Error {
    fn from(error: tauri::Error) -> Self {
        Self::unexpected(error)
    }
}
