//! Local Markdown embeds. The protocol serves only images and playback media.

use super::{FolderIdentity, Root, identity_of, open_resolved, reading, resolve_below, root};
use crate::{error::Error, floating, main_window, platform};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::Range,
    path::{Path, PathBuf},
};
use tauri::AppHandle;
use tauri::http::{
    Method, Request, Response, StatusCode,
    header::{
        ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_SECURITY_POLICY,
        CONTENT_TYPE, HeaderValue, RANGE, X_CONTENT_TYPE_OPTIONS,
    },
};

pub const ASSET_SCHEME: &str = "note-asset";
const MEDIA_CHUNK_BYTES: u64 = 1024 * 1024;
const CSV_BYTES: u64 = 256 * 1024;
const CSV_ROWS: usize = 100;
const CSV_COLUMNS: usize = 20;

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn image_type(path: &Path) -> Option<&'static str> {
    match extension(path).as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

fn media_type(path: &Path) -> Option<&'static str> {
    match extension(path).as_str() {
        "mp3" => Some("audio/mpeg"),
        "m4a" => Some("audio/mp4"),
        "ogg" => Some("audio/ogg"),
        "wav" => Some("audio/wav"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

pub(super) fn is_image(path: &Path) -> bool {
    image_type(path).is_some()
}

fn is_media(path: &Path) -> bool {
    media_type(path).is_some()
}

fn is_csv(path: &Path) -> bool {
    extension(path) == "csv"
}

fn is_pdf(path: &Path) -> bool {
    extension(path) == "pdf"
}

pub(super) fn is_attachment(path: &Path) -> bool {
    is_image(path) || is_media(path) || is_csv(path) || is_pdf(path)
}

/// A single HTTP byte range, with an exclusive end for file reads. The range requested is
/// independent of how many of those bytes the protocol can deliver in one response.
fn byte_range(header: &str, size: u64) -> Option<Range<u64>> {
    let (unit, requested) = header.trim().split_once('=')?;
    if size == 0 || !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let number = |text: &str| {
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse::<u64>().ok())
            .flatten()
    };
    let (first, last) = requested.split_once('-')?;
    if first.is_empty() {
        let suffix = number(last)?;
        return (suffix > 0).then(|| size.saturating_sub(suffix)..size);
    }
    let start = number(first)?;
    let end = if last.is_empty() {
        size
    } else {
        number(last)?.saturating_add(1).min(size)
    };
    (start < end).then_some(start..end)
}

fn response(body: Vec<u8>, status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    // App windows share WebView2 state with the page window.
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn range_response(
    mut file: File,
    request: &Request<Vec<u8>>,
) -> std::io::Result<Response<Vec<u8>>> {
    let size = file.metadata()?.len();
    let ranges = request.headers().get_all(RANGE);
    let head = request.method() == Method::HEAD;
    let mut content_range = None;
    let mut body = Vec::new();
    let (status, length) = if head {
        (StatusCode::OK, size)
    } else {
        let header = ranges.iter().next();
        let range = match header {
            Some(header) => header
                .to_str()
                .ok()
                .filter(|_| ranges.iter().count() == 1)
                .and_then(|header| byte_range(header, size)),
            None => Some(0..size),
        };
        if let Some(Range { start, end }) = range {
            // Wry buffers each response. Start with a bounded chunk even without a Range header.
            let length = (end - start).min(MEDIA_CHUNK_BYTES);
            file.seek(SeekFrom::Start(start))?;
            body.resize(length as usize, 0);
            file.read_exact(&mut body)?;
            if header.is_some() || length < size {
                content_range = Some(format!("bytes {start}-{}/{size}", start + length - 1));
                (StatusCode::PARTIAL_CONTENT, length)
            } else {
                (StatusCode::OK, length)
            }
        } else {
            content_range = Some(format!("bytes */{size}"));
            (StatusCode::RANGE_NOT_SATISFIABLE, 0)
        }
    };
    let mut response = response(body, status);
    let headers = response.headers_mut();
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(CONTENT_LENGTH, HeaderValue::from(length));
    if let Some(range) = content_range {
        headers.insert(
            CONTENT_RANGE,
            HeaderValue::try_from(range).expect("ASCII byte range"),
        );
    }
    Ok(response)
}

fn read_asset(
    real: &Path,
    request: &Request<Vec<u8>>,
    playback: bool,
) -> Option<Response<Vec<u8>>> {
    let relative = percent_decode_str(request.uri().path().strip_prefix('/')?)
        .decode_utf8()
        .ok()?;
    let media = playback && is_media(Path::new(relative.as_ref()));
    let _reading = reading(real);
    let (target, mut file) =
        open_resolved(real, &relative, if media { is_media } else { is_image }).ok()?;
    let (mime, mut response) = if media {
        (media_type(&target)?, range_response(file, request).ok()?)
    } else {
        let mut bytes = Vec::new();
        if request.method() == Method::GET {
            file.read_to_end(&mut bytes).ok()?;
        }
        (image_type(&target)?, response(bytes, StatusCode::OK))
    };
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(mime));
    if mime == "image/svg+xml" {
        response
            .headers_mut()
            .insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox"));
    }
    Some(response)
}

pub fn asset_for(app: &AppHandle, webview: &str, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    asset_response_for(
        webview,
        || {
            let root = root(app).ok()?;
            // Keep the recognized folder's handle until the asset has been read.
            Some((root.real().ok()?, identity_of(&root).ok(), root))
        },
        floating::folder_of,
        webview == "main" || floating::note_folder(webview).is_some(),
        request,
    )
}

pub(super) fn asset_response_for<Held>(
    webview: &str,
    root: impl FnOnce() -> Option<(PathBuf, Option<FolderIdentity>, Held)>,
    owner: impl FnOnce(&str) -> Option<FolderIdentity>,
    playback: bool,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if !main_window::reads_images(webview) || crate::plugins::from_frame(request.headers()) {
        return response(Vec::new(), StatusCode::FORBIDDEN);
    }
    let root = root();
    if crate::floats::parse_label(webview).is_some() {
        let here = root.as_ref().and_then(|(_, identity, _)| identity.as_ref());
        if here.is_none() || owner(webview).as_ref() != here {
            return response(Vec::new(), StatusCode::FORBIDDEN);
        }
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return response(Vec::new(), StatusCode::METHOD_NOT_ALLOWED);
    }
    root.and_then(|(path, _, _held)| read_asset(&path, request, playback))
        .unwrap_or_else(|| response(Vec::new(), StatusCode::NOT_FOUND))
}

fn embed_root(app: &AppHandle, window: &str) -> Result<Root, Error> {
    let root = root(app)?;
    if window != "main" && floating::note_folder(window) != Some(identity_of(&root)?) {
        return Err(Error::FolderChanged);
    }
    Ok(root)
}

fn validated_pdf(real: &Path, relative: &str) -> Result<(PathBuf, Vec<File>, File), Error> {
    platform::external::reject_shell_namespace(Path::new(relative))?;
    let target = resolve_below(real, relative, is_pdf)?;
    let ancestors = platform::hold_ancestry(target.parent().ok_or(Error::InvalidPath)?)?;
    let file = platform::hold_plain_file(&target)?;
    if platform::final_path(&file)? != target {
        return Err(Error::OutsideFolder);
    }
    Ok((target, ancestors, file))
}

pub fn open_pdf(app: &AppHandle, window: &str, relative: &str) -> Result<(), Error> {
    let root = embed_root(app, window)?;
    let real = root.real()?;
    let (target, _ancestors, _file) = validated_pdf(&real, relative)?;
    let suffix = target
        .strip_prefix(&real)
        .map_err(|_| Error::OutsideFolder)?;
    platform::external::open_associated(&target, &root.join(suffix))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CsvPreview {
    rows: Vec<Vec<String>>,
    truncated: bool,
}

pub fn read_csv(app: &AppHandle, window: &str, relative: &str) -> Result<CsvPreview, Error> {
    let root = embed_root(app, window)?;
    let real = root.real()?;
    let _reading = reading(&real);
    let (_, file) = open_resolved(&real, relative, is_csv)?;
    let mut bytes = Vec::new();
    file.take(CSV_BYTES + 1).read_to_end(&mut bytes)?;
    csv_preview(&bytes)
}

fn csv_preview(bytes: &[u8]) -> Result<CsvPreview, Error> {
    let cut = bytes.len() > CSV_BYTES as usize;
    let bytes = &bytes[..bytes.len().min(CSV_BYTES as usize)];
    let input = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        // The byte limit can land inside a UTF-8 code point.
        Err(error) if cut && error.error_len().is_none() => {
            std::str::from_utf8(&bytes[..error.valid_up_to()]).map_err(|_| Error::InvalidCsv)?
        }
        Err(_) => return Err(Error::InvalidCsv),
    };
    parse_csv(input.strip_prefix('\u{feff}').unwrap_or(input), cut).ok_or(Error::InvalidCsv)
}

/// RFC 4180 quoting, including commas, doubled quotes and line breaks inside quoted fields.
/// Also accepts LF and CR record endings. If the byte limit was hit, keep only complete rows.
fn parse_csv(mut input: &str, cut: bool) -> Option<CsvPreview> {
    let mut preview = CsvPreview {
        rows: Vec::new(),
        truncated: cut,
    };
    while !input.is_empty() {
        if preview.rows.len() == CSV_ROWS {
            preview.truncated = true;
            break;
        }
        let mut row = Vec::new();
        loop {
            let field = if let Some(quoted) = input.strip_prefix('"') {
                let mut rest = quoted;
                let mut value = String::new();
                loop {
                    let Some(quote) = rest.find('"') else {
                        return cut.then_some(preview);
                    };
                    value.push_str(&rest[..quote]);
                    rest = &rest[quote + 1..];
                    if let Some(escaped) = rest.strip_prefix('"') {
                        value.push('"');
                        rest = escaped;
                    } else {
                        input = rest;
                        break value;
                    }
                }
            } else {
                let field_end = input.find([',', '\r', '\n']).unwrap_or(input.len());
                let field = &input[..field_end];
                if field.contains('"') {
                    return None;
                }
                input = &input[field_end..];
                field.to_owned()
            };
            if row.len() < CSV_COLUMNS {
                row.push(field);
            } else {
                preview.truncated = true;
            }
            if let Some(rest) = input.strip_prefix(',') {
                input = rest;
                continue;
            }
            if let Some(rest) = input
                .strip_prefix("\r\n")
                .or_else(|| input.strip_prefix(['\r', '\n']))
            {
                input = rest;
            } else if !input.is_empty() {
                return None;
            } else if cut {
                return Some(preview);
            }
            preview.rows.push(row);
            break;
        }
    }
    Some(preview)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Temp, mklink};
    use super::*;
    use std::{fs, os::windows::fs::symlink_file};

    #[test]
    fn byte_ranges_honor_inclusive_end_and_suffix() {
        for (header, expected) in [
            ("bytes=0-0", 0..1),
            ("bytes=4-8", 4..9),
            ("bytes=7-", 7..10),
            ("bytes=-2", 8..10),
            ("bytes=-99", 0..10),
            ("bytes=7-99", 7..10),
        ] {
            assert_eq!(byte_range(header, 10), Some(expected), "{header}");
        }
    }

    #[test]
    fn byte_ranges_reject_malformed_or_unsatisfiable_requests() {
        for header in [
            "bytes=10-",
            "bytes=2-1",
            "bytes=-0",
            "bytes=1-2,3-4",
            "bytes=1-2,",
            "bytes=+1-2",
            "bytes=1- 2",
            "bytes=18446744073709551616-",
            "items=0-4",
        ] {
            assert_eq!(byte_range(header, 10), None, "{header}");
        }
        assert_eq!(byte_range("bytes=0-", 0), None);
    }

    #[test]
    fn larger_media_is_served_in_bounded_ranges() {
        let t = Temp::new();
        let path = t.0.join("clip.mp4");
        let mut file = fs::File::create(&path).unwrap();
        let size = 3 * MEDIA_CHUNK_BYTES;
        file.set_len(size).unwrap();
        file.seek(SeekFrom::Start(50)).unwrap();
        std::io::Write::write_all(&mut file, b"start").unwrap();
        let root = t.0.canonicalize().unwrap();
        let request = Request::get("/clip.mp4")
            .header(RANGE, "bytes=50-")
            .body(Vec::new())
            .unwrap();
        let result = read_asset(&root, &request, true).unwrap();
        assert_eq!(result.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(result.headers()[ACCEPT_RANGES], "bytes");
        assert_eq!(
            result.headers()[CONTENT_RANGE],
            format!("bytes 50-{}/{size}", 49 + MEDIA_CHUNK_BYTES)
        );
        assert_eq!(result.body().len(), MEDIA_CHUNK_BYTES as usize);
        assert_eq!(&result.body()[..5], b"start");
        assert!(read_asset(&root, &request, false).is_none());
    }

    #[test]
    fn a_large_media_request_without_range_gets_the_first_chunk() {
        let t = Temp::new();
        let size = 2 * MEDIA_CHUNK_BYTES;
        let file = fs::File::create(t.0.join("clip.mp4")).unwrap();
        file.set_len(size).unwrap();
        drop(file);
        let request = Request::get("/clip.mp4").body(Vec::new()).unwrap();
        let result = read_asset(&t.0.canonicalize().unwrap(), &request, true).unwrap();
        assert_eq!(result.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            result.headers()[CONTENT_RANGE],
            format!("bytes 0-{}/{size}", MEDIA_CHUNK_BYTES - 1)
        );
        assert_eq!(
            result.headers()[CONTENT_LENGTH],
            MEDIA_CHUNK_BYTES.to_string()
        );
        assert_eq!(result.body().len(), MEDIA_CHUNK_BYTES as usize);
    }

    #[test]
    fn invalid_range_reports_the_file_size_without_returning_bytes() {
        let t = Temp::new();
        fs::write(t.0.join("clip.ogg"), b"abc").unwrap();
        let request = Request::get("/clip.ogg")
            .header(RANGE, "bytes=3-")
            .body(Vec::new())
            .unwrap();
        let result = read_asset(&t.0.canonicalize().unwrap(), &request, true).unwrap();
        assert_eq!(result.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(result.headers()[CONTENT_RANGE], "bytes */3");
        assert!(result.body().is_empty());
    }

    #[test]
    fn a_web_page_asset_request_does_not_open_the_notes_folder() {
        let request = Request::get("/image.png").body(Vec::new()).unwrap();
        let result = asset_response_for::<()>(
            "web",
            || panic!("must reject the request before opening the folder"),
            |_| None,
            false,
            &request,
        );
        assert_eq!(result.status(), StatusCode::FORBIDDEN);
    }

    /// A plugin frame's request carries its window's label, so only its origin tells it apart.
    #[test]
    fn a_plugin_frame_asset_request_does_not_open_the_notes_folder() {
        let request = Request::get("/image.png")
            .header(
                "Referer",
                "http://docdock-plugin.localhost/sandbox/mermaid.html",
            )
            .body(Vec::new())
            .unwrap();
        let result = asset_response_for::<()>(
            "main",
            || panic!("must reject the request before opening the folder"),
            |_| None,
            true,
            &request,
        );
        assert_eq!(result.status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn svg_responses_are_sandboxed() {
        let t = Temp::new();
        fs::write(t.0.join("logo.SVG"), "<svg/>").unwrap();
        let request = Request::get("/logo.SVG").body(Vec::new()).unwrap();
        let result = read_asset(&t.0.canonicalize().unwrap(), &request, false).unwrap();
        assert_eq!(result.status(), StatusCode::OK);
        assert_eq!(result.headers()[CONTENT_TYPE], "image/svg+xml");
        assert_eq!(result.headers()[CONTENT_SECURITY_POLICY], "sandbox");
        assert_eq!(result.headers()[CACHE_CONTROL], "no-store");
        assert_eq!(result.headers()[X_CONTENT_TYPE_OPTIONS], "nosniff");
    }

    #[test]
    fn pdf_launch_only_accepts_relative_pdf_paths_in_the_notes_folder() {
        let t = Temp::new();
        let notes = t.0.join("notes");
        fs::create_dir_all(notes.join(".docdock")).unwrap();
        fs::write(notes.join("read me.PDF"), b"pdf").unwrap();
        fs::write(notes.join("readme.txt"), b"text").unwrap();
        fs::write(notes.join(".docdock/private.pdf"), b"private").unwrap();
        let outside = t.0.join("outside.pdf");
        fs::write(&outside, b"outside").unwrap();
        let real = notes.canonicalize().unwrap();
        assert_eq!(
            validated_pdf(&real, "read me.PDF").unwrap().0,
            real.join("read me.PDF")
        );
        for path in [
            "readme.txt",
            "../outside.pdf",
            ".docdock/private.pdf",
            "read me.PDF:alternate.pdf",
            outside.to_str().unwrap(),
        ] {
            assert!(validated_pdf(&real, path).is_err(), "{path}");
        }
        assert!(mklink(&["/J"], &notes.join("junction"), &t.0));
        assert!(validated_pdf(&real, "junction/outside.pdf").is_err());
        // File links require Developer Mode or the symlink privilege.
        if symlink_file(notes.join("readme.txt"), notes.join("wrong.pdf")).is_ok() {
            symlink_file(outside, notes.join("escape.pdf")).unwrap();
            assert!(validated_pdf(&real, "wrong.pdf").is_err());
            assert!(validated_pdf(&real, "escape.pdf").is_err());
        }
    }

    #[test]
    fn pdf_launch_rejects_a_plain_directory_with_a_shell_namespace_suffix() {
        let t = Temp::new();
        let namespace = "Files.{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
        fs::create_dir(t.0.join(namespace)).unwrap();
        fs::write(t.0.join(namespace).join("readme.pdf"), b"pdf").unwrap();
        let real = t.0.canonicalize().unwrap();
        assert!(matches!(
            validated_pdf(&real, &format!("{namespace}/readme.pdf")),
            Err(Error::InvalidPath)
        ));
    }

    #[test]
    fn csv_keeps_quoted_commas_line_breaks_quotes_and_markup_as_text() {
        let result = csv_preview(
            "\u{feff}Name,Value\r\n\"a,b\",\"line 1\r\nline 2\"\r\n\"a\"\"b\",<img src=x>,"
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(
            result.rows,
            [
                vec!["Name", "Value"],
                vec!["a,b", "line 1\r\nline 2"],
                vec!["a\"b", "<img src=x>", ""]
            ]
        );
        assert!(!result.truncated);
    }

    #[test]
    fn csv_rejects_malformed_quotes() {
        for source in ["a,\"unfinished", "\"x\"y,z", "x\"y,z"] {
            assert_eq!(csv_preview(source.as_bytes()), Err(Error::InvalidCsv));
        }
    }

    #[test]
    fn csv_reports_truncation_at_each_preview_limit() {
        let rows = "a\n".repeat(CSV_ROWS + 1);
        let result = csv_preview(rows.as_bytes()).unwrap();
        assert_eq!(result.rows.len(), CSV_ROWS);
        assert!(result.truncated);

        let columns = "a,".repeat(CSV_COLUMNS);
        let result = csv_preview(columns.as_bytes()).unwrap();
        assert_eq!(result.rows[0].len(), CSV_COLUMNS);
        assert!(result.truncated);

        let mut bytes = b"complete\r\n\"".to_vec();
        bytes.resize(CSV_BYTES as usize - 1, b'a');
        bytes.extend("é\"".as_bytes());
        let result = csv_preview(&bytes).unwrap();
        assert_eq!(result.rows, [vec!["complete"]]);
        assert!(result.truncated);
    }
}
