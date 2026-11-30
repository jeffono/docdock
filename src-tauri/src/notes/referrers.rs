//! Preselecting the notes that may link to a moved note or folder (decision 0018): every listed note
//! whose text mentions a moved name, so the UI's rule, with the one Markdown parser, decides what to
//! rewrite.
use super::*;
use crate::attachments::Folded;

/// A note that mentions a moved name, with the version `notes_rewrite` expects as its base.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Referrer {
    path: String,
    text: String,
    version: String,
}

pub fn referrers(app: &AppHandle, names: &[String]) -> Result<Vec<Referrer>, Error> {
    referrers_in(&root(app)?.real()?, names)
}

/// The notes below `real` (`Root::real`), as the listing finds them, whose text, raw or
/// percent-decoded, contains any of `names` ignoring case. Each is read as `open` reads it; one that
/// cannot be (gone, too large, not UTF-8, swapped for a link) is left out, and a text that mentions
/// no name is dropped as soon as it is read.
fn referrers_in(real: &Path, names: &[String]) -> Result<Vec<Referrer>, Error> {
    let names: Vec<String> = names
        .iter()
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase())
        .collect();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let notes = list(real)?.notes;
    Ok(notes
        .into_iter()
        .filter_map(|note| {
            let (_, bytes) = read_resolved(real, &note.path, markdown, too_large).ok()?;
            let text = String::from_utf8(bytes).ok()?;
            let folded = Folded::new(&text);
            if !names.iter().any(|name| folded.mentions(name)) {
                return None;
            }
            Some(Referrer {
                version: version(text.as_bytes()),
                path: note.path,
                text,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;

    fn found(root: &Path, names: &[&str]) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let real = root.canonicalize().unwrap();
        referrers_in(&real, &names)
            .unwrap()
            .into_iter()
            .map(|referrer| referrer.path)
            .collect()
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
    fn notes_that_mention_no_name_are_left_out() {
        let t = Temp::new();
        write(&t.0, "a.md", b"[x](other.md)");
        write(&t.0, "b.md", b"[x](plans.md)");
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
    fn notes_over_the_size_limit_are_skipped() {
        let t = Temp::new();
        let mut large = b"plans.md ".to_vec();
        large.resize(MAX_NOTE_BYTES as usize + 1, b' ');
        write(&t.0, "large.md", &large);
        write(&t.0, "small.md", b"plans.md");
        assert_eq!(found(&t.0, &["plans"]), ["small.md"]);
    }
    #[test]
    fn the_version_is_the_base_a_rewrite_accepts() {
        let t = Temp::new();
        write(&t.0, "a.md", b"[x](plans.md)");
        let real = t.0.canonicalize().unwrap();
        let referrer = referrers_in(&real, &["plans".to_owned()])
            .unwrap()
            .remove(0);
        let saved = write_note_in(&t.0, "a.md", "[x](new.md)", &referrer.version, false).unwrap();
        assert!(matches!(saved, Saved::Saved { .. }), "{saved:?}");
    }
}
