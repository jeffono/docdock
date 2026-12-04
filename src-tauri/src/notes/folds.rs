//! Folded headings stay in the notes folder with other derived state (decision 0009).
use super::*;
use std::collections::BTreeMap;

const FILE: &str = "folds.json";
static FOLDS: Mutex<()> = Mutex::new(());

type Folds = BTreeMap<String, BTreeSet<String>>;

fn note_key(root: &Path, path: &str) -> Result<String, Error> {
    let canonical = root.canonicalize()?;
    let note = resolve_below(&canonical, path, markdown)?;
    Ok(relative(&canonical, &note))
}

/// `current` names the note under `SAVING`, so a rename or move cannot come between: a post-it's
/// note is read from its registration only then.
pub(super) fn get_in(
    root: &Path,
    current: impl FnOnce() -> Result<String, Error>,
) -> Result<Vec<String>, Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let path = note_key(root, &current()?)?;
    let (dir, _held) = held_derived_dir(root)?;
    let mut folds: Folds = read_derived_json(&dir, FILE)?;
    Ok(folds
        .remove(&path)
        .unwrap_or_default()
        .into_iter()
        .collect())
}

fn update(root: &Path, change: impl FnOnce(&mut Folds)) -> Result<(), Error> {
    let _guard = FOLDS.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _held) = held_derived_dir(root)?;
    let mut folds: Folds = read_derived_json(&dir, FILE)?;
    let before = folds.clone();
    change(&mut folds);
    if folds != before {
        let bytes = serde_json::to_vec(&folds).map_err(Error::unexpected)?;
        too_large(bytes.len() as u64)?;
        write_atomic(&dir.join(FILE), &bytes)?;
    }
    Ok(())
}

pub(super) fn set_in(
    root: &Path,
    current: impl FnOnce() -> Result<String, Error>,
    keys: Vec<String>,
) -> Result<(), Error> {
    // Order the write with DocDock's file moves and deletes, so a late write to an old path fails.
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let path = note_key(root, &current()?)?;
    update(root, |folds| {
        if keys.is_empty() {
            folds.remove(&path);
        } else {
            folds.insert(path, keys.into_iter().collect());
        }
    })
}

/// The panel's: refused once another folder or space was chosen after `chosen` (`issued`).
pub fn get(app: &AppHandle, chosen: u64, path: &str) -> Result<Vec<String>, Error> {
    let _issued = issued(chosen)?;
    get_in(&root(app)?, || Ok(path.to_owned()))
}

pub fn set(app: &AppHandle, chosen: u64, path: &str, keys: Vec<String>) -> Result<(), Error> {
    let _issued = issued(chosen)?;
    set_in(&root(app)?, || Ok(path.to_owned()), keys)
}

pub(crate) fn rename_note(root: &Path, from: &str, to: &str) {
    let _ = update(root, |folds| {
        if let Some(path) = folds
            .keys()
            .find(|path| same_name(Path::new(path), Path::new(from)))
            .cloned()
            && let Some(keys) = folds.remove(&path)
        {
            folds.insert(to.to_owned(), keys);
        }
    });
}

pub(crate) fn rename_folder(root: &Path, from: &str, to: &str) {
    let _ = update(root, |folds| {
        let mut moved = BTreeMap::new();
        folds.retain(|path, keys| {
            if let Some(target) = moved_into(path, from, to).filter(|target| target != to) {
                moved.insert(target, std::mem::take(keys));
                false
            } else {
                true
            }
        });
        folds.extend(moved);
    });
}

pub(super) fn delete_note(root: &Path, path: &str) {
    let _ = update(root, |folds| {
        folds.remove(path);
    });
}

pub(super) fn delete_folder(root: &Path, folder: &str) {
    let _ = update(root, |folds| {
        folds.retain(|path, _| !inside_folder(path, folder));
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Temp, deleting, refused_bin, trash_note};
    use super::*;

    fn create(root: &Path, path: &str) {
        let note = root.join(path);
        fs::create_dir_all(note.parent().unwrap()).unwrap();
        fs::write(note, "body").unwrap();
    }

    fn fold(root: &Path, path: &str) {
        create(root, path);
        set_in(root, || Ok(path.to_owned()), vec!["heading".into()]).unwrap();
    }

    fn stored(root: &Path) -> Folds {
        read_derived_json(&root.join(DERIVED), FILE).unwrap()
    }

    #[test]
    fn roundtrip_sorts_and_deduplicates_keys_inside_the_notes_folder() {
        let t = Temp::new();
        let path = "private/Note.md";
        create(&t.0, path);
        set_in(
            &t.0,
            || Ok(path.to_owned()),
            vec!["z".into(), "a".into(), "z".into()],
        )
        .unwrap();
        assert_eq!(get_in(&t.0, || Ok(path.to_owned())).unwrap(), ["a", "z"]);
        assert_eq!(
            fs::read_to_string(t.0.join(DERIVED).join(FILE)).unwrap(),
            r#"{"private/Note.md":["a","z"]}"#
        );
    }

    #[test]
    fn a_note_refused_under_saving_is_never_written() {
        let t = Temp::new();
        fold(&t.0, "note.md");
        let refused = set_in(&t.0, || Err(Error::FolderChanged), vec!["other".into()]);
        assert!(matches!(refused, Err(Error::FolderChanged)));
        assert_eq!(
            stored(&t.0)["note.md"],
            BTreeSet::from(["heading".to_owned()])
        );
    }

    #[test]
    fn empty_set_removes_the_entry() {
        let t = Temp::new();
        fold(&t.0, "note.md");
        set_in(&t.0, || Ok("note.md".to_owned()), vec![]).unwrap();
        assert!(stored(&t.0).is_empty());
    }

    #[test]
    fn unchanged_set_does_not_replace_the_file() {
        let t = Temp::new();
        fold(&t.0, "note.md");
        let _held = platform::hold_plain_file(&t.0.join(DERIVED).join(FILE)).unwrap();
        set_in(
            &t.0,
            || Ok("note.md".to_owned()),
            vec!["heading".into(), "heading".into()],
        )
        .unwrap();
    }

    #[test]
    fn corrupt_state_is_preserved() {
        let t = Temp::new();
        create(&t.0, "note.md");
        let (dir, _held) = held_derived_dir(&t.0).unwrap();
        let path = dir.join(FILE);
        fs::write(&path, "broken").unwrap();
        assert!(set_in(&t.0, || Ok("note.md".to_owned()), vec!["heading".into()]).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "broken");
    }

    #[test]
    fn a_missing_notes_folder_is_never_recreated() {
        let t = Temp::new();
        let root = t.0.join("missing");
        assert!(set_in(&root, || Ok("note.md".to_owned()), vec!["heading".into()]).is_err());
        assert!(!root.exists());
    }

    #[test]
    fn note_rename_remaps_its_folds() {
        let t = Temp::new();
        fold(&t.0, "before.md");
        rename_note_in(&t.0, "before.md", "after.md", &version(b"body"), ("", "")).unwrap();
        assert_eq!(stored(&t.0).into_keys().collect::<Vec<_>>(), ["after.md"]);
    }

    #[test]
    fn moving_a_note_to_another_folder_remaps_its_folds() {
        let t = Temp::new();
        fold(&t.0, "note.md");
        fs::create_dir(t.0.join("folder")).unwrap();
        move_note_in(&t.0, "note.md", "folder/note.md", &version(b"body"), None).unwrap();
        assert_eq!(
            get_in(&t.0, || Ok("folder/note.md".to_owned())).unwrap(),
            ["heading"]
        );
    }

    #[test]
    fn folder_rename_remaps_descendants_only() {
        let t = Temp::new();
        fold(&t.0, "dir/sub/note.md");
        fold(&t.0, "dirs/note.md");
        rename_folder(&t.0, "dir", "new");
        assert_eq!(
            stored(&t.0).into_keys().collect::<Vec<_>>(),
            ["dirs/note.md", "new/sub/note.md"]
        );
    }

    #[test]
    fn trashing_a_note_drops_its_folds() {
        let _deleting = deleting();
        let t = Temp::new();
        fold(&t.0, "note.md");
        trash_note(&t.0, "note.md");
        assert!(stored(&t.0).is_empty());
    }

    #[test]
    fn trashing_a_folder_drops_only_descendant_folds() {
        let _deleting = deleting();
        let t = Temp::new();
        fold(&t.0, "dir/sub/note.md");
        fold(&t.0, "dirs/note.md");
        delete_folder_in(&t.0, "dir", refused_bin).unwrap();
        assert_eq!(
            stored(&t.0).into_keys().collect::<Vec<_>>(),
            ["dirs/note.md"]
        );
    }
}
