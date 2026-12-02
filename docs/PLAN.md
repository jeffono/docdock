# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

## Next

- M27 — Local tasks (advanced, L): Obsidian Tasks-compatible Markdown tasks gathered in a Tasks tab,
  since Microsoft To Do retires on 2027-06-30 with no personal-account replacement; the same files
  stay usable on Android through folder sync with Markor, Zettel Notes or Obsidian Mobile. Done: the
  tab (active space, from the Notes index), emoji model with recurrence, completion from the tab and
  panel cards, quick-add to `Tasks.md`, review fixes. Second round, decided with the user after
  testing:
  - Format (standard): read both Obsidian Tasks formats, write the one chosen in Preferences
    ([0020](decisions/0020-task-format.md)).
  - Grouping (standard): "Group by" Date, Note, Folder, Tag or Priority and "Sort by" date,
    priority or position in the note, kept as preferences; collapsible groups. No manual reordering.
  - Syntax help in the field (standard): an options button with every keyword (due, scheduled,
    start, repeat, priority) and its values, suggestions while typing, and a preview of what was
    understood.
  - Syntax help in notes (advanced): editor auto-suggest on task lines, and an "Edit task" dialog
    from the tab and the editor.
  - Docs, screenshot for approval, manual script, review by another provider.

## Later

Reassess later, without a stage:

- Task sync with phone reminders (advanced, L–XL; former second half of M27): if native mobile
  reminders are still needed after local tasks, add open-standard bidirectional sync — CalDAV
  (`VTODO`) or serverless DecSync + Tasks.org (F-Droid) over Syncthing — rather than a proprietary
  cloud API, likely as a plugin ([0019](decisions/0019-plugins.md)). Post-it checkboxes still flip
  only the marker (Rust), without `✅` or recurrence.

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
