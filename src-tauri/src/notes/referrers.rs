//! Rewriting the links other notes hold to a moved note or folder (decision 0018). Rust preselects
//! every listed note whose text mentions a moved name, so the UI's rule, with the one Markdown parser,
//! decides what to rewrite; the rewrites come back here to be written only in the folder the move
//! happened in, named by a token taken before it, and never into a note an editor holds.
use super::*;
use crate::attachments::Folded;

/// A note that mentions a moved name, with the version `rewrite_links` expects as its base.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Referrer {
    path: String,
    text: String,
    version: String,
}

/// What a scan found: the notes that mention a moved name and how many notes or subfolders it could
/// not examine (unreadable, too large, not UTF-8).
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Referrers {
    notes: Vec<Referrer>,
    skipped: usize,
}

/// The notes folder now, as a token that names it only while it stays chosen: the choices counted
/// (`folder_choices`) and its marker id. Choosing again, even the same folder, makes another. Read
/// under `SAVING`, which a choice holds from the settings change to the count.
fn folder_token(chosen: u64, root: &Path) -> Result<String, Error> {
    let id = read_marker(root)?.ok_or(Error::FolderUnrecognized)?;
    Ok(format!("{chosen}:{id}"))
}

/// The token of the notes folder now, which the UI takes before a move and passes to every later
/// step of its link rewrites.
pub fn token(app: &AppHandle) -> Result<String, Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    folder_token(folder_choices(), &root(app)?)
}

/// The notes folder, only while it is still the one `folder` names: `FolderChanged` otherwise. The
/// handle the answer holds keeps it from being renamed meanwhile.
fn root_named(app: &AppHandle, folder: &str) -> Result<Root, Error> {
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let root = root(app)?;
    if folder_token(folder_choices(), &root)? != folder {
        return Err(Error::FolderChanged);
    }
    Ok(root)
}

pub fn referrers(app: &AppHandle, folder: &str, names: &[String]) -> Result<Referrers, Error> {
    let (notes, skipped) = referrers_in(&root_named(app, folder)?.real()?, names)?;
    Ok(Referrers { notes, skipped })
}

/// The texts and versions of the notes `paths`, read as a scan reads them, for an Undo, only in the
/// folder `folder` names. A note that cannot be read is left out.
pub fn link_texts(app: &AppHandle, folder: &str, paths: &[String]) -> Result<Vec<Referrer>, Error> {
    let real = root_named(app, folder)?.real()?;
    Ok(paths
        .iter()
        .filter_map(|path| {
            let text = read_text(&real, path).ok()?;
            Some(Referrer {
                version: version(text.as_bytes()),
                path: path.clone(),
                text,
            })
        })
        .collect())
}

fn read_text(real: &Path, path: &str) -> Result<String, Error> {
    let (_, bytes) = read_resolved(real, path, markdown, true)?;
    String::from_utf8(bytes).map_err(|_| Error::NotUtf8)
}

/// Whether nothing is at `path` any more: only a missing file, not one that cannot be reached.
fn gone(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// The notes below `real` (`Root::real`), as the listing finds them, whose text, raw or
/// percent-decoded, contains any of `names` ignoring case, and how many notes and subfolders could
/// not be examined. Each note is read as `open` reads it; one that cannot be (too large, not UTF-8,
/// denied, swapped for a link) counts as not examined, unless it is gone, and a text that mentions
/// no name is dropped as soon as it is read.
fn referrers_in(real: &Path, names: &[String]) -> Result<(Vec<Referrer>, usize), Error> {
    let names: Vec<String> = names
        .iter()
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase())
        .collect();
    if names.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let listing = list(real)?;
    let mut skipped = listing.skipped.len();
    let mut found = Vec::new();
    for note in listing.notes {
        let Ok(text) = read_text(real, &note.path) else {
            if !gone(&real.join(&note.path)) {
                skipped += 1;
            }
            continue;
        };
        let folded = Folded::new(&text);
        if names.iter().any(|name| folded.mentions(name)) {
            found.push(Referrer {
                version: version(text.as_bytes()),
                path: note.path,
                text,
            });
        }
    }
    Ok((found, skipped))
}

/// One note's new text from the UI, to be written only over the version `base` it was made from.
#[derive(Deserialize, Debug)]
pub struct LinkChange {
    path: String,
    content: String,
    base: String,
}

/// What became of one `LinkChange`: `written` only when the version `base` was replaced; `same` when
/// the note already held the new text under another version, so nothing of the rewrite's is there to
/// undo; `editing` when the panel or a post-it holds the note's edit lease; `gone` when the note no
/// longer exists (it is never recreated); `conflict` when it changed since it was read; `failed` for
/// an error, or once the folder is no longer the one named.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rewritten {
    path: String,
    outcome: Outcome,
    /// The note's version once `written`.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// Why a `failed` save failed, as a save answers it: it may name a version left on disk, such as
    /// another app's edit kept in a backup, for the UI to report as it reports a save's.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Error>,
}
#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Written,
    Same,
    Conflict,
    Editing,
    Gone,
    Failed,
}

pub fn rewrite_links(
    app: &AppHandle,
    folder: &str,
    changes: Vec<LinkChange>,
) -> Result<Vec<Rewritten>, Error> {
    let root = root_named(app, folder)?;
    rewrite_links_in(&root, &root.real()?, folder, changes, &|path, write| {
        crate::floating::with_unedited(path, write)
    })
}

/// How a rewrite runs `write` only while no editor holds the note's edit lease, answering `None`
/// otherwise (`floating::with_unedited`).
type Unedited<'a> = &'a dyn Fn(&str, &mut dyn FnMut() -> Outcome) -> Option<Outcome>;

/// Writes `changes` in the notes folder `root`, whose real path is `real`, only while it is the
/// folder `folder` names (`folder_token`): another chosen before the first writes nothing and
/// answers `FolderChanged`, one chosen midway fails the rest. Each note takes `SAVING` on its own, so
/// saves are not held up for the whole batch, and is checked again under it: the folder, then
/// `unedited` on its real path as the editors name it, then a versioned save against its `base` that
/// never recreates a missing note.
fn rewrite_links_in(
    root: &Path,
    real: &Path,
    folder: &str,
    changes: Vec<LinkChange>,
    unedited: Unedited,
) -> Result<Vec<Rewritten>, Error> {
    let named = || folder_token(folder_choices(), root).is_ok_and(|now| now == folder);
    if !named() {
        return Err(Error::FolderChanged);
    }
    Ok(changes
        .into_iter()
        .map(|change| {
            let mut error = None;
            let rewritten = {
                let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
                if named() {
                    rewrite_one(root, real, &change, unedited, &mut error)
                } else {
                    Err(Outcome::Failed)
                }
            };
            let (outcome, version) = match rewritten {
                Ok(version) => (Outcome::Written, Some(version)),
                Err(outcome) => (outcome, None),
            };
            Rewritten {
                path: change.path,
                outcome,
                version,
                error,
            }
        })
        .collect())
}

/// The version written, else what kept the note as it was, with the save's error in `error` when it
/// failed. Caller holds `SAVING`.
fn rewrite_one(
    root: &Path,
    real: &Path,
    change: &LinkChange,
    unedited: Unedited,
    error: &mut Option<Error>,
) -> Result<String, Outcome> {
    too_large(change.content.len() as u64).map_err(|_| Outcome::Failed)?;
    let target = match resolve_below(real, &change.path, markdown) {
        Ok(target) => target,
        Err(_) if checked(&change.path, markdown).is_ok() && gone(&real.join(&change.path)) => {
            return Err(Outcome::Gone);
        }
        Err(_) => return Err(Outcome::Failed),
    };
    let mut written = None;
    let mut write = || match write_exact(root, &target, change, error) {
        Ok(version) => {
            written = Some(version);
            Outcome::Written
        }
        Err(outcome) => outcome,
    };
    match unedited(&relative(real, &target), &mut write) {
        None => Err(Outcome::Editing),
        Some(Outcome::Written) => written.ok_or(Outcome::Failed),
        Some(outcome) => Err(outcome),
    }
}

/// Replaces `target` with the change's content only if it holds the version `base`, answering the
/// version written. Unlike a save, a file already holding the content under another version is not
/// taken as written (`Same`): the rewrite replaced nothing there, so its Undo must not touch it. A
/// failed replace answers `Failed` with its error in `error`.
fn write_exact(
    root: &Path,
    target: &Path,
    change: &LinkChange,
    error: &mut Option<Error>,
) -> Result<String, Outcome> {
    if reserved(root, &change.path) {
        return Err(Outcome::Conflict);
    }
    let content = change.content.as_bytes();
    let holds = |target: &Path| read_bytes(target).ok().map(|current| current == content);
    let current = match read_bytes(target) {
        Ok(current) => current,
        Err(_) if gone(target) => return Err(Outcome::Gone),
        Err(_) => return Err(Outcome::Failed),
    };
    if current == content {
        return Err(Outcome::Same);
    }
    if version(&current) != change.base {
        return Err(Outcome::Conflict);
    }
    match replace_note(target, content, &change.base, true) {
        Ok(Saved::Saved { version }) => Ok(version),
        // Another app wrote meanwhile; it may have written this very text.
        Ok(Saved::Conflict) if holds(target) == Some(true) => Err(Outcome::Same),
        Ok(Saved::Conflict) => Err(Outcome::Conflict),
        Err(failure) => {
            *error = Some(failure);
            Err(Outcome::Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;

    fn found(root: &Path, names: &[&str]) -> Vec<String> {
        scan(root, names)
            .0
            .into_iter()
            .map(|referrer| referrer.path)
            .collect()
    }
    fn scan(root: &Path, names: &[&str]) -> (Vec<Referrer>, usize) {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        referrers_in(&root.canonicalize().unwrap(), &names).unwrap()
    }
    fn write(root: &Path, path: &str, text: &[u8]) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn matches_raw_names_ignoring_case() {
        let t = Temp::new();
        write(&t.0, "a.md", b"see [x](sub/PLANS.md)");
        assert_eq!(found(&t.0, &["Plans.md"]), ["a.md"]);
    }
    #[test]
    fn matches_percent_encoded_names_ignoring_case() {
        let t = Temp::new();
        write(&t.0, "a.md", b"see [x](F%C3%A9rias%202025.md)");
        assert_eq!(found(&t.0, &["férias 2025.md"]), ["a.md"]);
    }
    #[test]
    fn notes_that_mention_no_name_are_left_out_and_not_counted() {
        let t = Temp::new();
        write(&t.0, "a.md", b"[x](other.md)");
        write(&t.0, "b.md", b"[x](plans.md)");
        assert_eq!(scan(&t.0, &["plans.md", "trip"]).1, 0);
        assert_eq!(found(&t.0, &["plans.md", "trip"]), ["b.md"]);
        assert!(found(&t.0, &[]).is_empty());
    }
    #[test]
    fn archived_notes_are_scanned_but_hidden_and_derived_folders_are_not() {
        let t = Temp::new();
        for path in [
            "_archived/old/a.md",
            ".docdock/b.md",
            ".hidden/c.md",
            "d.md",
        ] {
            write(&t.0, path, b"[x](plans.md)");
        }
        assert_eq!(found(&t.0, &["plans"]), ["_archived/old/a.md", "d.md"]);
    }
    #[test]
    fn notes_that_cannot_be_examined_are_counted() {
        let t = Temp::new();
        let mut large = b"plans.md ".to_vec();
        large.resize(MAX_NOTE_BYTES as usize + 1, b' ');
        write(&t.0, "large.md", &large);
        write(&t.0, "binary.md", b"plans.md \xff");
        write(&t.0, "small.md", b"plans.md");
        let (notes, skipped) = scan(&t.0, &["plans"]);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].path, "small.md");
        assert_eq!(skipped, 2);
    }

    /// A folder chosen and marked, with the token a scan of it answers.
    fn marked(t: &Temp) -> String {
        stamp(&t.0).unwrap();
        folder_token(folder_choices(), &t.0).unwrap()
    }
    fn change(path: &str, content: &str, base: &str) -> LinkChange {
        LinkChange {
            path: path.to_owned(),
            content: content.to_owned(),
            base: base.to_owned(),
        }
    }
    /// No editor holds any note but `leased`.
    fn rewrite(t: &Temp, folder: &str, changes: Vec<LinkChange>, leased: &str) -> Vec<Outcome> {
        let unedited: Unedited = &|path, write| (!path.eq_ignore_ascii_case(leased)).then(write);
        let real = t.0.canonicalize().unwrap();
        rewrite_links_in(&t.0, &real, folder, changes, unedited)
            .unwrap()
            .into_iter()
            .map(|rewritten| rewritten.outcome)
            .collect()
    }

    #[test]
    fn a_rewrite_writes_over_the_version_scanned() {
        let t = Temp::new();
        let folder = marked(&t);
        write(&t.0, "a.md", b"[x](plans.md)");
        let base = scan(&t.0, &["plans"]).0.remove(0).version;
        let outcomes = rewrite(&t, &folder, vec![change("a.md", "[x](new.md)", &base)], "");
        assert_eq!(outcomes, [Outcome::Written]);
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "[x](new.md)");
    }
    #[test]
    fn another_folder_chosen_since_the_scan_writes_nothing() {
        let t = Temp::new();
        stamp(&t.0).unwrap();
        write(&t.0, "a.md", b"old");
        // A count from before a choice; changing the real one would race the other tests.
        let before = folder_token(folder_choices().wrapping_sub(1), &t.0).unwrap();
        let real = t.0.canonicalize().unwrap();
        let changes = vec![change("a.md", "new", &version(b"old"))];
        let unedited: Unedited = &|_, write| Some(write());
        assert_eq!(
            rewrite_links_in(&t.0, &real, &before, changes, unedited),
            Err(Error::FolderChanged)
        );
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "old");
    }
    #[test]
    fn a_note_an_editor_holds_is_left_as_it_is() {
        let t = Temp::new();
        let folder = marked(&t);
        write(&t.0, "a.md", b"old");
        let changes = vec![change("a.md", "new", &version(b"old"))];
        assert_eq!(rewrite(&t, &folder, changes, "a.md"), [Outcome::Editing]);
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "old");
    }
    #[test]
    fn a_note_gone_since_the_scan_is_not_recreated() {
        let t = Temp::new();
        let folder = marked(&t);
        let changes = vec![change("a.md", "new", &version(b"old"))];
        assert_eq!(rewrite(&t, &folder, changes, ""), [Outcome::Gone]);
        assert!(!exists(&t.0.join("a.md")));
    }
    #[test]
    fn a_note_changed_since_the_scan_keeps_the_change() {
        let t = Temp::new();
        let folder = marked(&t);
        write(&t.0, "a.md", b"edited");
        let changes = vec![change("a.md", "new", &version(b"old"))];
        assert_eq!(rewrite(&t, &folder, changes, ""), [Outcome::Conflict]);
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "edited");
    }
    #[test]
    fn a_note_already_holding_the_new_text_is_not_taken_as_written() {
        let t = Temp::new();
        let folder = marked(&t);
        // Another app wrote the same text since the scan: Undo must not take it back.
        write(&t.0, "a.md", b"new");
        let changes = vec![change("a.md", "new", &version(b"old"))];
        assert_eq!(rewrite(&t, &folder, changes, ""), [Outcome::Same]);
        assert_eq!(fs::read_to_string(t.0.join("a.md")).unwrap(), "new");
    }
}
