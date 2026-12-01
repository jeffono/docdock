# 0019 — Plugins run sandboxed, with effects mediated by Rust

**Context:** rich content such as Mermaid diagrams, and later text actions or small widgets, needs
code that DocDock does not write: large libraries that parse note text, and one day third-party
code. `main` holds every app command, the edit leases and note text, so script in it reaches all of
that ([0004](0004-untrusted-content.md)); post-its reach their own note and commands
([0014](0014-app-windows.md)). Nothing derived from notes may leave the notes folder or reach the
network ([0009](0009-note-privacy.md)). In Tauri 2.12.5 on Windows, initialization scripts and the
IPC are injected into subframes too, a subframe's requests carry its WebView's label, and a
registered URI scheme counts as a local origin for the IPC.

**Decision:** two invariants hold for every plugin, built in or not:

- **No plugin code in an app window's own documents.** Plugin code runs only in a sandboxed,
  opaque-origin document (an iframe today) that cannot reach the IPC or `note-asset`: its
  documents come from the `docdock-plugin` scheme, whose every response carries
  `Content-Security-Policy: sandbox allow-scripts` and a policy that loads only the plugin's own
  files, with no frames and no local assets. The opaque origin makes the IPC refuse it (`Origin: null` is not a valid URL), and
  `main`'s policy widens only `frame-src`, to that one origin. The host and the frame talk only by
  `postMessage`, and each side validates the sender and the message shape.
- **Every sensitive effect is mediated by Rust.** Network access to an allowlist, reading or
  writing notes and running a local program happen only through Rust, each behind a permission the
  plugin's manifest names explicitly, checked in Rust for the calling plugin. No permission exists
  yet, so no plugin has any such effect.

**Contract v0 (experimental, internal, may change without notice):**

- **Manifest:** `{ id, contract: 0, entry, fences, permissions }`. `id` names the plugin; `entry`
  is its frame document under `sandbox/`; `fences` lists the code-fence languages it renders;
  `permissions` is empty. Manifests are built in (`src/lib/plugins/contract.ts`); there is no plugin
  folder, no third-party loading and no setting to enable plugins.
- **Extension point:** code-fence renderers only. A fence whose language a manifest lists renders
  in a frame where the reading view shows it, in the expanded panel card and in post-its; elsewhere
  it stays a code block. The model of [0007](0007-one-markdown-parser.md) is unchanged: the fence
  is a DOM code block that the frame replaces once drawn and that stays on any failure.
- **Messages:** version `v: 0`. The host sends `{ v, type: "render", source }` once the frame
  loads. The frame answers `{ v, type: "size", height }` whenever its height changes and
  `{ v, type: "error" }` if it cannot render. A height above 4096 px counts as an error, since the
  drawing would show clipped. The host accepts only messages whose source is one of its frames
  and whose origin is `null`. The frame accepts only its parent's, from the UI origin that the
  plugin scheme writes into its document (a `docdock-host` meta), and posts only to that origin;
  without it the frame never answers. Anything else is ignored.
- **Built in:** Mermaid, with `securityLevel: "strict"` and the app's tokens as its theme.
- Text actions and widgets or tabs are not part of v0; they come when a real use needs them.

**What the frame policy enforces, and what it does not:** it blocks every fetch, XHR, WebSocket and
EventSource, every subresource outside the plugin origin, nested frames, form submissions, top-level
navigation and pop-ups. It does not cover WebRTC (no `RTCPeerConnection` restriction in the CSP that
WebView2 enforces) or DNS prefetch hints, and WebView2 offers no per-frame switch for either; the
only knobs are browser arguments for the whole environment. Mermaid opens neither, so built-in
plugins hold [0009](0009-note-privacy.md), but the frame is not a network guarantee for arbitrary
code: loading third-party plugin code first needs an enforced outbound policy for its frames,
verified on WebView2.

**Verified on WebView2** in the production app, from a Mermaid frame: `invoke` never answered,
`fetch` to `ipc.localhost` and `note-asset` was blocked, `self.origin` was `"null"`, navigating the
top window threw `SecurityError`, `window.open` returned `null`, and `main` kept its frozen
prototype.

**Consequences:**

- A plugin's output is pixels in a frame: the reading view cannot select, copy or search text
  inside it, and the frame takes no pointer input, so clicks reach the note around it.
- Every frame loads its plugin's code again: a note with many diagrams costs one renderer each, so
  a rendered note starts at most 20 and leaves later fences as code.
- Third-party plugins need a later decision on their distribution, signing and the permission
  prompts; these two invariants still bind it.
- `main`, post-its, the IPC barrier and `note-asset` stay as they are; the plugin scheme answers
  only the windows that render fences, and app windows cancel subframe navigations outside it.
- `Object.freeze(Object.prototype)` now applies only to an app window's top-level document: WebView2
  runs initialization scripts in subframes too, and libraries such as Mermaid assign to inherited
  properties like `valueOf`, which a frozen prototype refuses. The frame's own prototype protects
  nothing outside the frame.
