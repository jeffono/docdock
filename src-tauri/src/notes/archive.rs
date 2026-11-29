//! Explicit archiving in `_archived/` (decision 0016): a move that keeps the note's subfolders and
//! takes it off the pinned list, which Undo puts back until the panel hides.
use super::*;

/// The root folder of archived notes, compared ignoring case as Windows does.
pub(super) const ARCHIVE: &str = "_archived";

/// The note lies below the archive folder at the root.
fn archived(path: &str) -> bool {
    path.split_once('/')
        .is_some_and(|(first, _)| first.eq_ignore_ascii_case(ARCHIVE))
}
/// The folder of `path`, "" at the root.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}
fn hidden(path: &str) -> bool {
    path.split('/').any(|name| name.starts_with('.'))
}

/// The pinned list an archive changed from `before` to `after`, so Undo puts the items back in place.
struct Unpinned {
    root: PathBuf,
    archived: String,
    original: String,
    pinned: (String, String),
}
static UNPINNED: Mutex<Vec<Unpinned>> = Mutex::new(Vec::new());
fn unpinned() -> std::sync::MutexGuard<'static, Vec<Unpinned>> {
    UNPINNED.lock().unwrap_or_else(|e| e.into_inner())
}
/// The panel hid or the folder went away: as for a delete, Undo no longer brings pinned items back.
pub(super) fn forget() {
    unpinned().clear();
}

/// Moves the note `from` into the archive as `to`, which keeps its folders below `_archived/`
/// (`a/b/n.md` to `_archived/a/b/n.md`, or a free name there), creating the missing ones. As a move:
/// never over another file and only if it still holds `base`. Its pinned items go; if they cannot,
/// the answer is `PinnedNotRenamed`: the note is archived all the same. Answers its identity, for an
/// Undo, as `relocate_file` does.
fn archive_in(root: &Path, from: &str, to: &str, base: &str) -> Result<Option<String>, Error> {
    let mirrored = [ARCHIVE, folder_of(from)].join("/");
    if archived(from)
        || hidden(from)
        || !archived(to)
        || !same_name(
            Path::new(folder_of(to)),
            Path::new(mirrored.trim_end_matches('/')),
        )
    {
        return Err(Error::InvalidPath);
    }
    // A record taken after the panel hid (`forget`) would outlive the session that could undo it.
    let session = deleted().session;
    let moved = relocate_file(root, from, to, base, true, None)?;
    let change = std::cell::RefCell::new(None);
    edit_pinned(root, |text| {
        let edited = pinned::unpin(text, from);
        *change.borrow_mut() = (edited != text).then(|| (text.to_owned(), edited.clone()));
        edited
    })
    .map_err(|_| {
        eprintln!("[archive] pinned items not removed");
        Error::PinnedNotRenamed {
            path: to.to_owned(),
        }
    })?;
    if let Some(pinned) = change.into_inner() {
        // Held while inserting, so `forget_deleted` cannot clear in between.
        let trash = deleted();
        if trash.session != session {
            return Ok(moved);
        }
        let mut records = unpinned();
        records.retain(|r| r.root != root || !same_name(Path::new(&r.archived), Path::new(to)));
        records.push(Unpinned {
            root: root.to_owned(),
            archived: to.to_owned(),
            original: from.to_owned(),
            pinned,
        });
    }
    Ok(moved)
}
/// Moves the archived note `from` back as `to`, its path without `_archived/` (or a free name
/// there), recreating missing folders, as `archive_in` moves it. After an archive in this panel
/// session, as Undo, its pinned items come back under `to` (`PinnedNotRestored` if they cannot be);
/// otherwise any pinned items of the archived note follow it. `undo` and the answer as for
/// `relocate_file`: the identity an archive answered makes this its Undo.
fn unarchive_in(
    root: &Path,
    from: &str,
    to: &str,
    base: &str,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let Some((_, inside)) = from.split_once('/').filter(|_| archived(from)) else {
        return Err(Error::InvalidPath);
    };
    if archived(to)
        || hidden(to)
        || !same_name(Path::new(folder_of(to)), Path::new(folder_of(inside)))
    {
        return Err(Error::InvalidPath);
    }
    let moved = relocate_file(root, from, to, base, true, undo)?;
    let record = {
        let mut records = unpinned();
        records
            .iter()
            .position(|r| r.root == root && same_name(Path::new(&r.archived), Path::new(from)))
            .map(|at| records.remove(at))
    };
    match record {
        // Back where it came from, or a free name beside it if that was taken meanwhile: its items
        // return in place, under the name it took, without pinning the note that took the name.
        Some(record) => {
            let (before, after) = record.pinned;
            let at = |text: &str| pinned::rename(text, &record.original, to, ("", ""));
            repin(root, to, false, &at(&before), &at(&after))
        }
        _ => edit_pinned(root, |text| pinned::rename(text, from, to, ("", ""))).map_err(|_| {
            eprintln!("[unarchive] pinned items not moved");
            Error::PinnedNotRenamed {
                path: to.to_owned(),
            }
        }),
    }?;
    Ok(moved)
}
pub fn archive(app: &AppHandle, from: &str, to: &str, base: &str) -> Result<Option<String>, Error> {
    archive_in(&root(app)?, from, to, base)
}
pub fn unarchive(
    app: &AppHandle,
    from: &str,
    to: &str,
    base: &str,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let root = root(app)?;
    let moved = unarchive_in(&root, from, to, base, undo);
    follow(&root, from, to, &moved);
    moved
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Temp, deleting, pinned_setup};
    use super::*;

    fn base(root: &Path, path: &str) -> String {
        version(&fs::read(root.join(path)).unwrap())
    }
    fn archive(root: &Path, from: &str, to: &str) -> Result<(), Error> {
        archive_in(root, from, to, &base(root, from)).map(|_| ())
    }
    fn unarchive(root: &Path, from: &str, to: &str) -> Result<(), Error> {
        unarchive_in(root, from, to, &base(root, from), None).map(|_| ())
    }

    #[test]
    fn archiving_keeps_the_subfolders_and_unarchiving_recreates_them() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "body\r\n").unwrap();
        assert_eq!(archive(&t.0, "a/b/n.md", "_archived/a/b/n.md"), Ok(()));
        assert!(!exists(&t.0.join("a/b/n.md")));
        assert_eq!(
            fs::read_to_string(t.0.join("_archived/a/b/n.md")).unwrap(),
            "body\r\n"
        );
        fs::remove_dir_all(t.0.join("a")).unwrap();
        assert_eq!(unarchive(&t.0, "_archived/a/b/n.md", "a/b/n.md"), Ok(()));
        assert_eq!(
            fs::read_to_string(t.0.join("a/b/n.md")).unwrap(),
            "body\r\n"
        );
        assert!(!exists(&t.0.join("_archived/a/b/n.md")));
    }
    #[test]
    fn a_note_archived_at_the_root_unarchives_to_the_root() {
        let t = Temp::new();
        fs::create_dir(t.0.join("_Archived")).unwrap();
        fs::write(t.0.join("_Archived/n.md"), "body").unwrap();
        assert_eq!(unarchive(&t.0, "_Archived/n.md", "n.md"), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("n.md")).unwrap(), "body");
    }
    #[test]
    fn archiving_a_note_changed_since_it_was_read_moves_nothing_and_creates_no_folder() {
        let t = Temp::new();
        fs::create_dir(t.0.join("a")).unwrap();
        fs::write(t.0.join("a/n.md"), "read").unwrap();
        let read = base(&t.0, "a/n.md");
        fs::write(t.0.join("a/n.md"), "external").unwrap();
        let archived = archive_in(&t.0, "a/n.md", "_archived/a/n.md", &read);
        assert_eq!(archived, Err(Error::RenameConflict));
        assert_eq!(fs::read_to_string(t.0.join("a/n.md")).unwrap(), "external");
        assert!(!exists(&t.0.join("_archived")));
    }
    #[test]
    fn archiving_never_takes_an_existing_name() {
        let t = Temp::new();
        fs::create_dir(t.0.join("_archived")).unwrap();
        fs::write(t.0.join("_archived/n.md"), "old").unwrap();
        fs::write(t.0.join("n.md"), "new").unwrap();
        assert_eq!(
            archive(&t.0, "n.md", "_archived/n.md"),
            Err(Error::RenameConflict)
        );
        assert_eq!(archive(&t.0, "n.md", "_archived/n 2.md"), Ok(()));
        assert_eq!(
            fs::read_to_string(t.0.join("_archived/n.md")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(t.0.join("_archived/n 2.md")).unwrap(),
            "new"
        );
    }
    #[test]
    fn archiving_refuses_a_folder_that_does_not_mirror_the_note() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a")).unwrap();
        fs::write(t.0.join("a/n.md"), "body").unwrap();
        for to in ["_archived/n.md", "_archived/b/n.md", "b/n.md", "a/n2.md"] {
            assert_eq!(archive(&t.0, "a/n.md", to), Err(Error::InvalidPath), "{to}");
        }
        assert_eq!(archive(&t.0, "a/n.md", "_ARCHIVED/A/n.md"), Ok(()));
        for to in ["b/n.md", "n.md", "_archived/a/n.md"] {
            assert_eq!(
                unarchive(&t.0, "_ARCHIVED/A/n.md", to),
                Err(Error::InvalidPath),
                "{to}"
            );
        }
    }
    #[test]
    fn undoing_an_archive_puts_the_pinned_items_back_in_place() {
        // Another test's panel hide would forget the record.
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body").unwrap();
        let list = "# Mine\r\n- [A](a.md)\r\n- [C](c.md)\r\n";
        fs::write(root.join(PINNED), list).unwrap();
        assert_eq!(archive(&root, "a.md", "_archived/a.md"), Ok(()));
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "# Mine\r\n- [C](c.md)\r\n"
        );
        assert_eq!(unarchive(&root, "_archived/a.md", "a.md"), Ok(()));
        assert_eq!(fs::read_to_string(root.join(PINNED)).unwrap(), list);
    }
    #[test]
    fn undoing_an_archive_to_a_free_name_pins_that_name_not_the_note_that_took_the_old_one() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body").unwrap();
        fs::write(
            root.join(PINNED),
            "- [A](a.md)
- [C](c.md)
",
        )
        .unwrap();
        assert_eq!(archive(&root, "a.md", "_archived/a.md"), Ok(()));
        fs::write(root.join("a.md"), "newer").unwrap();
        assert_eq!(unarchive(&root, "_archived/a.md", "a 2.md"), Ok(()));
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [A](a%202.md)
- [C](c.md)
"
        );
    }
    #[test]
    fn unarchiving_after_the_panel_hid_leaves_the_pinned_list_as_it_is() {
        let _serial = deleting();
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::write(root.join("a.md"), "body").unwrap();
        fs::write(root.join(PINNED), "- [A](a.md)\n- [C](c.md)\n").unwrap();
        assert_eq!(archive(&root, "a.md", "_archived/a.md"), Ok(()));
        forget_deleted();
        assert_eq!(unarchive(&root, "_archived/a.md", "a.md"), Ok(()));
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [C](c.md)\n"
        );
    }
    #[test]
    fn an_image_only_an_archived_note_uses_stays_in_use() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("attachments")).unwrap();
        fs::write(t.0.join("attachments/map.png"), b"fixture").unwrap();
        fs::write(t.0.join("n.md"), "![Map](attachments/map.png)").unwrap();
        // Its link is rewritten for the new folder, as the UI does after the move.
        assert_eq!(archive(&t.0, "n.md", "_archived/n.md"), Ok(()));
        fs::write(t.0.join("_archived/n.md"), "![Map](../attachments/map.png)").unwrap();
        assert!(unused_images_in(&t.0, None, None).unwrap().is_empty());
    }
    #[test]
    fn deleting_a_note_leaves_an_image_an_archived_note_also_uses() {
        let _serial = deleting();
        let t = Temp::new();
        stamp(&t.0).unwrap();
        fs::create_dir_all(t.0.join("attachments")).unwrap();
        fs::create_dir_all(t.0.join("_archived")).unwrap();
        fs::write(t.0.join("attachments/map.png"), b"fixture").unwrap();
        fs::write(t.0.join("n.md"), "![Map](attachments/map.png)").unwrap();
        fs::write(
            t.0.join("_archived/old.md"),
            "![Map](../attachments/map.png)",
        )
        .unwrap();
        let refused = |_: &Path| Err(io::ErrorKind::Unsupported.into());
        let removal = delete_note_in(&t.0, "n.md", refused, |_| Ok(false)).unwrap();
        assert_eq!(removal.images, 0);
    }
}
