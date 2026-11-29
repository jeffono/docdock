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
        return Ok(if path.eq_ignore_ascii_case(PINNED) {
            vec![]
        } else {
            vec![path.to_owned()]
        });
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
        .filter(|path| !path.eq_ignore_ascii_case(PINNED))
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
    if !matches!(bytes.get(10), Some(b'T' | b't' | b' ')) {
        return false;
    }
    let value = value.replace('t', "T").replace('z', "Z");
    let value = if value.as_bytes().get(10) == Some(&b' ') {
        format!("{}T{}", &value[..10], &value[11..])
    } else {
        value
    };
    // Chrono's %#z also accepts +02; the metadata contract requires HH:MM or HHMM.
    let time = &value[11..];
    let (clock, zone) = time
        .find(['+', '-', 'Z'])
        .map_or((time, ""), |at| (&time[..at], &time[at..]));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !zone.is_empty() && zone != "Z" {
        let offset = &zone[1..];
        if !(offset.len() == 4 && digits(offset)
            || offset.len() == 5
                && offset.as_bytes()[2] == b':'
                && digits(&offset[..2])
                && digits(&offset[3..]))
        {
            return false;
        }
    }
    let parts: Vec<_> = clock.split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts[..2].iter().any(|s| s.len() != 2 || !digits(s))
        || parts[0].parse::<u8>().unwrap() >= 24
        || parts[1].parse::<u8>().unwrap() >= 60
    {
        return false;
    }
    if let Some(seconds) = parts.get(2) {
        let (whole, fraction) = seconds
            .split_once('.')
            .map_or((*seconds, None), |(a, b)| (a, Some(b)));
        if whole.len() != 2
            || !digits(whole)
            || whole.parse::<u8>().unwrap() >= 60
            || fraction.is_some_and(|s| !digits(s))
        {
            return false;
        }
    }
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
    let ending = body.find(['\r', '\n']).map_or("\n", |at| {
        if body[at..].starts_with("\r\n") {
            "\r\n"
        } else {
            &body[at..at + 1]
        }
    });
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = body.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b'\r' | b'\n') {
            at += if bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
                2
            } else {
                1
            };
            lines.push(&body[start..at]);
            start = at;
        } else {
            at += 1;
        }
    }
    lines.push(&body[start..]);
    fn bare(line: &str) -> &str {
        line.trim_end_matches(['\r', '\n'])
    }
    let front = bare(lines[0]) == "---";
    let close = if front {
        Some(
            (1..lines.len())
                .find(|i| bare(lines[*i]) == "---")
                .ok_or(())?,
        )
    } else {
        None
    };
    let mut created_present = false;
    let mut modified_present = false;
    let mut invalid = false;
    if let Some(close) = close {
        for (index, line) in lines.iter().enumerate().take(close).skip(1) {
            let Some((key, raw)) = bare(line).split_once(':') else {
                continue;
            };
            let key = key.trim_end().trim_matches(['\'', '"']);
            if !["created", "updated", "modified", "lastmod"].contains(&key) {
                continue;
            }
            if key == "created" {
                created_present = true;
            } else {
                modified_present = true;
            }
            let raw = raw.trim();
            // As `scalar` in markdown.ts: a `#` after whitespace starts a comment, and nothing
            // but a comment may follow a quoted value.
            let comment = |rest: &str| rest.trim().is_empty() || rest.trim_start().starts_with('#');
            let value = if raw.starts_with(['\'', '"']) {
                let quote = raw.chars().next().unwrap();
                match raw[1..].split_once(quote) {
                    Some((value, rest)) if comment(rest) => value,
                    _ => "",
                }
            } else {
                let cut = raw
                    .char_indices()
                    .find(|&(i, c)| c == '#' && raw[..i].ends_with(char::is_whitespace))
                    .map_or(raw.len(), |(i, _)| i);
                raw[..cut].trim()
            };
            let continuation = lines[index + 1..close]
                .iter()
                .map(|line| bare(line))
                .find(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
                .is_some_and(|line| line.starts_with([' ', '\t']));
            invalid |= !valid(value) || continuation;
        }
    }
    if created_present && modified_present {
        return if invalid { Err(()) } else { Ok(None) };
    }
    let additions = format!(
        "{}{}",
        if created_present {
            String::new()
        } else {
            format!("created: {created}{ending}")
        },
        if modified_present {
            String::new()
        } else {
            format!("updated: {updated}{ending}")
        }
    );
    let mut result = text[..offset].to_owned();
    if close.is_some() {
        result.push_str(lines[0]);
        result.push_str(&additions);
        for line in &lines[1..] {
            result.push_str(line);
        }
    } else {
        result.push_str(&format!("---{ending}{additions}---{ending}{body}"));
    }
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;

    const DATE: &str = "2026-11-28T18:45:00Z";

    #[test]
    fn shared_date_and_edit_contract() {
        let fixtures: serde_json::Value = serde_json::from_str(include_str!(
            "../../../src/lib/features/notes/frontmatter-dates.fixtures.json"
        ))
        .unwrap();
        for case in fixtures["dates"].as_array().unwrap() {
            let value = case["value"].as_str().unwrap();
            assert_eq!(valid(value), case["valid"].as_bool().unwrap(), "{value}");
        }
        for case in fixtures["edits"].as_array().unwrap() {
            let input = case["input"].as_str().unwrap();
            let result = edit(input, DATE, DATE);
            if case["conflict"].as_bool().unwrap() {
                assert!(result.is_err(), "{}", case["name"]);
            } else {
                assert_eq!(
                    result.unwrap().as_deref().unwrap_or(input),
                    case["expected"].as_str().unwrap(),
                    "{}",
                    case["name"]
                );
            }
        }
    }

    /// Catches values read differently from `scalar` in markdown.ts, which made batch runs report
    /// notes the app reads as complete as conflicts, or the reverse.
    #[test]
    fn date_values_are_read_like_the_app() {
        let complete = "---
created: 2024-01-01	# imported
updated: 2024-02-01 # x
---
body";
        assert_eq!(edit(complete, DATE, DATE), Ok(None));
        let junk = "---
created: '2024-01-01'junk
updated: 2024-02-01
---
body";
        assert!(edit(junk, DATE, DATE).is_err());
    }

    #[test]
    fn pinned_app_file_is_excluded_from_all_scopes() {
        let temp = Temp::new();
        fs::write(temp.0.join("_PINNED.md"), "body").unwrap();
        fs::write(temp.0.join("a.md"), "body").unwrap();
        let real = temp.0.canonicalize().unwrap();
        assert_eq!(targets(&real, None, None).unwrap(), ["a.md"]);
        assert!(targets(&real, Some("_PINNED.md"), None).unwrap().is_empty());
    }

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
                "\u{feff}---\r\nupdated: {DATE}\r\ntitle: Keep  # comment\ncreated: 2026-11-28\r\n---\r\nbody\r\n"
            )))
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
