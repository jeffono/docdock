# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

## Next

### M23a — Links between notes (`standard`, S–M)

Relative Markdown links to notes render without a target and open nothing, and nothing helps writing
one. Make them work before M23 protects them, in ordinary Markdown so any editor reads them:

1. Pure resolution in `links.ts`: `notePath(href, note)` resolves a relative destination to a `.md`
   path inside the notes folder, as `imagePath` does (percent-decoded, no scheme or backslash, never
   above the folder, case-insensitive against the listing); a `#fragment` is kept apart and ignored
   for now. M23 reuses it to find referrers.
2. Following: in reading (expanded note, card and post-it) a link resolving to a listed note opens it
   as a card click does, through the editor's save guard; one that resolves to no note shows a quiet
   notice. The link menu offers Open note and Copy link. External gestures do nothing for notes.
3. Writing: typing `[[` in the editor opens a completion of note titles (CodeMirror autocomplete, as
   the slash commands); choosing one inserts `[Title](relative/path.md)` with the same
   percent-encoding as image links. No `[[wikilinks]]` are stored.
4. Out of scope: backlinks and heading anchors.
5. Verification: pure tests for resolution (relative depth, encoded names, case, escapes above the
   folder, fragments) and for the inserted destination; manual script for following from card,
   expanded note and post-it. Update `docs/ARCHITECTURE.md` and `docs/DESIGN.md`; UI text through
   `src/lib/i18n.ts`.

### M23 — Keep inbound links valid on note and folder moves (`advanced`, M)

Today a rename, move or archive rewrites only the moved notes' own relative links ("Rename, move and
delete" in `docs/ARCHITECTURE.md`); links from other notes break. Record the decision (`0018`)
before starting, since it edits notes the user did not touch:

1. Pure rules in `links.ts`: `inboundLinks(text, notePath, moves)` rewrites relative Markdown links
   and images whose target resolves to a moved note, or to any path below a moved folder, keeping
   anchors, titles, percent-encoding and link style; never touches external, absolute or
   unresolved links. One function serves rename, move, archive/unarchive and folder move.
2. Finding referrers: scan every note in the folder (`_archived/` included, `.docdock/` excluded)
   off the main thread, with `read_resolved` and `MAX_NOTE_BYTES`, returning only the notes whose
   links resolve to a moved path; drop the read text afterwards (0009).
3. Writing: versioned saves per note (`notesRewrite` with base version), so an external change is
   never overwritten; notes open in the panel editor or a post-it go through their editor instead.
   Report notes skipped by conflict or error in an amber notice naming the count.
4. UX: after the move, "Updated links in N notes" in the existing notice; Undo reverts the
   inbound rewrites with the same version checks. Product questions to settle when detailing:
   confirm before rewriting when N is large, and whether a preference can turn it off.
5. Verification: pure tests for link resolution and rewriting (relative depth, folders, encoded
   names, anchors, case-insensitive matching); Rust tests for referrer scanning limits; manual
   script for open editors and post-its. Update `docs/ARCHITECTURE.md` and `docs/DESIGN.md`.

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
   - UI: add a compact space switcher in Notes (shown when 2+ spaces are configured, with keyboard
     shortcut) and a Spaces management block in Preferences > General to add, rename, reorder,
     remove, set optional `.cryptomator` vault file per space, clearly indicate which space is
     **Primary**, and change the **Primary** space (with `ConfirmDialog` when `.docdock/scratchpad.md`
     exists in the old or target space so no Scratchpad text is overwritten).
2. **On-demand stateless cross-space search (`advanced`, M–L):**
   - Add Rust command `notes_search_other_spaces` running off the main thread: evaluates the current
     query (`text`, `#tags`, `date:`, `is:link`, `has:gallery`, `is:archived`) across each non-active
     space whose folder is available and passes `folder_id` verification (`identity`), using
     `read_resolved` and `MAX_NOTE_BYTES`, returning `{ hits, skipped }` (`spaceId`, `spaceName`,
     `path`, `title`, `snippet`, `modified`; skipped spaces with `unavailable` / `missing` /
     `unrecognized`) and dropping all read note text immediately after answering.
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
