# 0004 — Untrusted content in the main window

**Context:** markdown is rendered in the UI itself, which talks to Rust. A note may come from third
parties through synchronization or download. HTML injected into the `main` window would reach every
command, and opening a note must not trigger network access. In Tauri 2.12.5, the asset protocol has broad
scope, CSP does not prevent navigation and `tauri.conf.json` offers no per-window navigation control.

**Decision:**

- **Markdown:** rendered in the UI as DOM nodes from an allowlisted model, never as HTML; see
  [0007](0007-one-markdown-parser.md). Raw text never goes into the DOM as HTML.
- **Local assets:** the custom `note-asset` protocol serves allowlisted images and playback media
  inside the notes folder. The type comes from the canonical target, and both the request and that
  target must have an extension in the same category. Reads check the file handle against the resolved
  path. Responses use `nosniff` and `no-store`.
- **SVG:** the original exclusion addressed scripts in SVG documents. The reader and image windows
  now load SVG only via `<img>`, where the browser disables scripts and external resources, and the
  SVG response carries `Content-Security-Policy: sandbox` to disable scripting in document contexts.
  The app CSP still forbids objects and allows frames only from the plugin origin
  ([0019](0019-plugins.md)), and the navigation guard blocks leaving the UI.
- **Playback:** only the panel and live post-its load local audio and video through native media
  elements. The protocol reads one bounded byte range per response, with 206 and `Content-Range` for
  a valid range and 416 for a malformed or unsatisfiable one. The main UI's `media-src` permits only
  `note-asset`.
- **Only app windows read assets:** the protocol is registered in all WebViews, including the `web`
  window, and the `lib.rs` barrier covers only commands. The request carries the WebView label: `main`
  and the secondary app windows of [0014](0014-app-windows.md) are answered, and any other gets 403.
  Without this, a site could learn which files exist and display them.
- **CSV and PDF:** these are IPC-only. CSV is read as bounded UTF-8 and the table uses literal text
  cells. A PDF card requires a click. Rust independently resolves the path with a `.pdf` extension
  on the request and canonical target, holds the verified path through shell dispatch and asks the
  system to open it in the associated app.
- **Remote images:** blocked by CSP for privacy.
- **CSP:** `default-src 'none'`, with `'self'` for scripts, styles and images, `note-asset` for local
  images and playback media, IPC at `http://ipc.localhost` and `frame-src` only
  `http://docdock-plugin.localhost` for sandboxed plugin frames ([0019](0019-plugins.md)); a test in
  `plugins.rs` pins the whole policy. No `'unsafe-inline'`,
  `dangerousDisableAssetCspModification` or `devCsp`.
- **Navigation:** `main` is created in `main_window.rs` with `create: false`, because only the builder
  accepts per-window rules. It navigates only within the UI origin, `http://tauri.localhost` in the
  production build and `devUrl` in dev, and never opens another window. Its subframes navigate only
  within the plugin origin and no frame launches an external scheme (`platform/guard.rs`).
- **`Object.freeze(Object.prototype)`:** injected only in app windows, and applied only to their
  top-level document: WebView2 also runs it in subframes, where it would break plugin frames
  ([0019](0019-plugins.md)). Tauri's `freezePrototype` runs in every WebView and would break sites
  in the `web` window.
- **Capabilities:** `main` gets only the event permissions it uses (`listen`, `unlisten`,
  `emit_to`), not `core:default`; app commands need no permission and pass the `by_window` barrier.
  Secondary app windows have no capability and their own command list; see
  [0014](0014-app-windows.md).
  The debug-only tweak window gets its own event permissions at startup. Native pickers and dialogs
  are called by Rust through `rfd`; no dialog plugin is registered.

**Consequences:**

- CSP exists only in the production build. In desktop dev, the page comes directly from Vite, without
  passing through the Tauri protocol that adds the header, and `devCsp` would have no effect. Test security
  and styling in the production build.
- The UI cannot use a `style` attribute in HTML, runtime `<style>`, `eval` or `data:`. Setting styles
  through CSSOM works, and Svelte CSS is emitted as a file, so there is no `<style>` nonce.
- The UI's `<form>` must call `preventDefault`: `form-action 'none'` blocks actual submission.
- CSP covers subframes and `on_navigation` covers the main frame. This control fails open for a URL the
  `url` crate cannot parse, which Chromium should not produce.
- Links in rendered content do not navigate main. The UI intercepts link clicks and opens web pages
  in the panel through its validated command. Opening a note link in the system browser uses the
  external command, which independently validates http(s) and mailto links. Never relax
  `on_navigation` or `on_new_window` for this.
- The `note-asset` path is relative to the notes folder, with percent-encoding. The renderer builds
  `src` as `http://note-asset.localhost/<path>`.
- Accepted risk: swapping a folder in the notes tree for a junction between `resolve` and the write can
  redirect a save; it needs concurrent local write access to the tree and a target holding the same bytes
  as the base version. Handle-based validation is deferred.
