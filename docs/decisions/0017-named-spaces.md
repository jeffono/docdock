# 0017 — Named spaces, primary-space Scratchpad and on-demand cross-space search

**Context:** users may want separate note libraries — for example Personal and Work, or any
arbitrary set of projects — with independent folders, sync tools or Cryptomator vaults, while
keeping global app preferences, Clipboard and a single unified Scratchpad. DocDock already stores
folder-scoped state inside each notes folder (`_pinned.md`, `.docdock/folder-id`,
`.docdock/floating.json`, `.docdock/trash`, [0009](0009-note-privacy.md)) and revokes/reopens
floating windows cleanly on folder switches ([0014](0014-app-windows.md)). Extending this to
multiple spaces must uphold two invariants: a unified Scratchpad must never write user text outside
a vault into AppData, and optional cross-space search must not cache or leak locked vaults or turn
every command into a multi-root architecture.

**Decision:**

- **Terminology and settings:** call them **Spaces** (not "Vaults", since a space may point to an
  unencrypted folder, with an optional Cryptomator `.cryptomator` file per space). `settings.json`
  stores an ordered list of user-named spaces (`id`, `name`, `folder`, `folder_id`, optional
  `vault_file`), `active_space_id` and `primary_space_id`. Settings still contain only paths,
  labels, ids and preferences — never note content or names ([0009](0009-note-privacy.md)). Existing
  single-folder `settings.json` files migrate transparently into one default primary space on first
  load.
- **One active space at a time:** only the active space is listed, indexed in `main`, watched for
  note changes, served by `note-asset`, targeted by new notes (including "Promote to note" from
  Scratchpad) and represented by open floating windows. Switching spaces runs the existing guarded
  switch lifecycle: flush editors, revoke floating windows without forgetting entries, start a new
  epoch, switch `active_space_id` and reopen the target space's floating windows. Preferences,
  Clipboard, Browser, theme, side, width and shortcuts remain global.
- **Unified Scratchpad in the primary space:** the Scratchpad remains a single global tab backed by
  `.docdock/scratchpad.md` (now `_scratchpad/`, [0024](0024-scratchpad-folder.md)) inside the
  **primary space's** folder — never in AppData — preserving
  [0009](0009-note-privacy.md).
  - Preferences clearly indicate which space is Primary and allow designating another space as
    Primary (confirming what happens if the new primary already has a `.docdock/scratchpad.md`, or
    offering to move the current text over cleanly without overwriting).
  - When the primary space is locked, missing or unrecognized, the Scratchpad shows the standard
    unavailable/unlock state even while another space is active, and never creates the missing
    folder.
  - When `primary_space_id != active_space_id`, `watch.rs` also observes only
    `.docdock/scratchpad.md` (and availability) in the primary space without listing or watching its
    notes.
- **On-demand, stateless cross-space search:**
  - Non-active spaces are never watched or indexed persistently in memory.
  - Cross-space search runs only on explicit user action during a search (e.g. a quiet footer action
    "Search other spaces" or toggle). Rust reads off the main thread; the UI matches.
  - For each non-active space, Rust checks availability and `folder_id` (`identity`) before reading
    and reads with the same `MAX_NOTE_BYTES` / `read_resolved` safety checks. It hands the texts to
    the UI in one answer, holding nothing afterwards. The UI applies the existing query rules
    (`query.ts`, `search.ts`), keeps only lightweight matches (`spaceId`, `spaceName`, `path`,
    `title`, `snippet`, `modified`) and drops the texts at once. Revised before implementation: the
    query rules exist only in TypeScript, and a second implementation in Rust would drift from them;
    the texts of an available, verified space briefly reach the same webview that already holds the
    active space's texts, while a locked space is still never read.
  - Spaces that are locked, missing, unavailable or unrecognized are reported explicitly in the
    result footer as **not searched** (naming each skipped space), so the user is never misled into
    thinking search covered everything.
  - Activating a cross-space match switches to that space through the normal guarded switch and
    opens the note there; editing, images (`note-asset`), pinning, moving, archiving and deleting
    stay strictly single-space.

**Consequences:**

- All [0009](0009-note-privacy.md) guarantees hold across multiple spaces: a locked Cryptomator
  space is never created, never held in memory and never leaks into an unlocked space's search or
  `note-asset`.
- Floating windows swap cleanly with the active space, avoiding multi-root `note-asset` and window
  registry complexity.
- If the primary space lives inside a Cryptomator vault and stays locked during work, the Scratchpad
  is intentionally unavailable until unlocked (or until the user changes the primary space).
- Cross-space search latency depends on reading other available spaces on demand, trading a small
  delay on an explicit secondary action for dramatically lower memory, concurrency and privacy risk.
