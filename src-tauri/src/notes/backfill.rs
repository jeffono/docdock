//! Explicit, byte-version-checked timestamp backfill. Reading never changes a note.
use super::*;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};

#[derive(Default, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub updated: usize,
    pub skipped: usize,
    pub conflicted: usize,
}

pub fn run(
    app: &AppHandle,
    path: Option<&str>,
    prefix: Option<&str>,
    dry_run: bool,
) -> Result<Report, Error> {
    let choices = folder_choices();
    let root = root(app)?;
    let real = root.real()?;
    let paths = targets(&real, path, prefix)?;
    let mut report = Report::default();
    for path in paths {
        // Read before taking the save lock: the write checks this exact byte version again.
        let prepared = prepare(&real, &path);
        if matches!(prepared, Ok(None)) {
            continue;
        }
        let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        if choices != folder_choices() {
            report.conflicted += 1;
            continue;
        }
        if dry_run {
            tally(&mut report, prepared.map(|value| value.map(|_| ())));
        } else {
            let lease_path = prepared
                .as_ref()
                .ok()
                .and_then(|p| p.as_ref())
                .map_or_else(|| path.clone(), |p| p.lease_path.clone());
            match crate::floating::with_unedited(&lease_path, || apply(&real, &path, prepared)) {
                None => report.skipped += 1,
                Some(result) => tally(&mut report, result),
            }
        }
    }
    Ok(report)
}

fn tally(report: &mut Report, result: Result<Option<()>, Error>) {
    match result {
        Ok(Some(())) => report.updated += 1,
        Ok(None) => {}
        Err(_) => report.conflicted += 1,
    }
}

fn targets(real: &Path, path: Option<&str>, prefix: Option<&str>) -> Result<Vec<String>, Error> {
    if path.is_some() && prefix.is_some() {
        return Err(Error::InvalidPath);
    }
    if let Some(path) = path {
        checked(path, markdown)?;
        return Ok(vec![path.to_owned()]);
    }
    let prefix = prefix.filter(|s| !s.is_empty());
    if let Some(prefix) = prefix {
        checked(prefix, |_| true)?;
        let folder = real.join(prefix).canonicalize()?;
        if !folder.starts_with(real) || !folder.is_dir() {
            return Err(Error::OutsideFolder);
        }
    }
    let prefix = prefix.map(|p| format!("{}/", p.trim_end_matches('/')).to_lowercase());
    Ok(list(real)?
        .notes
        .into_iter()
        .map(|n| n.path)
        .filter(|path| {
            prefix
                .as_ref()
                .is_none_or(|p| path.to_lowercase().starts_with(p))
        })
        .collect())
}

struct Prepared {
    content: String,
    base: String,
    lease_path: String,
}

fn prepare(real: &Path, path: &str) -> Result<Option<Prepared>, Error> {
    let (target, bytes) = read_resolved(real, path, markdown, too_large)?;
    let lease_path = relative(real, &target);
    let metadata = fs::metadata(target)?;
    let modified = metadata.modified()?;
    let created = metadata.created().unwrap_or(modified);
    let text = std::str::from_utf8(&bytes).map_err(|_| Error::NotUtf8)?;
    edit(text, &stamp(created), &stamp(modified))
        .map(|content| {
            content.map(|content| Prepared {
                content,
                base: version(&bytes),
                lease_path,
            })
        })
        .map_err(|_| Error::InvalidPath)
}

/// Caller holds `SAVING` and the edit registry, in that order.
fn apply(
    real: &Path,
    path: &str,
    prepared: Result<Option<Prepared>, Error>,
) -> Result<Option<()>, Error> {
    let Some(prepared) = prepared? else {
        return Ok(None);
    };
    too_large(prepared.content.len() as u64)?;
    if resolve_below(real, path, markdown)? != real.join(&prepared.lease_path) {
        return Err(Error::InvalidPath);
    }
    match write_note_locked(real, path, &prepared.content, &prepared.base, false)? {
        Saved::Saved { .. } => Ok(Some(())),
        Saved::Conflict => Err(Error::InvalidPath),
    }
}

fn stamp(time: std::time::SystemTime) -> String {
    DateTime::<Utc>::from(time)
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

fn valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4]
            .iter()
            .chain(&bytes[5..7])
            .chain(&bytes[8..10])
            .all(u8::is_ascii_digit)
    {
        return false;
    }
    if value.len() == 10 {
        return NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok();
    }
    let value = value.replace('t', "T").replace('z', "Z");
    let value = if value.as_bytes().get(10) == Some(&b' ') {
        format!("{}T{}", &value[..10], &value[11..])
    } else {
        value
    };
    ["%Y-%m-%dT%H:%M:%S%.f%#z", "%Y-%m-%dT%H:%M%#z"]
        .iter()
        .any(|format| DateTime::parse_from_str(&value, format).is_ok())
        || ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
            .iter()
            .any(|format| NaiveDateTime::parse_from_str(&value, format).is_ok())
}

/// Only simple top-level scalar keys are touched; every other YAML byte stays in place.
fn edit(text: &str, created: &str, updated: &str) -> Result<Option<String>, ()> {
    let bom = text.starts_with('\u{feff}');
    let offset = if bom { 3 } else { 0 };
    let body = &text[offset..];
    let crlf = body.matches("\r\n").count();
    let ending = if crlf > body.bytes().filter(|b| *b == b'\n').count() - crlf {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let front = lines.first().is_some_and(|line| line.trim_end() == "---");
    let close = if front {
        Some(
            (1..lines.len())
                .find(|i| lines[*i].trim_end() == "---")
                .ok_or(())?,
        )
    } else {
        None
    };
    let mut found_created = false;
    let mut found_updated = false;
    let mut invalid_created = None;
    let mut invalid_updated = None;
    if let Some(close) = close {
        for (index, line) in lines.iter().enumerate().take(close).skip(1) {
            if line.starts_with(char::is_whitespace) {
                continue;
            }
            let Some((key, raw)) = line.trim_end_matches(['\r', '\n']).split_once(':') else {
                continue;
            };
            let key = key.trim().trim_matches(['\'', '"']);
            let raw = raw.trim();
            let value = if raw.starts_with(['\'', '"']) {
                let quote = raw.chars().next().unwrap();
                raw[1..].split(quote).next().unwrap_or("")
            } else {
                raw.split(" #").next().unwrap_or("").trim()
            };
            // A block or nested YAML value cannot safely be replaced by a scalar line edit.
            if ["created", "updated", "modified", "lastmod"].contains(&key)
                && !valid(value)
                && (raw.starts_with(['|', '>', '[', '{'])
                    || lines.get(index + 1).is_some_and(|next| {
                        next.starts_with([' ', '\t']) && !next.trim().is_empty()
                    }))
            {
                return Err(());
            }
            if key == "created" {
                found_created |= valid(value);
                invalid_created.get_or_insert(index);
            } else if ["updated", "modified", "lastmod"].contains(&key) {
                found_updated |= valid(value);
                invalid_updated.get_or_insert(index);
            }
        }
    }
    if found_created && found_updated {
        return Ok(None);
    }
    let mut result = text[..offset].to_owned();
    if let Some(close) = close {
        for (index, line) in lines.iter().enumerate() {
            let replacement = if !found_created && invalid_created == Some(index) {
                Some(("created", created))
            } else if !found_updated && invalid_updated == Some(index) {
                Some((line.split(':').next().unwrap().trim(), updated))
            } else {
                None
            };
            if index == close {
                if !found_created && invalid_created.is_none() {
                    result.push_str(&format!("created: {created}{ending}"));
                }
                if !found_updated && invalid_updated.is_none() {
                    result.push_str(&format!("updated: {updated}{ending}"));
                }
            }
            if let Some((key, value)) = replacement {
                let eol = if line.ends_with("\r\n") {
                    "\r\n"
                } else if line.ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                result.push_str(&format!("{key}: {value}{eol}"));
            } else {
                result.push_str(line);
            }
        }
    } else {
        result.push_str(&format!(
            "---{ending}created: {created}{ending}updated: {updated}{ending}---{ending}"
        ));
        result.push_str(body);
    }
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;

    const DATE: &str = "2026-11-28T18:45:00Z";

    #[test]
    fn complete_notes_do_not_count_in_the_report() {
        let mut report = Report::default();
        tally(&mut report, Ok(None));
        assert_eq!(report, Report::default());
    }

    #[test]
    fn accepted_import_dates_are_never_overwritten() {
        for value in [
            "2026-11-28",
            DATE,
            "2026-11-28 18:45:00",
            "2026-11-28T18:45:00+02:00",
            "2026-11-28T18:45:00-0300",
        ] {
            for key in ["updated", "modified", "lastmod"] {
                let text = format!("---\ncreated: '{value}'\n{key}: {value}\n---\nbody");
                assert_eq!(edit(&text, DATE, DATE), Ok(None), "{text}");
            }
        }
    }

    #[test]
    fn bom_and_mixed_endings_and_unrelated_yaml_survive() {
        let text = "\u{feff}---\r\ntitle: Keep  # comment\ncreated: 2026-11-28\r\n---\r\nbody\r\n";
        assert_eq!(
            edit(text, DATE, DATE),
            Ok(Some(format!(
                "\u{feff}---\r\ntitle: Keep  # comment\ncreated: 2026-11-28\r\nupdated: {DATE}\r\n---\r\nbody\r\n"
            )))
        );
    }

    #[test]
    fn invalid_existing_key_is_repaired_without_duplicate() {
        assert_eq!(
            edit(
                "---\ncreated: invalid\nmodified: invalid\n---\n",
                DATE,
                DATE
            ),
            Ok(Some(format!(
                "---\ncreated: {DATE}\nmodified: {DATE}\n---\n"
            )))
        );
    }

    #[test]
    fn complex_date_values_are_refused_without_mangling_yaml() {
        assert_eq!(
            edit(
                "---\ncreated: |\n  handwritten value\n---\nbody",
                DATE,
                DATE
            ),
            Err(())
        );
    }

    #[test]
    fn folder_scope_never_includes_a_sibling_with_the_same_prefix() {
        let temp = Temp::new();
        for folder in ["one", "one-more"] {
            fs::create_dir(temp.0.join(folder)).unwrap();
            fs::write(temp.0.join(folder).join("a.md"), "body").unwrap();
        }
        let real = temp.0.canonicalize().unwrap();
        assert_eq!(targets(&real, None, Some("one/")).unwrap(), ["one/a.md"]);
    }

    #[test]
    fn scope_rejects_paths_outside_the_trusted_root() {
        let temp = Temp::new();
        let real = temp.0.canonicalize().unwrap();
        assert!(targets(&real, Some("../outside.md"), None).is_err());
    }

    #[test]
    fn backfill_uses_atomic_save_and_original_filesystem_dates() {
        let temp = Temp::new();
        let file = temp.0.join("a.md");
        fs::write(&file, "body\r\n").unwrap();
        let metadata = fs::metadata(&file).unwrap();
        let created = stamp(metadata.created().unwrap());
        let modified = stamp(metadata.modified().unwrap());
        let real = temp.0.canonicalize().unwrap();
        let prepared = prepare(&real, "a.md");
        let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        assert!(matches!(apply(&real, "a.md", prepared), Ok(Some(()))));
        assert_eq!(
            fs::read_to_string(file).unwrap(),
            format!("---\r\ncreated: {created}\r\nupdated: {modified}\r\n---\r\nbody\r\n")
        );
        assert_eq!(fs::read_dir(&real).unwrap().count(), 1);
    }

    #[test]
    fn changed_file_conflicts_and_external_bytes_survive() {
        let temp = Temp::new();
        let file = temp.0.join("a.md");
        fs::write(&file, "body").unwrap();
        let real = temp.0.canonicalize().unwrap();
        let prepared = prepare(&real, "a.md");
        fs::write(&file, "external").unwrap();
        let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        assert!(apply(&real, "a.md", prepared).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "external");
    }

    #[test]
    fn disappeared_file_conflicts_without_recreation() {
        let temp = Temp::new();
        let file = temp.0.join("a.md");
        fs::write(&file, "body").unwrap();
        let real = temp.0.canonicalize().unwrap();
        let prepared = prepare(&real, "a.md");
        fs::remove_file(&file).unwrap();
        let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        assert!(apply(&real, "a.md", prepared).is_err());
        assert!(!file.exists());
    }
}
