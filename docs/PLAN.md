# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

## Next

### M21 — Frontmatter timestamps (`standard`, S–M)

Decision in [0015](decisions/0015-frontmatter-timestamps.md). Unify note dates around durable YAML
frontmatter (`created` and `updated` in RFC 3339 UTC `YYYY-MM-DDTHH:MM:SSZ`) with filesystem
fallback, conservative leave-edit updates and explicit backfill.

1. **Parsing and unified effective dates (`standard`, S):**
   - Extend `frontmatter()` (`src/lib/features/notes/markdown.ts`) to extract `updated`, `modified`
     and `lastmod` alongside `created` and `date`, parsed with `metadataDate()` (`query-date.ts`,
     which already accepts space/`T`, `Z`, offsets and date-only forms).
   - Expose effective `created` (`created` → FS created → FS modified) and effective `modified`
     (`updated` → `modified` → `lastmod` → FS modified) from the search index (`search.ts`), while
     keeping `filterDate` (`created` → `date` → effective modified) for the `date:` query token so
     event/meeting `date:` values do not distort creation ordering.
   - Wire `order.ts`, `grouping.ts` and `Card.svelte` (displayed date and hover full local date) to
     effective dates; add `created` and `updated` to `commonKeys` in `properties.ts`.
2. **Conservative hybrid write policy (`standard`, S):**
   - Add `record_frontmatter_dates` (`bool`, default `true`) in `settings.json` (`notes.rs`,
     `ipc.ts`, Preferences > General).
   - Add pure frontmatter timestamp editing helpers (`src/lib/features/notes/frontmatter-dates.ts`)
     that insert or update RFC 3339 UTC strings (`YYYY-MM-DDTHH:MM:SSZ`) while preserving BOM,
     mixed line endings, untouched YAML and an existing modification key's name (`updated`,
     `modified` or `lastmod`).
   - New notes created in DocDock seed `created` and `updated` when the preference is on.
   - When leaving editing (panel editor and floating post-its, including the exit-gate flush, in
     the same lifecycle hook as `repairTags`), if the note actually changed in that session, update
     its modification key (or add `created` + `updated` if the preference is on) once; never mutate
     the buffer mid-typing, never rewrite on read/discard/conflict, and keep save conflict checks
     purely byte-hash based.
3. **Explicit backfill for missing dates (`standard`, S):**
   - Add Rust command `notes_backfill_dates` (accepting either a single note path, an optional
     folder prefix or the whole folder) running off the main thread under `SAVING` with atomic
     `ReplaceFileW` and base-version checks: fills missing `created` and/or `updated` from current
     filesystem timestamps without overwriting valid existing keys, preserves BOM/line endings,
     skips notes holding an active edit lease, and returns `{ updated, skipped, conflicted }`.
   - Expose in the card context menu (when `created` or `updated` is missing), in the folder header
     menu, and in Preferences > General (showing count of notes missing dates, behind
     `ConfirmDialog`).
4. **Verification and docs:** pure tests for precedence, key/BOM/CRLF preservation and
   once-per-session leave-edit writes; Rust tests for atomic backfill, existing-key preservation
   and edit-lease/conflict skipping; update `docs/ARCHITECTURE.md`, `docs/DESIGN.md` and
   `src/lib/i18n.ts`.

### M22 — Collapsible groups, nested breadcrumbs and explicit archiving (`standard`, M)

Decision in [0016](decisions/0016-archived-notes.md). Keep legacy and reference notes out of
immediate view without introducing a tree-view sidebar, while reflecting explicit archiving on disk
in `_archived/`.

1. **Collapsible folder and date groups with nested breadcrumbs (`standard`, S–M):**
   - Pure collapse rules in `grouping.ts` and `list.ts`: collapsing a folder hides both its direct
     notes and every nested subfolder (`folder === collapsed || folder.startsWith(collapsed + "/")`)
     and computes the total hidden note count shown muted on the right of the header; collapsing a
     date group hides its notes with its count.
   - Render nested folder headers in the single content column (`docs/DESIGN.md`) without tree
     indentation: muted parent breadcrumb segments (`Finanças / ` in `--color-muted`), primary leaf
     name (`IRPF` in `--color-fg`), and a subtle vertical gap (`--space-3`) separating distinct
     folder groups.
   - Make date group headers keyboard-selectable alongside folder labels in `list.ts` (`navKeys`,
     `jumpSection`); toggle collapse via click, `→`/`←`, `Enter` or `Space`.
   - Persist collapsed folder and date keys inside `.docdock/` (e.g. `.docdock/collapsed-groups.json`
     alongside `collapsed.json`, honoring [0009](decisions/0009-note-privacy.md)), updating stored
     folder keys on folder rename or delete.
2. **Explicit archiving in `_archived/` (`standard`, M):**
   - Pure path rules (`isArchived`, `archivePath`, `unarchivePath`, matching root `_archived`
     case-insensitively on Windows) that preserve subfolder hierarchy (`a/b/note.md` ↔
     `_archived/a/b/note.md`, root fallback for direct `_archived/note.md`).
   - Add Rust `notes_archive` and `notes_unarchive` reusing `relocate` under `SAVING` with
     base-version checks, creating needed parent folders inside the trusted root, handling free-name
     collisions, rewriting relative links (`movedLinks` in `links.ts`), unpinning on archive
     (restored on Undo) and closing any open floating post-it for that note.
   - Ensure attachment reference scanning (`attachments.rs` and delete's `notes_send_pending`)
     continues treating notes inside `_archived/` as live references so their images are never
     reported or deleted as unused.
   - Update `search.ts`, `query.ts`, `list.ts`, `Notes.svelte`, `Card.svelte` and `MovePicker.svelte`:
     exclude `_archived/` from the default list and default search; add `is:archived` token (and
     Filter menu entry); show a quiet footer row ("Show N archived results") when a normal search
     has archived matches; add Archive / Unarchive card actions with amber Undo notice; omit
     `_archived` from the generic Move picker.
3. **Verification and docs:** pure tests for cascade collapse, hidden counts, breadcrumb splitting,
   keyboard navigation, archive/unarchive path mapping, relative link rewriting and `is:archived`
   filtering; Rust tests for atomic archive/unarchive, Undo pin restore and archived-note attachment
   protection; update `docs/ARCHITECTURE.md`, `docs/DESIGN.md` and `src/lib/i18n.ts`.

### M23 — Named spaces, primary-space Scratchpad and cross-space search (`standard` to `advanced`, M–L)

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

- M24 — Rich content and plugin boundary (standard to advanced, M–L):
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
- M25 — Tasks (advanced, M for local; L–XL if adding native sync): split into two layers, since
  Microsoft To Do retires on 2027-06-30 with no personal-account replacement. First, local Markdown
  tasks (Obsidian Tasks-compatible dates and recurrence), gathered, filtered, toggled and
  quick-added inside DocDock (already usable on Android via folder sync with Markor, Zettel Notes or
  Obsidian Mobile). Second, if native mobile reminders are still needed, add open-standard
  bidirectional sync — CalDAV (`VTODO`) or serverless DecSync + Tasks.org (F-Droid) over Syncthing —
  rather than a proprietary cloud API (likely as a plugin once M24's boundary exists).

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
