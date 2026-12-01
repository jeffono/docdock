# 0016 — Explicit archiving in `_archived/`

**Context:** long-lived and imported note libraries accumulate historical notes that should not be
deleted, yet should not clutter the quick-reference list or compete with active notes in everyday
searches. Keeping archive flags only in an app database would vanish outside DocDock
([0002](0002-content-in-files.md)), while editing frontmatter on hundreds of imported notes modifies
note content and makes bulk archiving outside the app awkward.

**Decision:**

- **Disk layout:** archived notes live under `_archived/` at the root of the notes folder. Like
  `_pinned.md` ([0005](0005-pinned-items.md)), the leading underscore keeps it visible in File
  Explorer, sync clients and other Markdown tools while distinguishing it from internal `.docdock/`.
- **Subfolder preservation:** archiving `a/b/note.md` moves it to `_archived/a/b/note.md` (choosing
  a free name on collision, as `relocate` does). Unarchiving `_archived/a/b/note.md` moves it back
  to `a/b/note.md` (recreating missing parent folders inside the trusted root, or taking a free name
  if occupied), so no sidecar map is needed to remember the original folder. A note placed directly
  at `_archived/note.md` unarchives to the root `note.md`.
- **Move, links, pins, floats and Undo:** archiving and unarchiving reuse `relocate` under `SAVING`
  with base-version checks and relative-link rewriting (`movedLinks` in `links.ts`). Archiving
  removes any matching entry from `_pinned.md` and closes any open floating post-it for that note;
  both show an amber Undo notice (restoring path, relative links and pin) using the same session
  lifecycle as Delete.
- **Attachments invariant:** notes inside `_archived/` remain live notes for attachment reference
  scanning (`attachments.rs` and delete's pending-image cleanup). Images referenced only by archived
  notes count as in use and are never offered under "Unused attachments" or removed when another note is
  deleted.
- **Visibility and search:**
  - Notes under `_archived/` are excluded from the default unfiltered note list (flat, date-grouped
    and folder-grouped) and from default search results.
  - When a search query matches archived notes, a quiet footer row appears below active results
    ("Show N archived results") so the user can expand them on demand without changing screens.
  - An explicit `is:archived` search token lists and searches directly inside `_archived/`, with
    Unarchive and Delete available from the card menu.
  - Archived notes do not suppress the automatic "Create" row for active notes when searching without
    `is:archived`.
- **Deleting archived notes** follows the same Recycle Bin / `.docdock/trash` path as active notes.

**Consequences:**

- Archiving is reflected immediately outside DocDock; users can bulk-archive entire imported
  subtrees directly in File Explorer by moving them into `_archived/`.
- Archiving rewrites the moved note's own relative links (`movedLinks`), not inbound links from
  other notes (consistent with Move in [ARCHITECTURE.md](../ARCHITECTURE.md#rename-move-and-delete)).
- Older DocDock versions see `_archived/` as an ordinary subfolder, so mixed-version sync never
  hides or corrupts notes.
- The root folder name `_archived` (case-insensitive on Windows) is reserved for archiving; the
  generic Move picker omits `_archived` in favor of the dedicated Archive and Unarchive actions.
