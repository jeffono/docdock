# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

- M26 — Rich content and plugin boundary (standard to advanced, M–L), on branch `m26`. Order: part 1
  (1a and 1b in parallel), review, then part 2.
  1. Low-cost safe Markdown and local media (standard, S–M):
     - 1a. Markdown syntax, all through `markdown.ts` for both views ([0007](decisions/0007-one-markdown-parser.md)):
       `==highlight==` as `<mark>`; collapsible callouts with Obsidian's fold markers
       (`> [!NOTE]-` closed, `> [!NOTE]+` open) as `<details>`/`<summary>`; MathML equations
       (`$…$`, `$$…$$`) with Temml, built as DOM nodes, `trust` off; clickable task checkboxes in
       the reading view of the panel and post-its (never the side preview), toggling only the
       marker's bytes and saving with the displayed version, so an external change is never
       overwritten.
     - 1b. Local media through `note-asset` ([0004](decisions/0004-untrusted-content.md) updated):
       SVG through `<img>` only, answered with `Content-Security-Policy: sandbox`; audio and video
       (`<audio>`/`<video controls>`, HTTP `Range`, `media-src` in the CSP); local CSV as a bounded
       table read as text; PDF as a card that opens it in the system app (validated command, only
       `.pdf` inside the notes folder; `pdf.js` only if the card proves insufficient). The unused
       attachment cleanup covers every new type.
  2. Sandboxed renderers and plugin model v0 (advanced, M–L): record the plugin decision first,
     locking only two invariants — never in-process plugin JS in `main` (protecting 0004 and 0009),
     and every sensitive effect (allowlisted network, note access, local CLI execution) mediated by
     Rust through explicit manifest permissions. Contract `v0` is internal and experimental: no
     third-party loading yet. First extension point: code-fence renderers, with Mermaid built in,
     rendering inside a sandboxed iframe with its own CSP without loosening `main`. Text actions
     (translation, AI writing) and isolated widgets/tabs (tickers, usage monitors, task sync) come
     only when a real use needs them.

## Next

## Later

- M27 — Tasks (advanced, M for local; L–XL if adding native sync): split into two layers, since
  Microsoft To Do retires on 2027-06-30 with no personal-account replacement. First, local Markdown
  tasks (Obsidian Tasks-compatible dates and recurrence), gathered, filtered, toggled and
  quick-added inside DocDock (already usable on Android via folder sync with Markor, Zettel Notes or
  Obsidian Mobile). Second, if native mobile reminders are still needed, add open-standard
  bidirectional sync — CalDAV (`VTODO`) or serverless DecSync + Tasks.org (F-Droid) over Syncthing —
  rather than a proprietary cloud API (likely as a plugin once M26's boundary exists).

Reassess later, without a stage:

- Optionally float the Scratchpad (standard, M), with its own window kind and save command, and an
  edit lease shared between the tab and the floating window.
- Privacy deterrents (former M18): Windows Hello lock after inactivity (advanced, M; high friction
  against the quick-reference hover flow, and Cryptomator already covers real encryption and
  biometrics; `floating::hide_all` and `show_all` remain in place if revisited) and optional
  `private: true` frontmatter blur (standard, S; opt-in shoulder-surfing deterrent).
- Dictation with local models, downloaded separately from the installer (advanced, L–XL). First test
  whether Windows voice typing (Win+H) in the editor covers the need.
- Code signing before 1.0 (see `docs/decisions/0008-distribution.md`). Free: SignPath Foundation once
  the project has verifiable reputation (it appears as publisher), or the Microsoft Store with a free
  individual account, which signs only MSIX. Tauri does not build MSIX, so the Store means a second
  channel without our updater, autostart through a package `StartupTask`, offline WebView2 and testing
  the panel packaged; a paid Store edition is a possible revenue model while the code stays MIT. Paid:
  Azure Artifact Signing (about US$10/month) or an OV certificate (about US$200–400/year).
- macOS and Linux: a new `platform/` implementation. On Wayland, the panel depends on layer-shell,
  which GNOME does not provide.
