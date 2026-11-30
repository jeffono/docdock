//! Watches the notes folder and tells the UI that something in it changed. The UI rereads the list and
//! the open note; nothing here decides what changed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tauri::{AppHandle, Emitter};

use crate::notes::Availability;

#[derive(Clone, Default, serde::Serialize)]
struct Changes {
    renames: Vec<(String, String)>,
    /// The folder choices counted when the folder they are about was in use: the UI drops a notice
    /// about a folder chosen before the one it shows (`folder-state.ts`).
    chosen: u64,
}

pub const EVENT: &str = "notes-changed";
pub const SCRATCHPAD_EVENT: &str = "scratchpad-changed";

/// A burst of events, such as a save or a sync, becomes one notice after this much quiet.
const QUIET: Duration = Duration::from_millis(200);
/// A folder that never goes quiet still sends a notice this often.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// How often the folder's availability is checked: a vault that locks or a drive that leaves may send
/// no event, and one that returns sends none to a watch that ended.
const POLL: Duration = Duration::from_secs(2);

/// The folder being watched. Dropping the watcher closes its channel, which ends its thread.
static WATCHING: Mutex<Option<(PathBuf, RecommendedWatcher)>> = Mutex::new(None);
/// The primary space's folder while another space is active: only its Scratchpad is watched there
/// (decision 0017), never its notes.
static SCRATCHPAD: Mutex<Option<(PathBuf, RecommendedWatcher)>> = Mutex::new(None);

/// Starts watching `root` unless it is already watched. A failure only means no live updates.
pub fn ensure(app: &AppHandle, root: &Path) {
    let mut watching = WATCHING.lock().unwrap_or_else(|e| e.into_inner());
    if watching.as_ref().is_some_and(|(path, _)| path == root) {
        return;
    }
    *watching = None;
    match start(app.clone(), root) {
        Ok(watcher) => *watching = Some((root.to_owned(), watcher)),
        // Watcher errors can carry paths; keep note names out of diagnostics.
        Err(_) => eprintln!("[watch] failed to watch the notes folder"),
    }
}

/// Tells the UI that the app itself changed the folder, as the watcher would.
pub fn notify(app: &AppHandle) {
    let changes = Changes {
        chosen: crate::notes::folder_choices(),
        ..Changes::default()
    };
    emit(app, changes, None);
}
/// `root` is the folder the watcher saw `changes` in; the app's own notices carry no renames.
fn emit(app: &AppHandle, changes: Changes, root: Option<&Path>) {
    // Post-its show notes too: they follow renames in their own folder and read their notes again.
    crate::floating::notes_changed_requested(
        root.map(Path::to_owned),
        changes.renames.clone(),
        changes.chosen,
    );
    if let Err(error) = app.emit_to("main", EVENT, changes) {
        eprintln!("[watch] failed to notify the UI: {error}");
    }
}
fn emit_scratchpad(app: &AppHandle) {
    if let Err(error) = app.emit_to("main", SCRATCHPAD_EVENT, ()) {
        eprintln!("[watch] failed to notify the scratchpad UI: {error}");
    }
}

/// Stops watching, so the next `ensure` starts again even for the same path: a folder that went away
/// and came back needs a new watch.
pub fn stop() {
    *WATCHING.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Watches the Scratchpad in `root`, the primary space's folder, unless it is already watched; `None`
/// stops it, as when the primary space is the active one or is away. Whether a new watch started,
/// which may have missed a change.
pub fn scratchpad(app: &AppHandle, root: Option<&Path>) -> bool {
    let mut watching = SCRATCHPAD.lock().unwrap_or_else(|e| e.into_inner());
    if watching.as_ref().map(|(path, _)| path.as_path()) == root {
        return false;
    }
    *watching = None;
    let Some(root) = root else {
        return false;
    };
    match start_scratchpad(app.clone(), root) {
        Ok(watcher) => {
            *watching = Some((root.to_owned(), watcher));
            true
        }
        Err(_) => {
            eprintln!("[watch] failed to watch the scratchpad");
            false
        }
    }
}

/// Tells the UI when the folder in use leaves or returns, so it forgets the notes or reopens them. On
/// leaving, the watch stops, so the next listing starts a new one, and the deleted notes kept for Undo
/// are forgotten. A different folder is the picker's change, which the UI already follows.
pub fn monitor(app: AppHandle) {
    thread::spawn(move || {
        let mut last = crate::notes::folder_state(&app);
        let mut last_primary = crate::notes::other_primary_state(&app);
        loop {
            thread::sleep(POLL);
            // The primary space, when it is not the active one, holds the Scratchpad: its leaving
            // and returning matter as much, and a watch started now may have missed a change.
            let primary = crate::notes::other_primary_state(&app);
            let here = primary
                .as_ref()
                .filter(|(_, state)| *state == Availability::Available);
            if scratchpad(&app, here.map(|(path, _)| path.as_path())) || primary != last_primary {
                emit_scratchpad(&app);
            }
            last_primary = primary;
            let observed = crate::notes::folder_choices();
            let now = crate::notes::folder_state(&app);
            let change = transition(last.as_ref(), now.as_ref());
            // Applied only if no choice came since the state was read, under the lock a choice
            // waits for: a switch meanwhile would have its new folder's watch and windows undone.
            let applying = change
                .as_ref()
                .and_then(|_| crate::notes::issued(observed).ok());
            if change.is_some() && applying.is_none() {
                last = None;
                continue;
            }
            if let Some(change) = change {
                if change == Transition::Left {
                    stop();
                    crate::notes::forget_unavailable();
                    // The preview and floating windows show note images, which must not outlive
                    // the folder.
                    crate::preview::close(&app);
                    crate::floating::folder_left(&app);
                } else {
                    crate::floating::folder_returned(&app);
                }
                notify(&app);
                emit_scratchpad(&app);
            }
            drop(applying);
            last = now;
        }
    });
}

fn start(app: AppHandle, root: &Path) -> notify::Result<RecommendedWatcher> {
    let (sender, events) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(sender)?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    let root = root.to_owned();
    // Started by a listing under `SAVING` with no choice since it opened the folder (`list_for`).
    let chosen = crate::notes::folder_choices();
    thread::spawn(move || {
        let mut from: Option<(PathBuf, Option<usize>)> = None;
        while let Ok(first) = events.recv() {
            let mut changed = matters(&root, &first);
            let mut scratchpad = scratchpad_matters(&root, &first);
            let mut payload = Changes {
                chosen,
                ..Changes::default()
            };
            collect_renames(&root, &first, &mut from, &mut payload);
            let started = Instant::now();
            while started.elapsed() < MAX_WAIT {
                match events.recv_timeout(QUIET) {
                    Ok(event) => {
                        changed |= matters(&root, &event);
                        scratchpad |= scratchpad_matters(&root, &event);
                        collect_renames(&root, &event, &mut from, &mut payload);
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            // Events still flushing after another folder was chosen name that folder's notes,
            // not the ones shown now; the choice already rereads everything.
            if !crate::notes::is_configured_folder(&app, &root) {
                continue;
            }
            if changed {
                emit(&app, payload, Some(&root));
            }
            if scratchpad {
                emit_scratchpad(&app);
            }
        }
    });
    Ok(watcher)
}

#[derive(Debug, PartialEq)]
enum Transition {
    Left,
    Returned,
}
/// What the folder in use did between two polls. The same folder changing state left or returned.
/// Another folder, or the first one, is a choice, which the UI already follows, unless it is already
/// away: it may have left right after the choice, before this poll saw it, with its notes and
/// windows already open.
fn transition(
    last: Option<&(PathBuf, Availability)>,
    now: Option<&(PathBuf, Availability)>,
) -> Option<Transition> {
    let (at, is) = now?;
    let away = *is != Availability::Available;
    let Some((_, was)) = last.filter(|(was_at, _)| was_at == at) else {
        return away.then_some(Transition::Left);
    };
    (was != is).then_some(if away {
        Transition::Left
    } else {
        Transition::Returned
    })
}

/// Only `.docdock` of `root`, not recursively: the notes there are not the active space's.
fn start_scratchpad(app: AppHandle, root: &Path) -> notify::Result<RecommendedWatcher> {
    let (sender, events) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(sender)?;
    watcher.watch(
        &crate::notes::derived_dir(root),
        RecursiveMode::NonRecursive,
    )?;
    let root = root.to_owned();
    thread::spawn(move || {
        while let Ok(first) = events.recv() {
            let mut changed = scratchpad_matters(&root, &first);
            let started = Instant::now();
            while started.elapsed() < MAX_WAIT {
                match events.recv_timeout(QUIET) {
                    Ok(event) => changed |= scratchpad_matters(&root, &event),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if changed {
                emit_scratchpad(&app);
            }
        }
    });
    Ok(watcher)
}

/// A lost or unreadable event may hide a change, so it counts.
fn matters(root: &Path, event: &notify::Result<notify::Event>) -> bool {
    let Ok(event) = event else {
        return true;
    };
    !matches!(event.kind, EventKind::Access(_))
        && (event.paths.is_empty()
            || event
                .paths
                .iter()
                .any(|path| crate::notes::shown_change(root, path)))
}

fn scratchpad_matters(root: &Path, event: &notify::Result<notify::Event>) -> bool {
    let Ok(event) = event else {
        return true;
    };
    !matches!(event.kind, EventKind::Access(_))
        && (event.paths.is_empty()
            || event
                .paths
                .iter()
                .any(|path| crate::notes::scratchpad_change(root, path)))
}

fn collect_renames(
    root: &Path,
    event: &notify::Result<notify::Event>,
    from: &mut Option<(PathBuf, Option<usize>)>,
    changes: &mut Changes,
) {
    let Ok(event) = event else {
        *from = None;
        return;
    };
    let pair = match event.kind {
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if event.paths.len() == 2 => {
            *from = None;
            Some((event.paths[0].clone(), event.paths[1].clone()))
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => {
            *from = event
                .paths
                .first()
                .map(|p| (p.clone(), event.attrs.tracker()));
            None
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => {
            from.take().and_then(|(old, tracker)| {
                (tracker == event.attrs.tracker())
                    .then(|| event.paths.first().map(|p| (old, p.clone())))
                    .flatten()
            })
        }
        _ => None,
    };
    if let Some((old, new)) = pair {
        // Once for the renamed folder: the stored keys of its descendants move with it.
        if new.is_dir() && shown_rename(root, &old, &new) {
            crate::notes::rename_collapsed_folder(
                root,
                &crate::notes::relative(root, &old),
                &crate::notes::relative(root, &new),
            );
        }
        rename_paths(root, &old, &new, changes);
    }
}
fn shown_rename(root: &Path, old: &Path, new: &Path) -> bool {
    old.starts_with(root)
        && new.starts_with(root)
        && crate::notes::shown_change(root, old)
        && crate::notes::shown_change(root, new)
}
fn rename_paths(root: &Path, old: &Path, new: &Path, changes: &mut Changes) {
    if !shown_rename(root, old, new) {
        return;
    }
    if new.is_dir() {
        if let Ok(entries) = std::fs::read_dir(new) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| !kind.is_symlink()) {
                    rename_paths(root, &old.join(entry.file_name()), &entry.path(), changes);
                }
            }
        }
        return;
    }
    if crate::notes::markdown(old) && crate::notes::markdown(new) {
        let relative = |path| crate::notes::relative(root, path);
        changes.renames.push((relative(old), relative(new)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_markdown_rename_pairs_but_not_departures() {
        let root = Path::new(r"C:\notes");
        let mut pending = None;
        let mut changes = Changes::default();
        let event = |mode, paths: &[&str]| {
            let mut event = notify::Event::new(EventKind::Modify(ModifyKind::Name(mode)));
            for path in paths {
                event = event.add_path(root.join(path));
            }
            Ok(event)
        };
        collect_renames(
            root,
            &event(RenameMode::Both, &["a.md", "sub/b.md"]),
            &mut pending,
            &mut changes,
        );
        collect_renames(
            root,
            &event(RenameMode::From, &["sub/b.md"]),
            &mut pending,
            &mut changes,
        );
        collect_renames(
            root,
            &event(RenameMode::To, &["c.MD"]),
            &mut pending,
            &mut changes,
        );
        collect_renames(
            root,
            &event(RenameMode::Both, &["c.MD", "c.txt"]),
            &mut pending,
            &mut changes,
        );
        collect_renames(
            root,
            &event(RenameMode::Both, &["c.MD", r"C:\outside\c.md"]),
            &mut pending,
            &mut changes,
        );
        assert_eq!(
            changes.renames,
            vec![
                ("a.md".into(), "sub/b.md".into()),
                ("sub/b.md".into(), "c.MD".into())
            ]
        );
    }

    // Catches a space switched to, whose vault locked before the next poll, staying shown with
    // its floating windows because the poll compared it with the space before.
    #[test]
    fn a_folder_away_right_after_a_choice_counts_as_left() {
        use Availability::*;
        let at = |path: &str, state| Some((PathBuf::from(path), state));
        let (a, b) = (at("A:/", Available), at("B:/", Unavailable));
        assert_eq!(transition(a.as_ref(), b.as_ref()), Some(Transition::Left));
        let b_up = at("B:/", Available);
        assert_eq!(transition(a.as_ref(), b_up.as_ref()), None);
        assert_eq!(
            transition(b.as_ref(), b_up.as_ref()),
            Some(Transition::Returned)
        );
        assert_eq!(transition(b.as_ref(), b.as_ref()), None);
        // The first folder chosen, away before the first poll that sees it.
        assert_eq!(transition(None, b.as_ref()), Some(Transition::Left));
        assert_eq!(transition(None, b_up.as_ref()), None);
    }

    #[test]
    fn scratchpad_events_notify_only_scratchpad() {
        let root = Path::new(r"C:\notes");
        let make = |paths: &[&str]| {
            let mut event = notify::Event::new(EventKind::Modify(ModifyKind::Data(
                notify::event::DataChange::Content,
            )));
            for path in paths {
                event = event.add_path(root.join(path));
            }
            Ok(event)
        };
        let scratch = make(&[".docdock/scratchpad.md"]);
        assert!(scratchpad_matters(root, &scratch));
        assert!(!matters(root, &scratch));

        let temp = make(&[".docdock/scratchpad.md.1-0.docdock-tmp"]);
        assert!(!scratchpad_matters(root, &temp));
        assert!(!matters(root, &temp));

        let note = make(&["note.md"]);
        assert!(matters(root, &note));
        assert!(!scratchpad_matters(root, &note));
    }

    #[test]
    fn watcher_ignores_access_events_and_notifies_both_on_errors_or_empty_paths() {
        let root = Path::new(r"C:\notes");
        let access = Ok(
            notify::Event::new(EventKind::Access(notify::event::AccessKind::Read))
                .add_path(root.join(".docdock/scratchpad.md"))
                .add_path(root.join("note.md")),
        );
        assert!(!matters(root, &access));
        assert!(!scratchpad_matters(root, &access));

        let empty = Ok(notify::Event::new(EventKind::Any));
        assert!(matters(root, &empty));
        assert!(scratchpad_matters(root, &empty));

        let failed: notify::Result<notify::Event> = Err(notify::Error::generic("lost"));
        assert!(matters(root, &failed));
        assert!(scratchpad_matters(root, &failed));
    }
}
