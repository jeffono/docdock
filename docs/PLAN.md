# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

## Next

### M24 — Named spaces, primary-space Scratchpad and cross-space search (`standard` to `advanced`, M–L)

Decision in [0017](decisions/0017-named-spaces.md). Support an arbitrary number of user-named spaces
backed by independent folders (each with an optional Cryptomator vault file) while keeping
Preferences, Clipboard and a single primary-space Scratchpad unified. Implement in two sub-stages:

1. **Named spaces, fast switcher and primary-space Scratchpad (`standard` to `advanced`, M):**
   - Extend `settings.json` (`notes.rs`) with `spaces: Vec<SpaceConfig>` (`id`, `name`, `folder`,
     `folder_id`, optional `vault_file`), `active_space_id` and `primary_space_id`, migrating
     existing single-folder settings transparently into one default primary space on load while
     preserving lenient deserialization and [0009](decisions/0009-note-privacy.md).
   - Switch active space via the existing guarded switch pipeline (flush editors,
     `floating::begin_switch`, new epoch, retarget `watch::monitor`, reopen target space's floating
     windows). Preferences, Clipboard, Browser, theme, side, width and shortcuts remain global.
   - Anchor `scratchpad_open` and `scratchpad_save` to `primary_space_id`'s folder (`root_for_space`
     with `folder_id` verification, never creating missing folders). When
     `primary_space_id != active_space_id`, `watch.rs` also observes `.docdock/scratchpad.md` (and
     availability) in the primary space without listing its notes. "Promote to note" creates the
     note in the **active** space.
   - UI: add a compact space switcher in Notes (shown when 2+ spaces are configured; Ctrl+Shift+K
     opens it, Alt+1…9 switches to the space at that position) and a Spaces management block in
     Preferences > General to add, rename, reorder, remove, set optional `.cryptomator` vault file
     per space, clearly indicate which space is **Primary**, and change the **Primary** space (with
     `ConfirmDialog` when `.docdock/scratchpad.md` exists in the old or target space so no
     Scratchpad text is overwritten).
2. **On-demand stateless cross-space search (`advanced`, M–L):**
   - Add Rust command `notes_search_other_spaces` running off the main thread: for each non-active
     space whose folder is available and passes `folder_id` verification (`identity`), read its
     notes with `read_resolved` and `MAX_NOTE_BYTES` and answer `{ spaces, skipped }` (texts per
     space; skipped spaces with `unavailable` / `missing` / `unrecognized`), holding nothing after.
     The UI evaluates the current query with the existing rules (`query.ts`, `search.ts`), keeps
     only `spaceId`, `spaceName`, `path`, `title`, `snippet`, `modified` per match and drops the
     texts (see [0017](decisions/0017-named-spaces.md)).
   - UI: show a quiet footer action ("Search other spaces") below active search results when 2+
     spaces exist; display grouped or space-badged matches plus an explicit quiet notice naming any
     locked/unavailable spaces that were not searched; activating a cross-space match switches to
     that space through the normal guarded switch and opens the note there.
3. **Verification and docs:** Rust tests for single-folder settings migration, primary-space
   Scratchpad when `primary != active` and when primary is locked/unrecognized, stateless
   cross-space search skipping locked/unrecognized spaces without creating folders, and floating
   window epoch handoff on space switch; frontend tests for switcher state, primary-space change
   confirmation and cross-space match activation; update `docs/ARCHITECTURE.md`, `docs/DESIGN.md`
   and `src/lib/i18n.ts`.

## Later

In this order:

- M25 — Rich content and plugin boundary (standard to advanced, M–L):
  1. Low-cost safe Markdown and local media (standard, S–M): clickable task checkboxes in reading
     view, `==highlight==`, collapsible callouts (`<details>`), local SVG via `<img>` with a
     `sandbox` CSP on `note-asset`, local audio/video (HTTP `Range` in `note-asset`, `media-src`,
     unused-attachment tracking), local CSV tables, MathML equations with Temml, and PDF embeds
     (system-open card first, or on-demand `pdf.js` canvas preview).
  2. Sandboxed renderers and incremental plugin model (advanced, M–L): Mermaid diagrams inside a
     sandboxed iframe with its own CSP without loosening `main`. Record the plugin decision before
     plugin work: lock only the two hard-to-reverse invariants — never in-process JS in `main`
     (protecting `0004` and `0009`), and all sensitive effects (allowlisted network, note access,
     local CLI execution) mediated by Rust through explicit manifest permissions. Start with an
     experimental `v0` contract and add extension points only as needed: code-fence renderers
     (Mermaid), text actions (translation, AI writing assistance) and isolated widgets/tabs (stock
     tickers, AI usage monitors, task sync connectors).
- M26 — Tasks (advanced, M for local; L–XL if adding native sync): split into two layers, since
  Microsoft To Do retires on 2027-06-30 with no personal-account replacement. First, local Markdown
  tasks (Obsidian Tasks-compatible dates and recurrence), gathered, filtered, toggled and
  quick-added inside DocDock (already usable on Android via folder sync with Markor, Zettel Notes or
  Obsidian Mobile). Second, if native mobile reminders are still needed, add open-standard
  bidirectional sync — CalDAV (`VTODO`) or serverless DecSync + Tasks.org (F-Droid) over Syncthing —
  rather than a proprietary cloud API (likely as a plugin once M25's boundary exists).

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
