# 0024 — The Scratchpad's drafts live in `_scratchpad/`, apart from app state

**Context:** the five Scratchpad pads were kept in `.docdock/` (`scratchpad.md`,
`scratchpad-2.md`…`scratchpad-5.md`) beside reconstructible state: the folder marker, collapsed
state, folds, floating windows, the pinned list's restore copy. `.docdock/` reads as app data, so a
user cleaning it up, or a sync or backup tool that skips hidden folders, loses drafts that exist
nowhere else (AGENTS.md: never lose content).

**Decision:**

- **Location:** the pads are `_scratchpad/scratchpad_01.md`…`scratchpad_05.md` at the root of
  the primary space's notes folder ([0017](0017-named-spaces.md)). Like `_archived/` ([0016](0016-archived-notes.md))
  and `_pinned.md` ([0005](0005-pinned-items.md)), the leading underscore keeps it visible in File
  Explorer, sync clients and other Markdown tools while marking it as DocDock's. A file's name says
  what it is wherever it is seen alone, as in another app's search, and its two-digit number is the
  pad the UI shows, sorting in order; pad commands still take only the number, never a path.
- **Accepted visibility:** other note apps (Obsidian and the like) list the pads as notes. That is
  accepted: they are the user's text, worth syncing and backing up as notes are, and the cost is
  five small files in a folder whose name says what it is.
- **Hidden in DocDock:** `_scratchpad` at the root, ignoring case, is never listed, searched (in the
  active space or across spaces), offered as a folder or move target, archived, backfilled, created
  as a folder or reached by any note command; the watcher reports its changes as
  `scratchpad-changed`, never `notes-changed`. A folder of that name below the root is ordinary.
  Unused-attachment scanning does read the pads, so an image only a pad references stays.
- **Created only to write:** as before (0009), the folder appears only when a pad gets content or a
  draft moves in, and only after the primary folder's marker check.
- **Migration:** whenever the Scratchpad opens the primary folder (checked by its marker), each
  `.docdock/scratchpad*.md` moves to `_scratchpad/scratchpad_0<n>.md` without replacing. If that
  file already exists, as when another computer moved its copy and the sync delivered it, the one in
  `_scratchpad/` is the pad and the old file stays in `.docdock/` untouched, for the user to recover by
  hand; nothing is merged or deleted. Each run moves what is left, so an interrupted one finishes on
  the next read; a move that fails is an error, so the UI never shows an empty pad in place of a draft
  not yet moved. A space that becomes primary migrates on its first read.
- **What stays in `.docdock/`:** reconstructible state, and the folder's trash: deleted items stay
  out of sight, and deleting `.docdock/` is the same as emptying the trash.

**Consequences:** deleting `.docdock/` no longer touches drafts. A user folder already named
`_scratchpad` at the root disappears from DocDock's list; its files stay on disk. An older DocDock on
another computer still reads and writes `.docdock/scratchpad*.md`: what it writes there after the move
is not shown by an updated DocDock, which keeps the pad in `_scratchpad/`, as the rule above says.
