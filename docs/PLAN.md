# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

## Next

- M27 — Local tasks (advanced, M): Obsidian Tasks-compatible Markdown tasks gathered in a new Tasks
  tab, since Microsoft To Do retires on 2027-06-30 with no personal-account replacement; the same
  files stay usable on Android through folder sync with Markor, Zettel Notes or Obsidian Mobile.
  Decided with the user: a `Notes | Tasks | Scratchpad | Clipboard | Browser` tab; the active space
  only, from the Notes search index, `_archived/` and `_pinned.md` excluded; Obsidian Tasks emoji
  format (`📅` due, `⏳` scheduled, `🛫` start, `➕` created, `✅` done, `🔁` recurrence, priority
  `🔺⏫🔼🔽⏬`); quick-add appends `- [ ] text` to `Tasks.md` at the space's root, creating it if
  missing.
  - Pure model, `features/tasks/` (standard): parse a task line and write it back unchanged except
    for what changed; completing adds `✅ today` and, for `🔁`, inserts the next occurrence above
    (Obsidian Tasks' default) with every date shifted as Obsidian Tasks shifts them, `when done`
    included; reopening removes `✅`; groups Overdue, Today, Upcoming, No date, sorted by date,
    priority and note; quick-add tokens (`due:`, `scheduled:`, `start:` with ISO dates, `today`,
    `tomorrow`, weekday names, `+Nd`/`+Nw`; `repeat:` with `daily`, `weekly`, `monthly`, `yearly`,
    `weekdays`, `Nd`, `Nw`, `Nm`, `Ny`) become emoji fields.
  - Tasks tab (advanced): lists open tasks from the index with their note; toggles through
    `notesOpen` + `notesRewrite` against the version read, refusing a note edited in the panel or a
    post-it and reloading on conflict; the search field filters; a click on the note name opens it
    in Notes; done tasks behind a toggle. Panel note checkboxes complete with the same rule.
  - Quick-add (advanced): "+" and Ctrl+Enter append to `Tasks.md` without overwriting external
    changes, then clear the field.
  - Docs: "Tasks" in `docs/DESIGN.md` and `docs/ARCHITECTURE.md`; screenshot for approval; manual
    verification script; review by another provider.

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
