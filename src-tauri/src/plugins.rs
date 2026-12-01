//! Plugin frames (`docdock-plugin` scheme): the sandboxed documents that render code fences, and the
//! scripts they load. Every response forces an opaque origin, whatever embeds or opens it, that
//! loads only the plugin's files: no fetches, frames or local assets (WebRTC is not covered). See `docs/decisions/0019-plugins.md`.

use tauri::http::header::{
    ACCESS_CONTROL_ALLOW_ORIGIN, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderMap, HeaderValue,
    ORIGIN as ORIGIN_HEADER, REFERER, X_CONTENT_TYPE_OPTIONS,
};
use tauri::http::{Method, Request, Response, StatusCode};
use tauri::{AppHandle, Url};

pub const SCHEME: &str = "docdock-plugin";
/// Where WebView2 serves the scheme; `frame-src` in `tauri.conf.json` names only this origin.
const ORIGIN: &str = "http://docdock-plugin.localhost";

fn same_origin(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| url.origin().ascii_serialization() == ORIGIN)
}

/// `sandbox` without `allow-same-origin` makes the document opaque, so the IPC refuses it (an
/// `Origin: null` is not a URL) and it can read nothing of the UI. Mermaid writes inline styles.
fn policy(ui: &Url) -> String {
    format!(
        "sandbox allow-scripts; default-src 'none'; script-src {ORIGIN}; \
         style-src {ORIGIN} 'unsafe-inline'; base-uri 'none'; form-action 'none'; \
         frame-ancestors {}",
        ui.origin().ascii_serialization()
    )
}

/// App windows cancel subframe navigations anywhere else (`platform::guard`).
pub fn frame_allowed(raw: &str) -> bool {
    same_origin(raw)
}

/// A request from a plugin frame, by its opaque origin or its referrer. `note-asset` refuses it as
/// a second barrier: the frame's own policy already forbids every load outside its scheme, and
/// `main`'s `frame-src` keeps the frame from navigating to one.
pub fn from_frame(headers: &HeaderMap) -> bool {
    let value = |name| {
        headers
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
    };
    value(ORIGIN_HEADER).is_some_and(|origin| origin.trim() == "null" || same_origin(origin))
        || value(REFERER).is_some_and(same_origin)
}

/// Built files a frame may load in production: its documents under `sandbox/` and the bundled
/// scripts and styles.
fn bundled(path: &str) -> bool {
    let named = |name: &str, extensions: &[&str]| {
        name.rsplit_once('.').is_some_and(|(stem, extension)| {
            !stem.is_empty()
                && stem
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                && extensions.contains(&extension)
        })
    };
    if let Some(name) = path.strip_prefix("/sandbox/") {
        named(name, &["html"])
    } else if let Some(name) = path.strip_prefix("/assets/") {
        named(name, &["js", "css"])
    } else {
        false
    }
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        _ => "text/css; charset=utf-8",
    }
}

/// The file at `path` in the app's embedded build. The resolver falls back to `index.html` for an
/// unknown path, so the key must exist first.
fn embedded(app: &AppHandle, path: &str) -> Option<(Vec<u8>, String)> {
    let resolver = app.asset_resolver();
    let key = path.trim_start_matches('/');
    if !resolver
        .iter()
        .any(|(name, _)| name.trim_start_matches('/') == key)
    {
        return None;
    }
    let asset = resolver.get(path.to_owned())?;
    Some((asset.bytes, content_type(path).to_owned()))
}

/// What a frame loads from Vite in `tauri dev`: its documents and code, the Vite client and the
/// prebundled dependencies (Mermaid's chunks), with Vite's plain cache-busting queries. Nothing
/// else of the dev server, such as the UI's own modules or `/@fs/`, is reachable through the scheme.
fn dev_route(path: &str, query: Option<&str>) -> bool {
    const ROOTS: [&str; 4] = [
        "/sandbox/",
        "/src/sandbox/",
        "/src/lib/plugins/",
        "/node_modules/",
    ];
    let plain = |text: &str, extra: &[char]| {
        text.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') || extra.contains(&c)
        })
    };
    (path == "/@vite/client" || ROOTS.iter().any(|root| path.starts_with(root)))
        && plain(path, &['/', '@'])
        && !path.split('/').any(|segment| segment == "..")
        && query.is_none_or(|query| plain(query, &['=', '&']))
}

/// In `tauri dev` the frame's files come from Vite, as the UI's do; only its origin is ever asked,
/// and a redirect is never followed.
fn from_dev_server(dev: &Url, request: &Request<Vec<u8>>) -> Option<(Vec<u8>, String)> {
    let uri = request.uri();
    if !dev_route(uri.path(), uri.query()) {
        return None;
    }
    let path = uri.path_and_query()?.as_str();
    let mut response = ureq::get(format!("{}{path}", dev.origin().ascii_serialization()))
        .config()
        .max_redirects(0)
        .build()
        .call()
        .ok()?;
    if response.status() != StatusCode::OK {
        return None;
    }
    let kind = response
        .headers()
        .get(CONTENT_TYPE)?
        .to_str()
        .ok()?
        .to_owned();
    let body = response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .ok()?;
    Some((body, kind))
}

pub fn response_for(
    app: &AppHandle,
    webview: &str,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let dev = crate::main_window::dev_url(app);
    let ui = crate::main_window::ui_url(dev.as_ref());
    serve(
        crate::main_window::renders_plugins(webview),
        request,
        &ui,
        || match &dev {
            Some(dev) => from_dev_server(dev, request),
            None => {
                let path = request.uri().path();
                bundled(path).then(|| embedded(app, path)).flatten()
            }
        },
    )
}

/// A frame document names the one origin it may talk to, from this trusted response: it cannot learn
/// it itself, since its referrer is withheld and `location.ancestorOrigins` may then read `null`.
/// Without a `<head>` the frame finds no host and never answers, so its fence stays code.
fn with_host(body: Vec<u8>, ui: &Url) -> Vec<u8> {
    match String::from_utf8(body) {
        Ok(html) => html
            .replacen(
                "<head>",
                &format!(
                    "<head><meta name=\"docdock-host\" content=\"{}\">",
                    ui.origin().ascii_serialization()
                ),
                1,
            )
            .into_bytes(),
        Err(error) => error.into_bytes(),
    }
}

/// Only windows that render fences get files; every answer, refusals included, carries the policy.
fn serve(
    allowed: bool,
    request: &Request<Vec<u8>>,
    ui: &Url,
    file: impl FnOnce() -> Option<(Vec<u8>, String)>,
) -> Response<Vec<u8>> {
    let (status, body, kind) = if !allowed {
        (StatusCode::FORBIDDEN, Vec::new(), None)
    } else if request.method() != Method::GET {
        (StatusCode::METHOD_NOT_ALLOWED, Vec::new(), None)
    } else {
        match file() {
            Some((body, kind)) if kind.starts_with("text/html") => {
                (StatusCode::OK, with_host(body, ui), Some(kind))
            }
            Some((body, kind)) => (StatusCode::OK, body, Some(kind)),
            None => (StatusCode::NOT_FOUND, Vec::new(), None),
        }
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&policy(ui)).expect("ASCII policy"),
    );
    // An opaque document loads its module scripts in CORS mode, as origin `null`.
    headers.insert(
        ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("null"),
    );
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Some(kind) = kind.and_then(|kind| HeaderValue::from_str(&kind).ok()) {
        headers.insert(CONTENT_TYPE, kind);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    const UI: &str = "http://tauri.localhost";

    fn get(path: &str) -> Request<Vec<u8>> {
        Request::get(path).body(Vec::new()).unwrap()
    }

    fn served(allowed: bool, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
        serve(allowed, request, &Url::parse(UI).unwrap(), || {
            Some((b"x".to_vec(), "text/javascript".into()))
        })
    }

    /// The frame's policy is the reviewed one, pinned whole like `main`'s: catches a frame document
    /// that keeps its origin (which the IPC would count as local and `by_window` would answer with
    /// `main`'s commands), and any source, frame or network loosening.
    #[test]
    fn every_response_carries_the_whole_frame_policy() {
        let post = Request::post("/sandbox/mermaid.html")
            .body(Vec::new())
            .unwrap();
        for response in [
            served(true, &get("/sandbox/mermaid.html")),
            served(false, &get("/sandbox/mermaid.html")),
            served(true, &post),
            serve(true, &get("/x"), &Url::parse(UI).unwrap(), || None),
        ] {
            assert_eq!(
                response.headers()[CONTENT_SECURITY_POLICY],
                "sandbox allow-scripts; default-src 'none'; \
                 script-src http://docdock-plugin.localhost; \
                 style-src http://docdock-plugin.localhost 'unsafe-inline'; base-uri 'none'; \
                 form-action 'none'; frame-ancestors http://tauri.localhost"
            );
        }
    }

    /// Catches a frame left without its host origin (it would never draw) or given another one.
    #[test]
    fn frame_documents_name_the_ui_origin_as_their_host() {
        let ui = Url::parse(UI).unwrap();
        let html = serve(true, &get("/sandbox/mermaid.html"), &ui, || {
            Some((
                b"<html><head><meta charset=utf-8></head><head></head></html>".to_vec(),
                "text/html; charset=utf-8".into(),
            ))
        });
        assert_eq!(
            html.body(),
            b"<html><head><meta name=\"docdock-host\" content=\"http://tauri.localhost\">\
              <meta charset=utf-8></head><head></head></html>"
        );
        let script = served(true, &get("/assets/mermaid.js"));
        assert_eq!(script.body(), b"x");
    }

    #[test]
    fn only_windows_that_render_fences_get_files() {
        let response = serve(
            false,
            &get("/sandbox/mermaid.html"),
            &Url::parse(UI).unwrap(),
            || panic!("must refuse before reading a file"),
        );
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(response.body().is_empty());
        assert_eq!(
            served(true, &get("/sandbox/mermaid.html")).status(),
            StatusCode::OK
        );
    }

    #[test]
    fn production_serves_only_frame_documents_and_bundled_chunks() {
        assert!(bundled("/sandbox/mermaid.html"));
        assert!(bundled("/assets/mermaid-B1x_9.js"));
        assert!(bundled("/assets/mermaid-B1x_9.css"));
        for path in [
            "/index.html",
            "/",
            "/sandbox/",
            "/sandbox/.html",
            "/sandbox/mermaid.js",
            "/sandbox/../index.html",
            "/sandbox/a/b.html",
            "/assets/../index.html",
            "/assets/x.html",
            "/assets/x.svg",
            "/assets/%2e%2e/index.js",
        ] {
            assert!(!bundled(path), "{path}");
        }
    }

    /// Catches the dev proxy forwarding the UI's modules or any other dev server path to a frame.
    #[test]
    fn dev_serves_only_frame_routes() {
        for (path, query) in [
            ("/sandbox/mermaid.html", None),
            ("/src/sandbox/mermaid.ts", None),
            ("/src/sandbox/frame.css", Some("import")),
            ("/src/lib/plugins/contract.ts", None),
            ("/@vite/client", None),
            ("/node_modules/.vite/deps/mermaid.js", Some("v=ef379c62")),
        ] {
            assert!(dev_route(path, query), "{path}");
        }
        for (path, query) in [
            ("/", None),
            ("/index.html", None),
            ("/src/main.ts", None),
            ("/src/lib/ipc.ts", None),
            ("/@fs/C:/Users/x/notes/a.md", None),
            ("/@vite/client/x", None),
            ("/sandbox/../src/main.ts", None),
            ("/src/sandbox/%2e%2e/main.ts", None),
            ("/src/sandbox/a\\b.ts", None),
            ("/sandbox/mermaid.html", Some("url=http://example.com/")),
        ] {
            assert!(!dev_route(path, query), "{path}");
        }
    }

    #[test]
    fn frames_navigate_only_within_the_plugin_origin() {
        assert!(frame_allowed(
            "http://docdock-plugin.localhost/sandbox/mermaid.html"
        ));
        for url in [
            "http://note-asset.localhost/photo.png",
            "http://tauri.localhost/",
            "http://ipc.localhost/probe",
            "https://docdock-plugin.localhost/",
            "http://docdock-plugin.localhost.example.com/",
            "http://docdock-plugin.localhost:8080/",
            "https://example.com/",
            "about:blank",
            "data:text/html,x",
            "ms-settings:",
            "not a url",
        ] {
            assert!(!frame_allowed(url), "{url}");
        }
    }

    #[test]
    fn note_assets_refuse_plugin_frames() {
        let headers = |pairs: &[(&'static str, &str)]| {
            let mut map = HeaderMap::new();
            for (name, value) in pairs {
                map.insert(*name, HeaderValue::from_str(value).unwrap());
            }
            map
        };
        assert!(from_frame(&headers(&[("origin", "null")])));
        assert!(from_frame(&headers(&[(
            "referer",
            "http://docdock-plugin.localhost/sandbox/mermaid.html"
        )])));
        assert!(!from_frame(&headers(&[])));
        assert!(!from_frame(&headers(&[(
            "referer",
            "http://tauri.localhost/"
        )])));
        assert!(!from_frame(&headers(&[(
            "origin",
            "http://tauri.localhost"
        )])));
    }

    /// `main`'s policy is the reviewed one: the only change for plugins is a `frame-src` naming
    /// the plugin origin. Any other loosening fails here first.
    #[test]
    fn main_policy_frames_only_the_plugin_origin() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let security = &config["app"]["security"];
        assert_eq!(
            security["csp"],
            serde_json::json!({
                "default-src": "'none'",
                "script-src": "'self'",
                "style-src": "'self'",
                "img-src": "'self' http://note-asset.localhost",
                "media-src": "http://note-asset.localhost",
                "connect-src": "http://ipc.localhost",
                "object-src": "'none'",
                "base-uri": "'none'",
                "form-action": "'none'",
                "frame-src": ORIGIN,
            })
        );
        let keys: Vec<_> = security.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["csp"]);
    }
}
