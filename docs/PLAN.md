# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

- Stage 1 (floating Scratchpad) is on branch `float-scratchpad`, detailed below: implemented and
  tested; awaiting approval of screenshots and a manual check with the real mouse.

## Next

1. **Floating Scratchpad** (advanced, L; decision record first, it is a new secondary window).

### Stage 1 detail: floating Scratchpad

- **Opening:** a "Float" action in the Scratchpad tab saves the pad and opens one floating window
  beside the panel; the tab then shows that the Scratchpad floats, with Show (focuses it) and Bring
  back (the window saves and closes, and the tab reads the pad again). Only one place edits.
- **Window:** a floating window of its own kind, like a post-it: always on top, Alt+drag, resize,
  collapse to its title bar, opacity and click-through, its place remembered in the settings (not
  in a notes folder, since the Scratchpad belongs to the primary space) and reopened at startup.
  Always editing: it takes focus when clicked.
- **Content:** the same five pads with their dots and Ctrl+PgUp / PgDn, Copy all, Clear, Promote
  to note (the panel creates and opens the note), Saving… / Saved, conflicts and "Updated from
  disk". The primary space away, locked or unrecognized shows its notice and sends to the panel.
- **Rust:** the window's own commands, each checking its caller is the live Scratchpad window, call
  the same Scratchpad functions as the panel; the panel's Scratchpad save is refused while it
  floats. Clipboard's "Send to Scratchpad", the exit gate, updates and the primary space changing
  reach it through Rust.
- **Tests:** the command barrier for the new kind, the panel's refusal while floating, folder
  changes keeping the window, the saved place. Screenshots for approval.

## Later

Reassess later, without a stage:

- Task sync with phone reminders (advanced, L–XL; former second half of M27): if native mobile
  reminders are still needed after local tasks, add open-standard bidirectional sync — CalDAV
  (`VTODO`) or serverless DecSync + Tasks.org (F-Droid) over Syncthing — rather than a proprietary
  cloud API, likely as a plugin ([0019](decisions/0019-plugins.md)). Post-it checkboxes still flip
  only the marker (Rust), without `✅` or recurrence.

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
