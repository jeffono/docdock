# 0015 — Frontmatter timestamps (`created` and `updated`)

**Context:** filesystem creation and modification times do not survive imports (such as Joplin's
Markdown + Frontmatter export), cloud syncs, git checkouts, drive copies or backup restores. DocDock
already parses `created` and `date` for the `date:` search filter (`markdown.ts`, `query-date.ts`),
while card dates, note ordering and date groups rely solely on filesystem timestamps and ignore
`updated`. Durable metadata belongs in the note's own frontmatter ([0002](0002-content-in-files.md)).

**Decision:**

- **Canonical keys and format:** DocDock writes `created` and `updated` in YAML frontmatter as
  RFC 3339 UTC timestamps (`YYYY-MM-DDTHH:MM:SSZ`, e.g. `2026-11-28T18:45:00Z`). The UI renders them
  in the user's local time zone.
- **Accepted read forms:** parsers accept full dates (`YYYY-MM-DD`) and timestamps using either `T`
  or a space separator, with `Z`, a numeric offset (`±HH:MM` or `±HHMM`) or no time zone (matching
  Joplin, Hugo, Obsidian and ISO 8601 exports).
- **Precedence:**
  - **Creation time** (ordering by Date created, creation date groups, tooltip): valid frontmatter
    `created`, else filesystem creation time, else filesystem modification time. Keep `date` as a
    secondary fallback only in the `date:` search filter (`created` → `date` → effective modified
    time), because a note's `date:` field often records a meeting or event rather than when the note
    was written.
  - **Modification time** (default card date, ordering by Date modified, modification date groups):
    valid frontmatter `updated`, else `modified`, else `lastmod`, else filesystem modification time.
    When an explicit modification key is present and valid, it wins over filesystem `mtime` (never
    `max(frontmatter, mtime)`, which would break freshly imported files).
- **Conservative write policy (hybrid):**
  - Never rewrite a note merely because it was listed, read or searched.
  - A preference, **"Record dates in frontmatter"** (enabled by default), controls whether DocDock
    adds `created` and `updated` to new notes and to edited notes that lack them.
  - When an edited note already has a modification key (`updated`, `modified` or `lastmod`), DocDock
    updates that existing key in place (keeping its key name) even if the preference is off, so
    imported notes do not stay frozen at their import timestamp after being edited.
  - Writes happen **at most once per editing session, when leaving editing** (the same leave-editor
    lifecycle as tag repair and exit flush, covering both the panel editor and floating post-its),
    and only when the note's content changed during that session. Mid-typing autosaves never mutate
    the frontmatter, preserving CodeMirror's undo history and cursor position.
  - Save conflict detection (`notes_save`, `float_save_note`) remains strictly byte-hash based,
    independent of editorial timestamps.
- **Explicit backfill:** provide an atomic, version-checked action that writes missing `created`
  and/or `updated` keys from current filesystem timestamps (never overwriting existing valid keys),
  preserving BOM, mixed line endings and untouched YAML. Available per note (card menu) and in batch
  (folder menu and Preferences, behind `ConfirmDialog`), skipping notes currently being edited and
  reporting skipped or conflicted files.

**Consequences:**

- Imported notes with `created` / `updated` immediately sort, group and display their true history
  without rewriting files on disk.
- Edits made in external editors that do not update frontmatter leave `updated` stale until the note
  is edited in DocDock or updated manually; this is accepted so imports and copies stay truthful.
- Reading or opening a note never changes `updated`.
- UTC `Z` timestamps are unambiguous across time zones and valid in YAML/ISO 8601/Joplin/Hugo;
  Obsidian's native "Date & time" property widget expects offset-free timestamps and may show them
  as plain text while keeping them searchable.
