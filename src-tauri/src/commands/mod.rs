//! Commands exposed to the UI. Keep them thin: logic belongs in domain modules.

use std::sync::mpsc::Sender;

use serde::Serialize;
use tauri::{AppHandle, State, UriSchemeContext, UriSchemeResponder, Wry, http};

use crate::dock::Request;
use crate::error::Error;
use crate::i18n::Locale;
use crate::platform::browser::Revision;
use crate::web;

/// The vault commands act on the space `space`, or the active one without it.
#[tauri::command(async)]
pub fn vault_file(app: AppHandle, space: Option<String>) -> Result<Option<String>, Error> {
    crate::notes::vault_file(&app, space.as_deref())
}
#[tauri::command(async)]
pub fn vault_choose(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    space: Option<String>,
) -> Result<Option<String>, Error> {
    crate::notes::choose_vault_file(&app, &requests, space.as_deref())
}
#[tauri::command(async)]
pub fn vault_clear(app: AppHandle, space: Option<String>) -> Result<(), Error> {
    crate::notes::clear_vault_file(&app, space.as_deref())
}
#[tauri::command(async)]
pub fn vault_unlock(app: AppHandle, space: Option<String>) -> Result<(), Error> {
    crate::notes::unlock_vault(&app, space.as_deref())
}

#[tauri::command(async)]
pub fn spaces_list(app: AppHandle) -> Result<crate::notes::Spaces, Error> {
    crate::notes::spaces(&app)
}
#[tauri::command(async)]
pub fn spaces_add(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
) -> Result<crate::notes::Spaces, Error> {
    crate::notes::add_space(&app, &requests)
}
#[tauri::command(async)]
pub fn spaces_rename(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<crate::notes::Spaces, Error> {
    crate::notes::rename_space(&app, &id, &name)
}
#[tauri::command(async)]
pub fn spaces_move(
    app: AppHandle,
    id: String,
    index: usize,
) -> Result<crate::notes::Spaces, Error> {
    crate::notes::move_space(&app, &id, index)
}
#[tauri::command(async)]
pub fn spaces_remove(app: AppHandle, id: String) -> Result<crate::notes::Spaces, Error> {
    crate::notes::remove_space(&app, &id)
}
#[tauri::command(async)]
pub fn spaces_set_primary(app: AppHandle, id: String) -> Result<crate::notes::Spaces, Error> {
    let spaces = crate::notes::set_primary_space(&app, &id);
    crate::floating::scratchpad_changed();
    spaces
}
/// `async`: looking at an offline share can take seconds.
#[tauri::command(async)]
pub fn spaces_has_scratchpad(app: AppHandle, id: String) -> Result<Option<bool>, Error> {
    crate::notes::space_has_scratchpad(&app, &id)
}
/// Reads the notes of every other available, recognized space for one search; `async`, as reading
/// a large or offline space can take seconds.
#[tauri::command(async)]
pub fn notes_search_other_spaces(app: AppHandle) -> Result<crate::notes::OtherSpaces, Error> {
    crate::notes::search_other_spaces(&app)
}
/// The spaces whose notes the UI keeps in memory while another is active: Rust looks at each folder
/// from now on and emits `space-cache-gone` for one no longer there.
#[tauri::command]
pub fn spaces_cached(app: AppHandle, cached: Vec<crate::watch::Cached>) {
    crate::watch::set_cached(&app, cached);
}
/// Switches the active space as choosing its folder would; the UI leaves editors first, as for
/// `notes_choose`.
#[tauri::command(async)]
pub fn spaces_switch(app: AppHandle, id: String) -> Result<Option<crate::notes::Folder>, Error> {
    crate::notes::switch_space(&app, &id)
}

#[tauri::command]
pub fn app_locale(locale: State<'_, Locale>) -> Locale {
    *locale
}

#[tauri::command]
pub fn app_theme(app: AppHandle) -> crate::notes::Theme {
    crate::notes::theme(&app)
}
#[tauri::command]
pub fn app_set_theme(app: AppHandle, theme: crate::notes::Theme) -> Result<(), Error> {
    crate::notes::set_theme(&app, theme)
}

#[tauri::command]
pub fn app_autostart() -> Result<bool, Error> {
    crate::tray::autostart_enabled()
}

#[tauri::command]
pub fn app_set_autostart(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::tray::select_autostart(&app, enabled)
}

/// Synchronous on purpose: registering hotkeys runs on the main thread.
#[tauri::command]
pub fn shortcut_record(app: AppHandle, recording: bool) -> crate::shortcut::Status {
    crate::shortcut::record(&app, recording)
}
#[tauri::command]
pub fn shortcut_set(
    app: AppHandle,
    combination: crate::shortcut::Combination,
) -> Result<crate::shortcut::Status, Error> {
    crate::shortcut::change(&app, combination)
}

fn send(requests: State<'_, Sender<Request>>, request: Request) {
    // This only fails if the panel thread has stopped, in which case the UI cannot help.
    let _ = requests.send(request);
}

#[tauri::command]
pub fn panel_activate(requests: State<'_, Sender<Request>>) {
    send(requests, Request::Activate);
}

#[tauri::command]
pub fn panel_set_pinned(requests: State<'_, Sender<Request>>, pinned: bool) {
    send(requests, Request::SetPinned(pinned));
}

#[tauri::command]
pub fn panel_close(requests: State<'_, Sender<Request>>) {
    send(requests, Request::Close);
}

#[tauri::command]
pub fn panel_set_side(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    side: crate::dock::Side,
) -> Result<(), Error> {
    crate::tray::select_side(&app, side, &requests)
}

#[tauri::command]
pub fn panel_resize(requests: State<'_, Sender<Request>>, width: Option<u32>, done: bool) {
    send(requests, Request::Resize { width, done });
}

/// What the UI needs to draw the edge tab and tell a click on it from a drag.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct TabShape {
    #[serde(flatten)]
    size: crate::handle::Logical,
    /// The system drag tolerance each way, in physical pixels.
    drag: [i32; 2],
}

#[tauri::command]
pub fn panel_tab_shape() -> TabShape {
    let drag = crate::platform::drag_tolerance();
    TabShape {
        size: crate::dock::handle_tuning().tab,
        drag: [drag.x, drag.y],
    }
}

/// The edge tab the UI draws was clicked: pressed and released on it without dragging.
#[tauri::command]
pub fn panel_tab(requests: State<'_, Sender<Request>>) {
    send(requests, Request::Tab);
}

/// Asynchronous because creating a window in a synchronous command hangs on Windows.
#[tauri::command]
pub async fn web_open(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    url: String,
) -> Result<(), Error> {
    web::open(&app, &requests, &url)
}

#[tauri::command]
pub fn web_set_visible(requests: State<'_, Sender<Request>>, visible: bool) {
    send(requests, Request::SetWebVisible(visible));
}

#[tauri::command]
pub fn web_history(app: AppHandle, back: bool) -> Result<(), Error> {
    web::history(&app, back)
}

/// Waits on a blocking-pool thread while the WebView2 UI thread runs the selection script, so a
/// hung page holds neither the main thread nor an async runtime worker that other commands need.
#[tauri::command]
pub async fn web_selection(app: AppHandle) -> Result<Option<web::PageSelection>, Error> {
    tauri::async_runtime::spawn_blocking(move || web::selection(&app))
        .await
        .map_err(Error::unexpected)?
}

/// A screenshot of the shown page, `full` or its visible area, if it is still at the revision
/// `page` the menu item was chosen on; waits off the async runtime as `web_selection` does. Raw
/// bytes avoid expanding the image into JSON numbers: a little-endian `u32` gives the length of a
/// JSON object with the page's `url`, `title`, whether it was `clipped` to the size limits, the
/// on-screen epoch `shown` for `web_capture_shown`, and the notes `folder` and `folderId` it started
/// in, which `notes_create_with_image` requires; the image follows it.
#[tauri::command]
pub async fn web_capture(
    app: AppHandle,
    full: bool,
    page: Revision,
) -> Result<tauri::ipc::Response, Error> {
    let (capture, (folder, folder_id)) = tauri::async_runtime::spawn_blocking(move || {
        let folder = crate::notes::capture_folder(&app)?;
        web::capture(&app, full, page).map(|capture| (capture, folder))
    })
    .await
    .map_err(Error::unexpected)??;
    let page = serde_json::json!({
        "url": capture.url, "title": capture.title, "clipped": capture.clipped,
        "shown": capture.shown, "folder": folder, "folderId": folder_id,
    })
    .to_string();
    let length = u32::try_from(page.len()).map_err(Error::unexpected)?;
    let mut body = Vec::with_capacity(4 + page.len() + capture.image.len());
    body.extend(length.to_le_bytes());
    body.extend(page.as_bytes());
    body.extend(capture.image);
    Ok(tauri::ipc::Response::new(body))
}

/// Whether the panel still shows the page a capture started on, so its note may open in the editor.
#[tauri::command]
pub fn web_capture_shown(page: Revision, shown: u64) -> bool {
    web::capture_shown(page, shown)
}

#[tauri::command]
pub fn web_offer_capture(offered: bool) {
    web::offer_capture(offered);
}

/// The shown page's article for the reader view; waits off the async runtime as `web_selection`
/// does, and extraction runs there too.
#[tauri::command]
pub async fn web_reader(app: AppHandle) -> Result<Option<crate::reader::Article>, Error> {
    tauri::async_runtime::spawn_blocking(move || crate::reader::read(&app))
        .await
        .map_err(Error::unexpected)?
}

/// Copy and cut in the UI write through here, never through the browser, so the text stays out of
/// clipboard history and cloud clipboard. Off the main thread: opening the clipboard may wait for
/// another app to close it.
#[tauri::command]
pub async fn clipboard_write(window: tauri::WebviewWindow, text: String) -> Result<(), Error> {
    let owner = window.hwnd()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || crate::platform::write_private_text(owner, &text))
        .await
        .map_err(Error::unexpected)?
        .map_err(Error::unexpected)
}
#[tauri::command(async)]
pub fn clipboard_snapshot(
    clipboard: State<'_, crate::clipboard::ClipboardService>,
) -> Result<crate::platform::ClipboardSnapshot, Error> {
    clipboard.snapshot()
}
#[tauri::command(async)]
pub fn clipboard_restore_item(
    clipboard: State<'_, crate::clipboard::ClipboardService>,
    id: String,
) -> Result<bool, Error> {
    clipboard.restore_item(id)
}
#[tauri::command(async)]
pub fn clipboard_delete_item(
    clipboard: State<'_, crate::clipboard::ClipboardService>,
    id: String,
) -> Result<bool, Error> {
    clipboard.delete_item(id)
}
#[tauri::command]
pub fn clipboard_open_settings(app: AppHandle) -> Result<(), Error> {
    crate::clipboard::open_settings(&app)
}

/// `async`: looking at an offline share can take seconds.
#[tauri::command(async)]
pub fn notes_folder(app: AppHandle) -> Result<Option<crate::notes::Folder>, Error> {
    crate::notes::folder(&app)
}
#[tauri::command]
pub async fn notes_choose(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
) -> Result<Option<crate::notes::Folder>, Error> {
    crate::notes::choose(&app, &requests)
}
#[tauri::command(async)]
pub fn notes_trust(app: AppHandle, space: String) -> Result<Option<crate::notes::Folder>, Error> {
    crate::notes::trust(&app, &space)
}
/// The notes, and the subfolders left out because they could not be read, for a discreet notice.
#[tauri::command(async)]
pub fn notes_list(app: AppHandle) -> Result<crate::notes::Listing, Error> {
    crate::notes::list_for(&app)
}
/// `async` moves reading and sanitization off the main thread.
#[tauri::command(async)]
pub fn notes_open(app: AppHandle, path: String) -> Result<crate::notes::OpenNote, Error> {
    crate::notes::open(&app, &path)
}
/// Many notes in one call for the search index; unreadable ones are left out.
#[tauri::command(async)]
pub fn notes_texts(
    app: AppHandle,
    paths: Vec<String>,
) -> Result<Vec<crate::notes::NoteText>, Error> {
    crate::notes::texts(&app, &paths)
}
/// The token of the notes folder now, taken before a move for its link rewrites in other notes.
#[tauri::command(async)]
pub fn notes_folder_token(app: AppHandle) -> Result<String, Error> {
    crate::notes::referrers::token(&app)
}
/// The notes that mention any of `names`, for rewriting the links to a moved note or folder, only in
/// the folder the token `folder` names; `async` keeps the scan of the whole folder off the main thread.
#[tauri::command(async)]
pub fn notes_referrers(
    app: AppHandle,
    folder: String,
    names: Vec<String>,
) -> Result<crate::notes::referrers::Referrers, Error> {
    crate::notes::referrers::referrers(&app, &folder, &names)
}
/// The texts of `paths` in the folder the token `folder` names, for an Undo of link rewrites.
#[tauri::command(async)]
pub fn notes_link_texts(
    app: AppHandle,
    folder: String,
    paths: Vec<String>,
) -> Result<Vec<crate::notes::referrers::Referrer>, Error> {
    crate::notes::referrers::link_texts(&app, &folder, &paths)
}
/// Writes the link rewrites of `changes` in the notes folder the token `folder` names, skipping notes
/// an editor holds; `async` keeps file I/O off the main thread.
#[tauri::command(async)]
pub fn notes_rewrite_links(
    app: AppHandle,
    folder: String,
    changes: Vec<crate::notes::referrers::LinkChange>,
) -> Result<Vec<crate::notes::referrers::Rewritten>, Error> {
    crate::notes::referrers::rewrite_links(&app, &folder, changes)
}
/// `async` keeps file I/O off the main thread.
#[tauri::command(async)]
pub fn notes_save(
    app: AppHandle,
    chosen: u64,
    path: String,
    content: String,
    base: String,
) -> Result<crate::notes::Saved, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::save_note(&app, &path, &content, &base)
}
/// Explicit timestamp backfill, off the main thread; dry runs count without writing.
#[tauri::command(async)]
pub fn notes_backfill_dates(
    app: AppHandle,
    chosen: u64,
    path: Option<String>,
    prefix: Option<String>,
    dry_run: Option<bool>,
) -> Result<crate::notes::backfill::Report, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::backfill::run(
        &app,
        path.as_deref(),
        prefix.as_deref(),
        dry_run.unwrap_or(false),
    )
}

/// As `notes_save`, but a note that is gone answers a conflict instead of being recreated.
#[tauri::command(async)]
pub fn notes_rewrite(
    app: AppHandle,
    chosen: u64,
    path: String,
    content: String,
    base: String,
) -> Result<crate::notes::Saved, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::rewrite_note(&app, &path, &content, &base)
}
/// As `notes_rewrite`, refused while the note is edited in the panel or a post-it (the Tasks tab).
#[tauri::command(async)]
pub fn notes_rewrite_unedited(
    app: AppHandle,
    chosen: u64,
    path: String,
    content: String,
    base: String,
) -> Result<crate::notes::Saved, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::rewrite_unedited(&app, &path, &content, &base)
}
/// `title` is the note's old and new title, for the link text of its pinned items.
#[tauri::command(async)]
pub fn notes_rename(
    app: AppHandle,
    chosen: u64,
    from: String,
    to: String,
    base: String,
    title: (String, String),
) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::rename_note(&app, &from, &to, &base, (&title.0, &title.1))
}
/// Moves a note to `to`, in another folder, as `notes_rename` does. Answers the note's identity, for
/// its Undo; `undo`, the identity answered by the move this takes back, which also creates the folder
/// again if it is gone.
#[tauri::command(async)]
pub fn notes_move(
    app: AppHandle,
    chosen: u64,
    from: String,
    to: String,
    base: String,
    undo: Option<String>,
) -> Result<Option<String>, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::move_note(&app, &from, &to, &base, undo.as_deref())
}
/// Moves a note into `_archived/`, keeping its folders, and removes its pinned items (decision 0016).
/// Answers its identity, as `notes_move` does.
#[tauri::command(async)]
pub fn notes_archive(
    app: AppHandle,
    chosen: u64,
    from: String,
    to: String,
    base: String,
) -> Result<Option<String>, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::archive::archive(&app, &from, &to, &base)
}
/// Moves an archived note back out of `_archived/`; as Undo, with `undo` as for `notes_move`, its
/// pinned items return.
#[tauri::command(async)]
pub fn notes_unarchive(
    app: AppHandle,
    chosen: u64,
    from: String,
    to: String,
    base: String,
    undo: Option<String>,
) -> Result<Option<String>, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::archive::unarchive(&app, &from, &to, &base, undo.as_deref())
}
#[tauri::command(async)]
pub fn notes_folders(app: AppHandle) -> Result<Vec<crate::notes::FolderEntry>, Error> {
    crate::notes::folders(&app)
}
#[tauri::command(async)]
pub fn notes_create_folder(app: AppHandle, chosen: u64, path: String) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::create_folder(&app, &path)
}
/// Moves the folder `from` with everything in it to `to`, a new name in another existing folder, as
/// `notes_move` does a note; `undo`, the identity answered by the move this takes back. Answers the
/// folder's identity, for its Undo.
#[tauri::command(async)]
pub fn notes_move_folder(
    app: AppHandle,
    chosen: u64,
    from: String,
    to: String,
    undo: Option<String>,
) -> Result<Option<String>, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::folder_move::move_folder(&app, &from, &to, undo.as_deref())
}
/// Selects an item in its parent folder in File Explorer, off the UI thread.
#[tauri::command(async)]
pub fn notes_reveal(app: AppHandle, chosen: u64, path: String, folder: bool) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::reveal(&app, &path, folder)
}

/// Deletes a folder and everything in it at once, as `notes_delete` does a note.
#[tauri::command(async)]
pub fn notes_delete_folder(
    app: AppHandle,
    chosen: u64,
    path: String,
) -> Result<crate::notes::Removal, Error> {
    crate::notes::warm_bin(&app);
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::delete_folder(&app, &path)
}
/// Moves a note to the Recycle Bin, or to the notes folder's own trash where the Recycle Bin cannot
/// take it, and answers how it can come back.
#[tauri::command(async)]
pub fn notes_delete(
    app: AppHandle,
    chosen: u64,
    path: String,
) -> Result<crate::notes::Removal, Error> {
    crate::notes::warm_bin(&app);
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::delete_note(&app, &path)
}
#[tauri::command(async)]
pub fn notes_undo_delete(app: AppHandle, chosen: u64, path: String) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::undo_delete(&app, &path)
}
/// After the panel hid, ending `session`, and the editor it left saved: the images of the notes
/// deleted in that session and before follow them.
#[tauri::command(async)]
pub fn notes_send_pending(app: AppHandle, session: u64) -> Result<(), Error> {
    if crate::notes::send_pending(&app, session)? {
        crate::watch::notify(&app);
    }
    Ok(())
}
#[tauri::command(async)]
pub fn notes_trash(app: AppHandle) -> Result<Vec<crate::trash::Item>, Error> {
    crate::notes::trash_items(&app)
}
/// Answers the path the item took. The notes list hears of it as of any change.
#[tauri::command(async)]
pub fn notes_trash_restore(
    app: AppHandle,
    chosen: u64,
    id: String,
    undo: bool,
) -> Result<String, Error> {
    let _issued = crate::notes::issued(chosen)?;
    let restored = crate::notes::restore_trashed(&app, &id, undo);
    if !matches!(restored, Err(Error::TrashItemMissing)) {
        crate::watch::notify(&app);
    }
    restored
}
#[tauri::command(async)]
pub fn notes_trash_empty(app: AppHandle, chosen: u64, ids: Vec<String>) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::empty_trash(&app, &ids)
}
#[tauri::command(async)]
pub fn notes_unused_images(app: AppHandle) -> Result<crate::notes::UnusedImages, Error> {
    crate::notes::unused_images(&app)
}
#[tauri::command(async)]
pub fn notes_recycle_images(
    app: AppHandle,
    chosen: u64,
    folder_id: String,
    paths: Vec<String>,
) -> Result<(), Error> {
    // Asked before `issued`, as for deletes: a slow shell must not hold a switch.
    crate::notes::warm_bin(&app);
    let _issued = crate::notes::issued(chosen)?;
    let result = crate::notes::recycle_images(&app, &folder_id, &paths);
    // A batch can move some images before a later move fails.
    crate::watch::notify(&app);
    result
}
/// A raw IPC body's bytes. After one failed IPC request Tauri sends every later one as JSON for the
/// rest of the page's life, bytes then arriving as an array of numbers: those are taken as well.
fn body_bytes(body: &tauri::ipc::InvokeBody) -> Result<std::borrow::Cow<'_, [u8]>, Error> {
    match body {
        tauri::ipc::InvokeBody::Raw(bytes) => Ok(bytes.into()),
        // Bounded before copying: an image with a note never comes near twice the image limit.
        tauri::ipc::InvokeBody::Json(serde_json::Value::Array(values))
            if values.len() > 2 * crate::notes::MAX_ATTACHMENT_BYTES =>
        {
            Err(crate::notes::image_too_large())
        }
        tauri::ipc::InvokeBody::Json(serde_json::Value::Array(values)) => values
            .iter()
            .map(|value| value.as_u64().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
            .map(Into::into)
            .ok_or(Error::UnsupportedImage),
        _ => Err(Error::UnsupportedImage),
    }
}
/// Raw IPC avoids expanding image bytes into JSON numbers.
#[tauri::command(async)]
pub fn notes_paste_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<String, Error> {
    let path = request
        .headers()
        .get("x-note-path")
        .and_then(|h| h.to_str().ok())
        .ok_or(Error::InvalidPath)?;
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .map_err(|_| Error::InvalidPath)?;
    let chosen = request
        .headers()
        .get("x-chosen")
        .and_then(|h| h.to_str().ok()?.parse().ok())
        .ok_or(Error::FolderChanged)?;
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::paste_image(&app, &path, &body_bytes(request.body())?)
}
/// A new note holding `content` and then a link to an image put beside it, as
/// `notes_create_with_image` in `notes.rs` says. Raw IPC as `notes_paste_image`: the body is a
/// little-endian `u32` with the length of `content` in UTF-8, `content` and the image. The headers
/// name the note and the notes folder path and marker id `web_capture` started in, so a folder
/// chosen since refuses the note with `folderChanged`.
/// Where a note made from a pasted image goes, as `web_capture` answers it for
/// `notes_create_with_image`, and the title the window it came from suggests, if any (untrusted).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteTarget {
    folder: String,
    folder_id: String,
    title: Option<String>,
}
/// `dropped`: something dragged in, whose source is the window the panel opened over, not the
/// clipboard's owner.
#[tauri::command(async)]
pub fn notes_paste_target(app: AppHandle, dropped: bool) -> Result<PasteTarget, Error> {
    let (folder, folder_id) = crate::notes::capture_folder(&app)?;
    let own = std::env::current_exe()
        .ok()
        .and_then(|path| Some(path.file_name()?.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let owner = if dropped {
        None
    } else {
        crate::platform::clipboard_owner()
    };
    let previous = crate::dock::previous_window().and_then(crate::platform::source_window);
    Ok(PasteTarget {
        folder,
        folder_id,
        title: crate::paste_source::note_title(owner.as_ref(), previous.as_ref(), &own),
    })
}
#[tauri::command(async)]
pub fn notes_create_with_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<crate::notes::Saved, Error> {
    let header = |name: &str| -> Result<String, Error> {
        let value = request
            .headers()
            .get(name)
            .and_then(|h| h.to_str().ok())
            .ok_or(Error::InvalidPath)?;
        percent_encoding::percent_decode_str(value)
            .decode_utf8()
            .map(|value| value.into_owned())
            .map_err(|_| Error::InvalidPath)
    };
    let (path, folder, folder_id) = (
        header("x-note-path")?,
        header("x-notes-folder")?,
        header("x-notes-folder-id")?,
    );
    let body = body_bytes(request.body())?;
    let (length, rest) = body
        .split_first_chunk::<4>()
        .ok_or(Error::UnsupportedImage)?;
    let length = u32::from_le_bytes(*length) as usize;
    let (content, image) = rest
        .split_at_checked(length)
        .ok_or(Error::UnsupportedImage)?;
    let content = std::str::from_utf8(content).map_err(Error::unexpected)?;
    crate::notes::create_with_image(&app, &folder, &folder_id, &path, content, image)
}
#[tauri::command(async)]
pub fn notes_leftovers(app: AppHandle) -> Result<Vec<crate::notes::Leftover>, Error> {
    crate::notes::leftovers(&app)
}
#[tauri::command(async)]
pub fn notes_restore(app: AppHandle, chosen: u64, path: String) -> Result<String, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::restore(&app, &path)
}
/// The pinned commands return the state after the change, so the UI needs no second call.
#[tauri::command(async)]
pub fn pinned_list(app: AppHandle) -> Result<crate::notes::Pinned, Error> {
    crate::notes::pinned(&app)
}
#[tauri::command(async)]
pub fn pinned_add(
    app: AppHandle,
    chosen: u64,
    target: String,
    title: String,
) -> Result<crate::notes::Pinned, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::pin(&app, &target, &title)
}
#[tauri::command(async)]
pub fn pinned_remove(
    app: AppHandle,
    chosen: u64,
    target: String,
) -> Result<crate::notes::Pinned, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::unpin(&app, &target)
}
#[tauri::command(async)]
pub fn pinned_set_collapsed(
    app: AppHandle,
    chosen: u64,
    target: String,
    collapsed: bool,
) -> Result<crate::notes::Pinned, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::set_collapsed(&app, &target, collapsed)
}
#[tauri::command(async)]
pub fn pinned_restore(app: AppHandle, chosen: u64) -> Result<crate::notes::Pinned, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::restore_pinned(&app)
}

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), Error> {
    use tauri_plugin_opener::OpenerExt;
    let parsed = tauri::Url::parse(&url).map_err(|e| Error::InvalidUrl {
        detail: e.to_string(),
    })?;
    if !matches!(parsed.scheme(), "http" | "https" | "mailto") {
        return Err(Error::LinkNotAllowed);
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(Error::unexpected)
}

/// Asynchronous because creating its window in a synchronous command hangs on Windows.
#[tauri::command]
pub async fn image_preview_show(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    path: String,
    rect: [i32; 4],
    natural: (u32, u32),
) -> Result<(), Error> {
    crate::preview::show(&app, &requests, path, rect, natural)
}
/// Shows a closed note in the side preview beside its card at `rect`.
#[tauri::command(async)]
pub fn image_preview_show_note(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    path: String,
    rect: [i32; 4],
) -> Result<(), Error> {
    crate::preview::show_note(&app, &requests, path, rect)
}
/// Off the main thread, as everything that takes the preview's session.
#[tauri::command(async)]
pub fn image_preview_hide(requests: State<'_, Sender<Request>>) {
    crate::preview::hide(&requests);
}
/// The preview window's only state command: what it shows when it loads, and the channel for what it
/// shows next. Off the main thread, as everything that takes the preview's session.
#[tauri::command(async)]
pub fn image_preview_state(
    webview: tauri::Webview,
    locale: State<'_, Locale>,
    channel: tauri::ipc::Channel<crate::preview::Update>,
) -> Result<crate::preview::State, Error> {
    if webview.label() != crate::preview::LABEL {
        return Err(Error::unexpected("command restricted to the image preview"));
    }
    Ok(crate::preview::state(channel, *locale))
}
/// Reads the note currently shown in the side preview window.
#[tauri::command(async)]
pub fn image_preview_note(
    app: AppHandle,
    webview: tauri::Webview,
) -> Result<Option<String>, Error> {
    if webview.label() != crate::preview::LABEL {
        return Err(Error::unexpected("command restricted to the image preview"));
    }
    crate::preview::note(&app)
}

/// Detaches an image of the notes folder into a floating window. Asynchronous because creating its
/// window in a synchronous command hangs on Windows, and the floating registry is never taken on
/// the main thread.
#[tauri::command]
pub async fn floating_open(
    app: AppHandle,
    chosen: u64,
    requests: State<'_, Sender<Request>>,
    path: String,
    rect: [i32; 4],
    natural: (u32, u32),
) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::floating::open(&app, &requests, path, rect, natural)
}

/// Opens a note as a post-it beside its card at `rect`. Asynchronous as `floating_open`.
#[tauri::command]
pub async fn floating_open_note(
    app: AppHandle,
    chosen: u64,
    requests: State<'_, Sender<Request>>,
    path: String,
    rect: [i32; 4],
    section: Option<String>,
) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::floating::open_note(&app, &requests, path, rect, section)
}

/// Gives keyboard focus to the named post-it while it is reading.
#[tauri::command(async)]
pub fn floating_focus_note(chosen: u64, path: String) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::floating::focus_note(&path)
}

/// Starts a pointer drag for a note card, preparing an opaque ghost or grabbing its open post-it.
#[tauri::command]
pub async fn floating_drag_start(
    app: AppHandle,
    chosen: u64,
    requests: State<'_, Sender<Request>>,
    id: u64,
    path: String,
    section: Option<String>,
) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::floating::start_drag_note(&app, &requests, id, path, section)
}

/// Finishes the active note drag, opening or keeping the post-it at the drop spot if committed.
#[tauri::command]
pub async fn floating_drag_end(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    id: u64,
    commit: bool,
    cursor: Option<[i32; 2]>,
) -> Result<bool, Error> {
    crate::floating::end_drag_note(&app, &requests, id, commit, cursor)
}

/// A post-it's request to edit, made on `epoch`, still names a note of the configured folder.
#[tauri::command(async)]
pub fn floating_edit_current(epoch: u64) -> bool {
    crate::floating::edit_current(epoch)
}

/// The panel edits the note `path`, or none (`null`): whether it may. A post-it editing it saves
/// and returns to reading first; waits for it, off the main thread.
#[tauri::command(async)]
pub fn floating_panel_edit(app: AppHandle, path: Option<String>) -> bool {
    crate::floating::panel_edit(&app, path)
}

/// The panel answers `floating-release-panel-edit` number `request`: it left its editor, saved,
/// or could not.
#[tauri::command(async)]
pub fn floating_panel_released(request: u64, path: String, released: bool) {
    crate::floating::panel_released(request, &path, released);
}

/// Before exiting (`exit`) or choosing another folder: holds new edits and has every post-it
/// editing save and return to reading. Whether all did; waits for them, off the main thread.
#[tauri::command(async)]
pub fn floating_finish_edits(exit: bool) -> bool {
    crate::floating::finish_edits(hold(exit))
}

/// Before a primary space change: the floating Scratchpad saves and holds its edits until
/// `floating_release_edits(false)`. False when it could not save.
#[tauri::command(async)]
pub fn scratchpad_finish_float() -> bool {
    crate::floating::finish_scratchpad()
}

/// Edits may begin again: the exit or folder choice did not happen.
#[tauri::command(async)]
pub fn floating_release_edits(exit: bool) {
    crate::floating::release_edits(hold(exit));
}
fn hold(exit: bool) -> crate::floating::Hold {
    if exit {
        crate::floating::Hold::Exit
    } else {
        crate::floating::Hold::Choice
    }
}

/// The images and notes the open floating windows show, so the notes mark them.
#[tauri::command(async)]
pub fn floating_list() -> Vec<String> {
    crate::floating::paths()
}

/// The notes post-its edit now, so a reloaded panel marks them before the next change.
#[tauri::command(async)]
pub fn floating_editing() -> Vec<String> {
    crate::floating::editing_paths()
}
/// Closes the floating windows showing `path`, as their own close button would.
#[tauri::command(async)]
pub fn floating_close_path(app: AppHandle, chosen: u64, path: String) -> Result<(), Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::floating::close_path(&app, &path);
    Ok(())
}

// A floating window's commands: each acts only on its caller, named by its own window, never by
// an argument, and only while Rust has it registered. Off the main thread, as everything that
// takes the floating registry.

/// What the window shows when it loads, and the channel for what it shows next.
#[tauri::command(async)]
pub fn float_state(
    window: tauri::WebviewWindow,
    locale: State<'_, Locale>,
    channel: tauri::ipc::Channel<crate::floating::Update>,
) -> Result<crate::floating::State, Error> {
    crate::floating::state(window.label(), channel, *locale)
}
#[tauri::command(async)]
pub fn float_set_opacity(window: tauri::WebviewWindow, opacity: f64) -> Result<(), Error> {
    crate::floating::set_opacity(window.label(), opacity)
}
#[tauri::command(async)]
pub fn float_set_click_through(
    app: AppHandle,
    window: tauri::WebviewWindow,
    click_through: bool,
) -> Result<(), Error> {
    crate::floating::set_click_through(&app, window.label(), click_through)
}
#[tauri::command(async)]
pub fn float_close(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), Error> {
    if !crate::floating::is_live(window.label()) {
        return Err(Error::unexpected("command restricted to floating windows"));
    }
    crate::floating::close_own(&app, window.label())
}
/// Grows or shrinks the window so its image is `width` CSS pixels wide, keeping its proportions.
#[tauri::command(async)]
pub fn float_zoom(
    window: tauri::WebviewWindow,
    width: f64,
) -> Result<crate::floating::Zoomed, Error> {
    crate::floating::zoom(window.label(), width)
}
/// The image the window shows is `width` by `height` pixels, so the window keeps its proportions.
#[tauri::command(async)]
pub fn float_natural(window: tauri::WebviewWindow, width: u32, height: u32) -> Result<(), Error> {
    crate::floating::natural(window.label(), width, height)
}
/// The note the post-it shows, with its version, read now; `null` once it is gone.
#[tauri::command(async)]
pub fn float_note(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<crate::notes::OpenNote>, Error> {
    crate::floating::note(&app, window.label())
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatFolds {
    keys: Option<Vec<String>>,
    auto_collapse: bool,
}
/// The post-it's folded headings and whether opening one folds its siblings.
#[tauri::command(async)]
pub fn float_folds(
    app: AppHandle,
    window: tauri::WebviewWindow,
    section: Option<String>,
) -> Result<FloatFolds, Error> {
    Ok(FloatFolds {
        keys: crate::floating::folds(&app, window.label(), section.as_deref())?,
        auto_collapse: crate::notes::auto_collapse_sections(&app)?,
    })
}
#[tauri::command(async)]
pub fn float_set_folds(
    app: AppHandle,
    window: tauri::WebviewWindow,
    section: Option<String>,
    keys: Vec<String>,
) -> Result<(), Error> {
    crate::floating::set_folds(&app, window.label(), section.as_deref(), keys)
}
#[tauri::command(async)]
pub fn float_forget_section(window: tauri::WebviewWindow, section: String) -> Result<(), Error> {
    crate::floating::forget_section(window.label(), &section)
}
#[tauri::command(async)]
pub fn notes_auto_collapse_sections(app: AppHandle) -> Result<bool, Error> {
    crate::notes::auto_collapse_sections(&app)
}
#[tauri::command(async)]
pub fn notes_set_auto_collapse_sections(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_auto_collapse_sections(&app, enabled)
}
/// The post-it begins editing its note, which nobody else edits, and takes focus: the note with
/// its version and the edit granted, or `null` if it may not edit now.
#[tauri::command(async)]
pub fn float_begin_edit(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<crate::floating::Granted>, Error> {
    crate::floating::begin_edit(&app, window.label())
}
/// Saves the note the post-it edits, never a path it names, if it still holds `base` and the edit
/// `lease` lasts.
#[tauri::command(async)]
pub fn float_save_note(
    app: AppHandle,
    window: tauri::WebviewWindow,
    content: String,
    base: String,
    lease: u64,
    recreate: bool,
) -> Result<crate::notes::Saved, Error> {
    crate::floating::save_note(&app, window.label(), &content, &base, lease, recreate)
}
/// Puts a pasted image beside the note the calling post-it edits, while the edit lease in the
/// `x-lease` header lasts. Raw IPC as `notes_paste_image`.
#[tauri::command(async)]
pub fn float_paste_image(
    app: AppHandle,
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<String, Error> {
    let lease = request
        .headers()
        .get("x-lease")
        .and_then(|h| h.to_str().ok()?.parse().ok())
        .ok_or_else(|| Error::unexpected("post-it not editing"))?;
    crate::floating::paste_image(&app, window.label(), lease, &body_bytes(request.body())?)
}
/// Toggles one task marker in the calling post-it, against the version it displays.
#[tauri::command(async)]
pub fn float_save_task(
    app: AppHandle,
    window: tauri::WebviewWindow,
    path: String,
    base: String,
    offset: usize,
) -> Result<crate::notes::Saved, Error> {
    crate::floating::save_task(&app, window.label(), &path, &base, offset)
}
/// Gives keyboard focus to a reading post-it's task controls, or returns it on Escape.
#[tauri::command(async)]
pub fn float_focus_task(window: tauri::WebviewWindow, take: bool) -> Result<bool, Error> {
    let focused = crate::floating::focus_task(window.label(), take)?;
    // Activating the window does not always move keyboard focus into the page: after a selection,
    // no click follows to put it there, and Ctrl+C would reach nothing.
    if focused && let Err(error) = AsRef::<tauri::Webview>::as_ref(&window).set_focus() {
        eprintln!("[floating] page not focused: {error}");
    }
    Ok(focused)
}
/// The post-it answers Rust's request number `request` to finish its edit: it saved, which also
/// ends the edit, or could not.
#[tauri::command(async)]
pub fn float_finished(
    app: AppHandle,
    window: tauri::WebviewWindow,
    request: u64,
    saved: bool,
) -> Result<(), Error> {
    crate::floating::finished(&app, window.label(), request, saved)
}
/// Writes `text` to the clipboard as `clipboard_write` does, kept out of clipboard history, only
/// for a post-it editing its note: its editor's copies and cuts.
#[tauri::command]
pub async fn float_clipboard_write(
    window: tauri::WebviewWindow,
    text: String,
) -> Result<(), Error> {
    crate::floating::copies(window.label())?;
    clipboard_write(window, text).await
}
/// The post-it stops editing and gives focus back, unless it `hand_off` the note to the panel.
#[tauri::command(async)]
pub fn float_end_edit(
    app: AppHandle,
    window: tauri::WebviewWindow,
    hand_off: bool,
) -> Result<(), Error> {
    crate::floating::end_edit(&app, window.label(), hand_off)
}
#[tauri::command(async)]
pub fn float_set_text_scale(window: tauri::WebviewWindow, scale: f64) -> Result<(), Error> {
    crate::floating::set_text_scale(window.label(), scale)
}
/// Collapses the post-it to its title bar, or expands it back.
#[tauri::command(async)]
pub fn float_set_collapsed(window: tauri::WebviewWindow, collapsed: bool) -> Result<(), Error> {
    crate::floating::set_collapsed(window.label(), collapsed)
}
/// Fits the post-it to its text, `width` by `height` CSS pixels.
#[tauri::command(async)]
pub fn float_fit(window: tauri::WebviewWindow, width: f64, height: f64) -> Result<(), Error> {
    crate::floating::fit(window.label(), width, height)
}
/// Asks the panel to act on the post-it's note: edit it, or an item of its card menu.
#[tauri::command(async)]
pub fn float_note_action(
    window: tauri::WebviewWindow,
    action: crate::dock::NoteAction,
    href: Option<String>,
    requests: State<'_, Sender<Request>>,
) -> Result<(), Error> {
    crate::floating::note_action(window.label(), action, href, &requests)
}
/// Reveals only the note bound to the calling post-it.
#[tauri::command(async)]
pub fn float_reveal(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), Error> {
    crate::floating::reveal_note(&app, window.label())
}

/// Whether the post-it's note is pinned, for its card menu.
#[tauri::command(async)]
pub fn float_pinned(app: AppHandle, window: tauri::WebviewWindow) -> Result<bool, Error> {
    crate::floating::pinned(&app, window.label())
}
/// Opens or toggles an image beside the calling post-it.
#[tauri::command(async)]
pub fn float_note_image(
    app: AppHandle,
    window: tauri::WebviewWindow,
    path: String,
    natural: (u32, u32),
    toggle: bool,
) -> Result<(), Error> {
    crate::floating::note_image(&app, window.label(), path, natural, toggle)
}
#[tauri::command(async)]
pub fn float_drag(window: tauri::WebviewWindow) -> Result<(), Error> {
    crate::floating::drag(&window)
}
/// Signals that a newly opened post-it rendered its first frame so any drag ghost can hide.
#[tauri::command(async)]
pub fn float_ready(
    window: tauri::WebviewWindow,
    requests: State<'_, Sender<Request>>,
) -> Result<(), Error> {
    if !crate::floating::is_live(window.label()) {
        return Err(Error::unexpected("command restricted to floating windows"));
    }
    crate::floating::ready(window.label(), &requests);
    Ok(())
}
#[tauri::command(async)]
pub fn float_resize(window: tauri::WebviewWindow, direction: String) -> Result<(), Error> {
    crate::floating::resize(&window, direction)
}

/// Outside the command barrier in `lib.rs`: the protocol exists in every window and Tauri identifies
/// the requester. Runs on another thread so file reads do not block the WebView.
pub fn note_asset(
    context: UriSchemeContext<'_, Wry>,
    request: http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let webview = context.webview_label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        responder.respond(crate::notes::asset_for(&app, &webview, &request));
    });
}

pub fn plugin_frame(
    context: UriSchemeContext<'_, Wry>,
    request: http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let webview = context.webview_label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        responder.respond(crate::plugins::response_for(&app, &webview, &request));
    });
}

#[tauri::command(async)]
pub fn notes_read_csv(
    app: AppHandle,
    window: tauri::WebviewWindow,
    path: String,
) -> Result<crate::notes::CsvPreview, Error> {
    crate::notes::read_csv(&app, window.label(), &path)
}

#[tauri::command(async)]
pub fn notes_open_pdf(
    app: AppHandle,
    window: tauri::WebviewWindow,
    path: String,
) -> Result<(), Error> {
    crate::notes::open_pdf(&app, window.label(), &path)
}

#[tauri::command(async)]
pub fn web_search_preferences(app: AppHandle) -> web::SearchPreferences {
    crate::notes::search_preferences(&app)
}

#[tauri::command(async)]
pub fn web_set_search_preferences(
    app: AppHandle,
    engine: web::SearchEngine,
    custom_url: String,
) -> Result<web::SearchPreferences, Error> {
    crate::notes::set_search_preferences(&app, engine, custom_url)
}

#[tauri::command(async)]
pub fn web_search_url(app: AppHandle, query: String) -> Result<String, Error> {
    crate::notes::search_preferences(&app).results_url(&query)
}

#[tauri::command(async)]
pub fn web_suggestions(app: AppHandle, query: String) -> Vec<String> {
    web::suggestions(&app, &query)
}
#[tauri::command(async)]
pub fn web_addresses(app: AppHandle) -> Vec<String> {
    web::addresses(&app, None)
}
#[tauri::command]
pub fn web_overlay(requests: State<'_, Sender<Request>>, height: u32) {
    send(requests, Request::SetWebOverlay(height.min(16384)));
}

#[tauri::command]
pub fn notes_order(app: AppHandle) -> Result<crate::notes::NoteOrder, Error> {
    crate::notes::note_order(&app)
}
#[tauri::command]
pub fn notes_set_order(app: AppHandle, order: crate::notes::NoteOrder) -> Result<(), Error> {
    crate::notes::set_note_order(&app, order)
}
#[tauri::command]
pub fn notes_record_frontmatter_dates(app: AppHandle) -> Result<bool, Error> {
    crate::notes::record_frontmatter_dates(&app)
}
#[tauri::command]
pub fn notes_set_record_frontmatter_dates(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_record_frontmatter_dates(&app, enabled)
}
#[tauri::command]
pub fn notes_relative_dates(app: AppHandle) -> Result<bool, Error> {
    crate::notes::relative_dates(&app)
}
#[tauri::command]
pub fn notes_set_relative_dates(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_relative_dates(&app, enabled)
}
#[tauri::command(async)]
pub fn notes_collapsed_groups(app: AppHandle) -> Result<std::collections::BTreeSet<String>, Error> {
    crate::notes::collapsed_groups(&app)
}
#[tauri::command(async)]
pub fn notes_folds(app: AppHandle, chosen: u64, path: String) -> Result<Vec<String>, Error> {
    crate::notes::folds::get(&app, chosen, &path)
}
#[tauri::command(async)]
pub fn notes_set_folds(
    app: AppHandle,
    chosen: u64,
    path: String,
    keys: Vec<String>,
) -> Result<(), Error> {
    crate::notes::folds::set(&app, chosen, &path, keys)
}
#[tauri::command(async)]
pub fn notes_set_group_collapsed(
    app: AppHandle,
    chosen: u64,
    key: String,
    collapsed: bool,
) -> Result<std::collections::BTreeSet<String>, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::set_group_collapsed(&app, key, collapsed)
}
#[tauri::command]
pub fn notes_grouping(app: AppHandle) -> Result<crate::notes::Grouping, Error> {
    crate::notes::grouping(&app)
}
#[tauri::command]
pub fn notes_set_grouping(app: AppHandle, grouping: crate::notes::Grouping) -> Result<(), Error> {
    crate::notes::set_grouping(&app, grouping)
}
#[tauri::command(async)]
pub fn pinned_move(
    app: AppHandle,
    chosen: u64,
    target: String,
    to: String,
    base: String,
) -> Result<crate::notes::Pinned, Error> {
    let _issued = crate::notes::issued(chosen)?;
    crate::notes::move_pinned(&app, &target, &to, &base)
}

#[tauri::command]
pub fn blocking_status(url: String) -> Option<crate::blocking::SiteStatus> {
    crate::blocking::status(&url)
}
#[tauri::command]
pub fn blocking_sites() -> Vec<String> {
    crate::blocking::allowed_sites()
}
#[tauri::command(async)]
pub fn blocking_set_allowed(app: AppHandle, url: String, allowed: bool) -> Result<(), Error> {
    crate::blocking::set_allowed(&app, &url, allowed)
}

/// Waits on a blocking-pool thread for the WebView2 UI thread, which holds the waiting requests.
#[tauri::command]
pub async fn permission_answer(app: AppHandle, id: u64, allow: bool) -> Result<(), Error> {
    tauri::async_runtime::spawn_blocking(move || crate::permissions::answer(&app, id, allow))
        .await
        .map_err(Error::unexpected)?
}
#[tauri::command]
pub fn permission_list() -> Vec<crate::permissions::Remembered> {
    crate::permissions::remembered()
}
#[tauri::command(async)]
pub fn permission_forget(
    app: AppHandle,
    site: String,
    kind: crate::permissions::Kind,
) -> Result<(), Error> {
    crate::permissions::forget(&app, &site, kind)
}

#[tauri::command]
pub fn search_escape_clears(app: AppHandle) -> Result<bool, Error> {
    crate::notes::search_escape_clears(&app)
}
#[tauri::command]
pub fn search_set_escape_clears(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_search_escape_clears(&app, enabled)
}
#[tauri::command]
pub fn note_search_suggestions(app: AppHandle) -> Result<bool, Error> {
    crate::notes::note_search_suggestions(&app)
}
#[tauri::command]
pub fn note_search_set_suggestions(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_note_search_suggestions(&app, enabled)
}
#[tauri::command]
pub fn notes_preview_mode(app: AppHandle) -> Result<crate::notes::NotePreviewMode, Error> {
    crate::notes::note_preview(&app)
}
#[tauri::command]
pub fn notes_set_preview_mode(
    app: AppHandle,
    requests: State<'_, Sender<Request>>,
    mode: crate::notes::NotePreviewMode,
) -> Result<(), Error> {
    crate::notes::set_note_preview(&app, &requests, mode)
}
#[tauri::command]
pub fn panel_tab_wheel(app: AppHandle) -> Result<crate::notes::TabWheelMode, Error> {
    crate::notes::tab_wheel(&app)
}
#[tauri::command]
pub fn panel_set_tab_wheel(app: AppHandle, mode: crate::notes::TabWheelMode) -> Result<(), Error> {
    crate::notes::set_tab_wheel(&app, mode)
}
#[tauri::command]
pub fn links_destination(app: AppHandle) -> Result<crate::notes::LinkDestination, Error> {
    crate::notes::link_destination(&app)
}
#[tauri::command]
pub fn links_set_destination(
    app: AppHandle,
    destination: crate::notes::LinkDestination,
) -> Result<(), Error> {
    crate::notes::set_link_destination(&app, destination)
}
#[tauri::command]
pub fn tasks_preferences(app: AppHandle) -> Result<crate::notes::TaskPreferences, Error> {
    crate::notes::task_preferences(&app)
}
#[tauri::command]
pub fn tasks_set_preferences(
    app: AppHandle,
    preferences: crate::notes::TaskPreferences,
) -> Result<(), Error> {
    crate::notes::set_task_preferences(&app, preferences)
}
/// `async`: looking at an offline share can take seconds.
#[tauri::command(async)]
pub fn scratchpad_folder(app: AppHandle) -> Result<Option<crate::notes::ScratchpadFolder>, Error> {
    crate::notes::scratchpad_folder(&app)
}
#[tauri::command(async)]
pub fn scratchpad_trust(
    app: AppHandle,
    space: String,
) -> Result<Option<crate::notes::ScratchpadFolder>, Error> {
    let folder = crate::notes::scratchpad_trust(&app, &space);
    crate::floating::scratchpad_changed();
    folder
}
#[tauri::command(async)]
pub fn scratchpad_open(app: AppHandle, pad: u8) -> Result<crate::notes::ScratchpadNote, Error> {
    crate::notes::scratchpad_open(&app, pad)
}
#[tauri::command(async)]
pub fn scratchpad_contents(app: AppHandle) -> Result<crate::notes::ScratchpadContents, Error> {
    crate::notes::scratchpad_contents(&app)
}
#[tauri::command(async)]
pub fn scratchpad_selected(app: AppHandle) -> u8 {
    crate::notes::scratchpad_selected(&app)
}
#[tauri::command(async)]
pub fn scratchpad_select(app: AppHandle, pad: u8) -> Result<(), Error> {
    crate::notes::scratchpad_select(&app, pad)
}
#[tauri::command(async)]
pub fn scratchpad_save(
    app: AppHandle,
    pad: u8,
    folder: String,
    content: String,
    base: String,
) -> Result<crate::notes::Saved, Error> {
    // One editor at a time: while the Scratchpad floats, only its window saves it.
    if crate::floating::scratchpad_floats() {
        return Err(Error::ScratchpadFloating);
    }
    crate::notes::scratchpad_save(&app, pad, &folder, &content, &base)
}
/// Floats the Scratchpad in its own window, or shows it; the panel saved its text first.
#[tauri::command(async)]
pub fn scratchpad_float(app: AppHandle) -> Result<(), Error> {
    crate::floating::open_scratchpad(&app, true)
}
/// Whether the Scratchpad floats, for a panel that loaded after `scratchpad-floating`.
#[tauri::command(async)]
pub fn scratchpad_floating() -> bool {
    crate::floating::scratchpad_floats()
}
/// Asks the floating Scratchpad to save and close, so the panel edits it again.
#[tauri::command(async)]
pub fn scratchpad_bring_back(app: AppHandle) {
    crate::floating::bring_back_scratchpad(&app);
}
/// Sends Clipboard text to the floating Scratchpad; false when it does not float.
#[tauri::command(async)]
pub fn scratchpad_send_float(text: String) -> Result<bool, Error> {
    crate::notes::too_large(text.len() as u64)?;
    Ok(crate::floating::scratchpad_send(text))
}
/// The panel answers the floating Scratchpad's promotion `request`.
#[tauri::command(async)]
pub fn scratchpad_promoted(request: u64, promoted: crate::floating::Promoted) {
    crate::floating::scratchpad_promoted(request, promoted);
}

// The floating Scratchpad's commands (decision 0023): each reaches only the live Scratchpad window
// that calls it, and runs the panel's Scratchpad functions, which check the pad and the primary
// space; the folder a save names only refuses it once the primary moved.

#[tauri::command(async)]
pub fn float_scratchpad_folder(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Option<crate::notes::ScratchpadFolder>, Error> {
    crate::floating::scratchpad_caller(window.label())?;
    crate::notes::scratchpad_folder(&app)
}
#[tauri::command(async)]
pub fn float_scratchpad_open(
    app: AppHandle,
    window: tauri::WebviewWindow,
    pad: u8,
) -> Result<crate::notes::ScratchpadNote, Error> {
    crate::floating::scratchpad_caller(window.label())?;
    crate::notes::scratchpad_open(&app, pad)
}
#[tauri::command(async)]
pub fn float_scratchpad_contents(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<crate::notes::ScratchpadContents, Error> {
    crate::floating::scratchpad_caller(window.label())?;
    crate::notes::scratchpad_contents(&app)
}
#[tauri::command(async)]
pub fn float_scratchpad_selected(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<u8, Error> {
    crate::floating::scratchpad_caller(window.label())?;
    Ok(crate::notes::scratchpad_selected(&app))
}
#[tauri::command(async)]
pub fn float_scratchpad_select(
    app: AppHandle,
    window: tauri::WebviewWindow,
    pad: u8,
) -> Result<(), Error> {
    crate::floating::scratchpad_caller(window.label())?;
    crate::notes::scratchpad_select(&app, pad)
}
#[tauri::command(async)]
pub fn float_scratchpad_save(
    app: AppHandle,
    window: tauri::WebviewWindow,
    pad: u8,
    folder: String,
    content: String,
    base: String,
) -> Result<crate::notes::Saved, Error> {
    crate::floating::scratchpad_caller(window.label())?;
    crate::notes::scratchpad_save(&app, pad, &folder, &content, &base)
}
/// The text Clipboard sent to the floating Scratchpad since it last asked.
#[tauri::command(async)]
pub fn float_scratchpad_inbox(window: tauri::WebviewWindow) -> Result<Vec<String>, Error> {
    crate::floating::scratchpad_inbox(window.label())
}
/// Asks the panel to create a note with the floating Scratchpad's text; answers once it did.
#[tauri::command(async)]
pub fn float_scratchpad_promote(
    app: AppHandle,
    window: tauri::WebviewWindow,
    content: String,
) -> Result<crate::floating::Promoted, Error> {
    crate::notes::too_large(content.len() as u64)?;
    crate::floating::promote_scratchpad(&app, window.label(), content)
}
/// Where web links open by default, for a post-it's or the floating Scratchpad's links.
#[tauri::command(async)]
pub fn float_link_destination(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<crate::notes::LinkDestination, Error> {
    crate::floating::link_caller(window.label())?;
    crate::notes::link_destination(&app)
}
/// Opens a link of a post-it's or the floating Scratchpad's text in the system browser or mail
/// handler, as `open_external` does.
#[tauri::command(async)]
pub fn float_open_external(
    app: AppHandle,
    window: tauri::WebviewWindow,
    url: String,
) -> Result<(), Error> {
    crate::floating::link_caller(window.label())?;
    open_external(app, url)
}
/// Opens a web link of a post-it's or the floating Scratchpad's text in the panel's Browser tab.
#[tauri::command(async)]
pub fn float_open_page(
    app: AppHandle,
    window: tauri::WebviewWindow,
    url: String,
) -> Result<(), Error> {
    crate::floating::open_page(&app, window.label(), &url)
}
/// Shows the panel's Scratchpad tab, where the primary space is unlocked or trusted.
#[tauri::command(async)]
pub fn float_scratchpad_to_panel(
    app: AppHandle,
    window: tauri::WebviewWindow,
) -> Result<(), Error> {
    crate::floating::scratchpad_to_panel(&app, window.label())
}
#[tauri::command]
pub fn spelling_enabled(app: AppHandle) -> Result<bool, Error> {
    crate::notes::spelling(&app)
}
#[tauri::command]
pub fn app_note_text(app: AppHandle) -> crate::note_text::NoteText {
    crate::notes::note_text(&app)
}
/// Saves note text's font and size and tells the windows showing notes: the panel by an event,
/// each post-it through its channel; the preview reads it when it next shows.
#[tauri::command]
pub fn app_set_note_text(
    app: AppHandle,
    text: crate::note_text::NoteText,
) -> Result<crate::note_text::NoteText, Error> {
    let text = crate::notes::set_note_text(&app, text)?;
    if let Err(error) = tauri::Emitter::emit_to(&app, "main", "note-text", &text) {
        eprintln!("[note-text] the panel was not told: {error}");
    }
    crate::floating::appearance_changed();
    Ok(text)
}
/// The base16 schemes imported from files, offered beside the bundled catalog.
#[tauri::command]
pub fn app_imported_schemes(app: AppHandle) -> Vec<crate::note_text::Scheme> {
    crate::notes::imported_schemes(&app)
}
/// Replaces the imported schemes and answers them as kept.
#[tauri::command]
pub fn app_set_imported_schemes(
    app: AppHandle,
    schemes: Vec<crate::note_text::Scheme>,
) -> Result<Vec<crate::note_text::Scheme>, Error> {
    crate::notes::set_imported_schemes(&app, schemes)
}
/// The installed font families, for the note font choices.
#[tauri::command(async)]
pub fn app_fonts() -> Result<Vec<String>, String> {
    crate::platform::fonts::families()
}
#[tauri::command]
pub fn spelling_set_enabled(app: AppHandle, enabled: bool) -> Result<(), Error> {
    crate::notes::set_spelling(&app, enabled)
}
#[tauri::command(async)]
pub fn spelling_languages(spelling: State<'_, crate::spelling::Spelling>) -> Vec<String> {
    spelling.languages()
}
#[tauri::command(async)]
pub fn spelling_check(
    spelling: State<'_, crate::spelling::Spelling>,
    words: Vec<String>,
) -> Vec<bool> {
    spelling.check(words)
}
#[tauri::command(async)]
pub fn spelling_suggest(
    spelling: State<'_, crate::spelling::Spelling>,
    word: String,
) -> Vec<String> {
    spelling.suggest(word)
}
#[tauri::command(async)]
pub fn spelling_add(
    spelling: State<'_, crate::spelling::Spelling>,
    word: String,
) -> Result<(), Error> {
    if spelling.add(word) {
        Ok(())
    } else {
        Err(Error::unexpected(
            "the word could not be added to the Windows dictionary",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::ipc::InvokeBody;

    // Catches every image paste failing for the rest of the session once Tauri's IPC falls back to
    // JSON, as dropped browser images did.
    #[test]
    fn image_bytes_arrive_raw_or_as_json_numbers() {
        let raw = InvokeBody::Raw(vec![1, 2, 255]);
        assert_eq!(body_bytes(&raw).unwrap().as_ref(), [1, 2, 255]);
        let json = InvokeBody::Json(serde_json::json!([1, 2, 255]));
        assert_eq!(body_bytes(&json).unwrap().as_ref(), [1, 2, 255]);
        let wrong = InvokeBody::Json(serde_json::json!([1, 256]));
        assert_eq!(body_bytes(&wrong), Err(Error::UnsupportedImage));
    }
}
