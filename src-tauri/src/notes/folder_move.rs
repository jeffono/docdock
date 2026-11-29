//! Move on a folder label: the folder goes whole into another folder in one rename under the save
//! lock, and its pinned items and collapsed state follow. The UI rewrites the moved notes' links.
use super::*;

/// A folder name listing shows and Windows keeps as written, at every level.
fn shown_folder(path: &str) -> bool {
    path.split('/')
        .all(|name| !name.starts_with('.') && windows_name(name))
}
/// The folder of `path`, "" at the root.
fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}
/// `_archived` and its folders, which only Archive and Unarchive reach (decision 0016).
fn archive(path: &str) -> bool {
    path.split('/')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(archive::ARCHIVE))
}

/// Moves the folder `from` with everything in it to `to`, a new name in another existing folder, never
/// over anything: a taken name, or one where an Undo would put a deleted item back, answers
/// `RenameConflict`; a folder holding such an item answers `FolderUndoPending`. Never into itself or a
/// folder below it, and never into or out of `_archived`. Pinned items and the collapsed state of what
/// it holds follow; if the pinned items cannot, the answer is `PinnedNotRenamed`: the folder is moved
/// all the same.
///
/// `undo`: the identity `folder_identity` answered for `from` after the move this takes back. Only that folder
/// goes, not another that took its path since (`MovedSince`), and missing folders above `to` are
/// created again inside `root`, as Unarchive does.
fn move_folder_in(root: &Path, from: &str, to: &str, undo: Option<&str>) -> Result<(), Error> {
    if !shown_folder(from)
        || !shown_folder(to)
        || archive(from)
        || archive(to)
        || to.eq_ignore_ascii_case(PINNED)
        || moved_into(to, from, "").is_some()
        || same_name(Path::new(parent_of(from)), Path::new(parent_of(to)))
    {
        return Err(Error::InvalidPath);
    }
    let (source, target) = (checked(from, |_| true)?, checked(to, |_| true)?);
    {
        let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        // Undo of a deleted note or folder, from the Recycle Bin or the notes folder's own trash,
        // puts it back at its path: one inside the folder, whose place would be gone, or one the
        // folder would then hold, which another name avoids.
        let deleted = undo_paths(root);
        if deleted
            .iter()
            .any(|path| moved_into(path, from, from).is_some())
        {
            return Err(Error::FolderUndoPending);
        }
        if deleted
            .iter()
            .any(|path| moved_into(path, to, to).is_some())
        {
            return Err(Error::RenameConflict);
        }
        let (source, mut held) = hold_folder(root, source).map_err(|error| {
            if undo.is_some() && !root.join(source).is_dir() {
                Error::MovedSince
            } else {
                error
            }
        })?;
        // Refuse short-name aliases: pinned items and collapsed keys must name the folder moved.
        let real = source.canonicalize()?;
        if !same_name(&source, &real) {
            return Err(Error::InvalidPath);
        }
        // Keep its parents held; the folder itself must be free to move.
        let own = held.pop().ok_or(Error::InvalidPath)?;
        if let Some(moved) = undo
            && platform::file_id(&own)? != moved
        {
            return Err(Error::MovedSince);
        }
        drop(own);
        let parent = target.parent().unwrap_or(Path::new(""));
        if undo.is_some() {
            ensure_folders(&root.canonicalize()?, parent)?;
        }
        let (folder, _held_target) = hold_folder(root, parent)?;
        // As for the source: a short-name alias could name `.docdock`, `_archived`, a folder below
        // the one moved or one a deleted note reserves, past the checks on the name as written.
        // The root itself is held as its canonical form already.
        if !parent.as_os_str().is_empty() && !same_name(&folder, &folder.canonicalize()?) {
            return Err(Error::InvalidPath);
        }
        let target = folder.join(target.file_name().ok_or(Error::InvalidPath)?);
        // Holding the editors' registry through the move: no editor holds a note inside, and none
        // can start one until it ends.
        crate::floating::with_folder_unedited(from, || {
            // Without replacing, `MoveFileExW` refuses a taken name. Waiting for a file inside to close
            // holds the registry for at most `MOVE_PATIENCE`'s sum.
            move_patiently(&source, &target).map_err(|error| {
                if exists(&target) {
                    Error::RenameConflict
                } else {
                    error.into()
                }
            })
        })
        .ok_or(Error::FolderEditing)??;
    }
    // Best effort: a lost collapsed state only shows a card open or a group expanded.
    let _ = update_collapsed(root, |collapsed| {
        *collapsed = collapsed
            .iter()
            .map(|path| moved_into(path, from, to).unwrap_or_else(|| path.clone()))
            .collect();
    });
    rename_collapsed_folder(root, from, to);
    edit_pinned(root, |text| {
        pinned::parse(text)
            .iter()
            .filter(|item| item.kind == Kind::Note)
            .filter_map(|item| Some((&item.target, moved_into(&item.target, from, to)?)))
            .fold(text.to_owned(), |text, (target, moved)| {
                pinned::rename(&text, target, &moved, ("", ""))
            })
    })
    .map_err(|_| {
        eprintln!("[move] pinned items of a folder not moved");
        Error::PinnedNotRenamed {
            path: to.to_owned(),
        }
    })
}
/// What tells the folder at `path` from another that takes its path later: its file identity, read
/// under the save lock, so no move of the app's own runs meanwhile. `None` if it cannot be read.
fn folder_identity(root: &Path, path: &str) -> Option<String> {
    let _guard = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let (_, held) = hold_folder(root, checked(path, |_| true).ok()?).ok()?;
    platform::file_id(held.last()?).ok()
}
/// Moves the folder `from` to `to`, as Undo with `undo` (see `move_folder_in`); post-its and images
/// open from inside it follow. Answers the folder's identity where it went, for an Undo; `None` when
/// it cannot be read, and then no Undo is offered.
pub fn move_folder(
    app: &AppHandle,
    from: &str,
    to: &str,
    undo: Option<&str>,
) -> Result<Option<String>, Error> {
    let root = root(app)?;
    let moved = move_folder_in(&root, from, to, undo);
    if matches!(moved, Ok(()) | Err(Error::PinnedNotRenamed { .. })) {
        crate::floating::notes_changed_requested(
            Some(root.to_path_buf()),
            vec![(from.to_owned(), to.to_owned())],
        );
    }
    moved.map(|()| folder_identity(&root, to))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{
        Temp, delete, deleting, mklink, pinned_setup, refused_bin, trash_note,
    };
    use super::*;

    #[test]
    fn a_folder_moves_whole_with_its_notes_and_images() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b/attachments")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "body").unwrap();
        fs::write(t.0.join("a/b/attachments/i.png"), b"png").unwrap();
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        assert!(!exists(&t.0.join("a/b")));
        assert!(t.0.join("a").is_dir());
        assert_eq!(fs::read_to_string(t.0.join("x/b/n.md")).unwrap(), "body");
        assert_eq!(fs::read(t.0.join("x/b/attachments/i.png")).unwrap(), b"png");
    }
    #[test]
    fn a_folder_never_moves_over_a_taken_name() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir_all(t.0.join("x/B")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "mine").unwrap();
        fs::write(t.0.join("x/B/n.md"), "theirs").unwrap();
        fs::write(t.0.join("x/file"), "a file").unwrap();
        assert_eq!(
            move_folder_in(&t.0, "a/b", "x/b", None),
            Err(Error::RenameConflict)
        );
        fs::rename(t.0.join("a/b"), t.0.join("a/file")).unwrap();
        assert_eq!(
            move_folder_in(&t.0, "a/file", "x/file", None),
            Err(Error::RenameConflict)
        );
        assert_eq!(fs::read_to_string(t.0.join("a/file/n.md")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(t.0.join("x/B/n.md")).unwrap(), "theirs");
        assert_eq!(fs::read_to_string(t.0.join("x/file")).unwrap(), "a file");
    }
    #[test]
    fn a_folder_never_moves_into_itself_or_below_ignoring_case() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b/c")).unwrap();
        for to in ["A/b", "a/b/b", "A/B/c/b", "a/x"] {
            assert_eq!(
                move_folder_in(&t.0, "a/b", to, None),
                Err(Error::InvalidPath),
                "{to}"
            );
        }
        assert!(t.0.join("a/b/c").is_dir());
    }
    #[test]
    fn a_folder_never_moves_into_or_out_of_the_archive_or_hidden_folders() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("_Archived/old")).unwrap();
        fs::create_dir_all(t.0.join("a/.hidden")).unwrap();
        fs::create_dir(t.0.join("b")).unwrap();
        for (from, to) in [
            ("b", "_archived/b"),
            ("b", "_ARCHIVED/old/b"),
            ("_Archived/old", "old"),
            ("_Archived", "a/_Archived"),
            ("b", "a/.hidden/b"),
            ("a/.hidden", ".hidden"),
            ("b", "../b"),
            ("b", "_pinned.md"),
            ("b", "a/con"),
        ] {
            assert_eq!(
                move_folder_in(&t.0, from, to, None),
                Err(Error::InvalidPath),
                "{from} -> {to}"
            );
        }
        assert!(t.0.join("b").is_dir());
        assert!(t.0.join("_Archived/old").is_dir());
    }
    #[test]
    fn a_folder_moves_only_into_folders_that_exist_inside_the_notes_folder() {
        let t = Temp::new();
        let root = t.0.join("notes");
        let outside = t.0.join("outside");
        fs::create_dir_all(root.join("b")).unwrap();
        fs::create_dir(&outside).unwrap();
        assert!(mklink(&["/J"], &root.join("link"), &outside));
        for to in ["missing/b", "link/b"] {
            assert!(move_folder_in(&root, "b", to, None).is_err(), "{to}");
        }
        assert!(move_folder_in(&root, "link", "b/link", None).is_err());
        assert!(root.join("b").is_dir());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }
    #[test]
    fn a_folder_never_takes_the_path_of_a_deleted_note_kept_for_undo() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir_all(t.0.join("x/b")).unwrap();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::write(t.0.join("x/b/n.md"), "deleted").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "x/b/n.md"), Ok(true));
        fs::remove_dir(t.0.join("x/b")).unwrap();
        assert_eq!(
            move_folder_in(&t.0, "a/b", "x/b", None),
            Err(Error::RenameConflict)
        );
        assert!(t.0.join("a/b").is_dir());
        forget_deleted();
    }
    #[test]
    fn a_folder_holding_a_deleted_note_kept_for_undo_stays_for_its_undo() {
        let _serial = deleting();
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "deleted").unwrap();
        assert_eq!(delete(&t.0, &t.0.join("bin"), "a/b/n.md"), Ok(true));
        assert_eq!(
            move_folder_in(&t.0, "a/b", "x/b", None),
            Err(Error::FolderUndoPending)
        );
        assert!(t.0.join("a/b").is_dir());
        forget_deleted();
    }
    #[test]
    fn a_folder_holding_an_item_deleted_to_its_own_trash_stays_for_its_undo() {
        let _serial = deleting();
        let t = Temp::new();
        stamp(&t.0).unwrap();
        fs::create_dir_all(t.0.join("a/b/c")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "deleted").unwrap();
        fs::write(t.0.join("a/b/c/o.md"), "deleted too").unwrap();
        trash_note(&t.0, "a/b/n.md");
        let folder = delete_folder_in(&t.0, "a/b/c", refused_bin).unwrap();
        assert!(folder.trash.is_some());
        assert_eq!(
            move_folder_in(&t.0, "a", "x/a", None),
            Err(Error::FolderUndoPending)
        );
        assert!(t.0.join("a/b").is_dir());
        // Once the panel hid, the trash keeps the items but no Undo needs the folder.
        forget_deleted();
        assert_eq!(move_folder_in(&t.0, "a", "x/a", None), Ok(()));
    }
    #[test]
    fn undo_never_takes_back_another_folder_that_took_the_path_since() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        let moved = folder_identity(&t.0, "x/b").unwrap();
        fs::rename(t.0.join("x/b"), t.0.join("x/away")).unwrap();
        fs::create_dir(t.0.join("x/b")).unwrap();
        assert_eq!(
            move_folder_in(&t.0, "x/b", "a/b", Some(&moved)),
            Err(Error::MovedSince)
        );
        assert!(t.0.join("x/b").is_dir());
        assert!(!t.0.join("a/b").exists());
    }
    #[test]
    fn undo_creates_again_the_folder_the_moved_one_left() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "body").unwrap();
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        let moved = folder_identity(&t.0, "x/b").unwrap();
        fs::remove_dir(t.0.join("a")).unwrap();
        assert_eq!(move_folder_in(&t.0, "x/b", "a/b", Some(&moved)), Ok(()));
        assert_eq!(fs::read_to_string(t.0.join("a/b/n.md")).unwrap(), "body");
    }
    #[test]
    fn a_folder_holding_an_item_emptied_from_its_own_trash_moves() {
        let _serial = deleting();
        let t = Temp::new();
        stamp(&t.0).unwrap();
        fs::create_dir_all(t.0.join("a")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/n.md"), "deleted").unwrap();
        let id = trash_note(&t.0, "a/n.md");
        assert_eq!(empty_trash_in(&t.0, &[id]), Ok(()));
        assert_eq!(move_folder_in(&t.0, "a", "x/a", None), Ok(()));
        forget_deleted();
    }
    #[test]
    fn a_folder_never_takes_the_path_of_an_item_in_its_own_trash_kept_for_undo() {
        let _serial = deleting();
        let t = Temp::new();
        stamp(&t.0).unwrap();
        fs::create_dir_all(t.0.join("x/b")).unwrap();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::write(t.0.join("x/b/n.md"), "deleted").unwrap();
        let id = trash_note(&t.0, "x/b/n.md");
        fs::remove_dir(t.0.join("x/b")).unwrap();
        assert_eq!(
            move_folder_in(&t.0, "a/b", "x/b", None),
            Err(Error::RenameConflict)
        );
        // Restored, it no longer reserves anything.
        assert_eq!(restore_trashed_in(&t.0, &id, true), Ok("x/b/n.md".into()));
        fs::remove_file(t.0.join("x/b/n.md")).unwrap();
        fs::remove_dir(t.0.join("x/b")).unwrap();
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        forget_deleted();
    }
    #[test]
    fn a_folder_moved_back_where_its_name_was_taken_takes_another_with_its_pinned_items() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir(root.join("x")).unwrap();
        fs::write(root.join("a/b/n.md"), "body").unwrap();
        fs::write(
            root.join(PINNED),
            "- [N](a/b/n.md)
",
        )
        .unwrap();
        update_collapsed_groups(&root, |keys| {
            keys.insert("folder:a/b".into());
        })
        .unwrap();
        assert_eq!(move_folder_in(&root, "a/b", "x/b", None), Ok(()));
        fs::create_dir(root.join("a/B")).unwrap();
        assert_eq!(
            move_folder_in(&root, "x/b", "a/b", None),
            Err(Error::RenameConflict)
        );
        assert_eq!(move_folder_in(&root, "x/b", "a/b 2", None), Ok(()));
        assert_eq!(fs::read_to_string(root.join("a/b 2/n.md")).unwrap(), "body");
        assert!(root.join("a/B").is_dir());
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [N](a/b%202/n.md)
"
        );
        assert_eq!(
            read_collapsed_groups(&root).unwrap(),
            BTreeSet::from(["folder:a/b 2".to_owned()])
        );
    }
    #[test]
    fn a_link_revert_after_moving_back_never_overwrites_a_note_changed_since_it_was_read() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "[o](../../o.md)").unwrap();
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        assert_eq!(move_folder_in(&t.0, "x/b", "a/b", None), Ok(()));
        // Undo read the note to put its text from before the move back; another app wrote since.
        let read = version(&fs::read(t.0.join("a/b/n.md")).unwrap());
        fs::write(t.0.join("a/b/n.md"), "external").unwrap();
        let reverted = write_note_in(&t.0, "a/b/n.md", "[o](../o.md)", &read, false);
        assert_eq!(reverted, Ok(Saved::Conflict));
        assert_eq!(
            fs::read_to_string(t.0.join("a/b/n.md")).unwrap(),
            "external"
        );
    }
    #[test]
    fn a_folder_moves_once_a_file_another_process_held_open_inside_closes() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        fs::create_dir(t.0.join("x")).unwrap();
        fs::write(t.0.join("a/b/n.md"), "just saved").unwrap();
        // As a scanner opening the note just saved; Windows refuses the folder's rename meanwhile.
        let open = fs::File::open(t.0.join("a/b/n.md")).unwrap();
        let held = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(open);
        });
        assert_eq!(move_folder_in(&t.0, "a/b", "x/b", None), Ok(()));
        held.join().unwrap();
        assert_eq!(
            fs::read_to_string(t.0.join("x/b/n.md")).unwrap(),
            "just saved"
        );
    }
    #[test]
    fn pinned_items_and_collapsed_state_inside_follow_the_folder() {
        let t = Temp::new();
        let (root, _) = pinned_setup(&t);
        fs::create_dir_all(root.join("a/b/c")).unwrap();
        fs::create_dir(root.join("x")).unwrap();
        fs::write(root.join("a/b/c/n.md"), "body").unwrap();
        fs::write(
            root.join(PINNED),
            "- [N](A/b/c/n.md)\n- [O](a/bb/o.md)\n- [W](https://e.com/a/b/w.md)\n",
        )
        .unwrap();
        update_collapsed(&root, |set| {
            set.extend(["a/B/c/n.md".to_owned(), "a/bb/o.md".to_owned()]);
        })
        .unwrap();
        update_collapsed_groups(&root, |keys| {
            keys.extend([
                "folder:a/b".into(),
                "folder:A/b/c".into(),
                "folder:a/bb".into(),
            ]);
        })
        .unwrap();
        assert_eq!(move_folder_in(&root, "a/b", "x/b", None), Ok(()));
        assert_eq!(
            fs::read_to_string(root.join(PINNED)).unwrap(),
            "- [N](x/b/c/n.md)\n- [O](a/bb/o.md)\n- [W](https://e.com/a/b/w.md)\n"
        );
        let (dir, _held) = held_derived_dir(&root).unwrap();
        assert_eq!(
            read_collapsed(&dir).unwrap(),
            BTreeSet::from(["x/b/c/n.md".to_owned(), "a/bb/o.md".to_owned()])
        );
        assert_eq!(
            read_collapsed_groups(&root).unwrap(),
            BTreeSet::from([
                "folder:x/b".to_owned(),
                "folder:x/b/c".to_owned(),
                "folder:a/bb".to_owned()
            ])
        );
    }
    #[test]
    fn a_folder_moved_to_the_root_reports_pinned_items_that_cannot_follow() {
        let t = Temp::new();
        fs::create_dir_all(t.0.join("a/b")).unwrap();
        // A folder under the pinned name cannot be read or written as the list.
        fs::create_dir(t.0.join(PINNED)).unwrap();
        assert_eq!(
            move_folder_in(&t.0, "a/b", "b", None),
            Err(Error::PinnedNotRenamed { path: "b".into() })
        );
        assert!(t.0.join("b").is_dir());
    }
}
