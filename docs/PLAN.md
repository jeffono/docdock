# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

- Stage 1 (a section in a post-it) is on branch `section-postit`, detailed below.

## Next

Long notes, then appearance, in this order.

1. **A section in a post-it** (standard, M): open one section as a floating window, scrolled to it
   with the section expanded and the others folded, the rail reaching the rest. The section is kept
   in the floating window's saved state; a renamed or deleted heading falls back to the whole note
   with a quiet notice. Editing edits the whole note, scrolled to the section.
2. **Fonts and text size in Preferences** (standard, S): text and code font (curated stacks, then
   installed families, reusing the Tweak window's font picker) and text size, overriding the
   `--font-*` tokens; "Restore default".
3. **Colored text** (advanced, M; decision record first, it is a data format): `[text]{.name}`
   (Pandoc/Quarto bracketed span) in the shared parser, reading view and editor marks; names map to
   a palette in Preferences (name, light and dark values, contrast warning, add/edit/remove), whose
   defaults are the eight base16 hues (red, orange, yellow, green, cyan, blue, purple, brown). An
   unknown name renders as plain text. For Obsidian, also read exactly `<span style="color:#hex">`
   and `<mark style="background:#hex">` (what its color plugins write; never general HTML, content
   is untrusted), with an option to write that form instead. A slash command applies a color.
4. **base16 themes** (standard, M): import base16 schemes and pick a light and a dark one, mapped
   onto the color tokens (base00 bg, base01 surface, base02 selected, base03 muted, base05 fg,
   base08–0F accent, danger, warning, success and code colors), recoloring the default palette of
   stage 3 by hue; user-added colors keep their values. "Restore default" returns to the identity.
   Importing VS Code themes (code colors first) only if still missing afterwards (M–L).
5. **Reorder sections** (standard, S–M): press and hold a rail line (~300 ms) until it lifts, then
   drag; no modifier, since Alt+drag moves post-its. Alt+Shift+↑/↓ with the caret in a heading moves
   its section. Each move is one undoable edit.

### Stage 1 detail: a section in a post-it

- **Opening:** in the expanded card's reading view, a heading's context menu (right click, Shift+F10,
  Menu) has "Open section as floating window"; dragging a heading out of the panel opens it at the
  drop point, as dragging a card does, the ghost showing the section. A note keeps one post-it: one
  already open shows the section instead, moved there when dragged.
- **Showing:** the post-it opens with the section unfolded and scrolled to its heading, every other
  section folded; the rail reaches the rest. The title bar names the note and the section. Its folds
  are its own, kept with the window, apart from the note's shared `folds.json`; a whole-note post-it
  keeps using that store.
- **State:** `floating.json` entries gain an optional `section` (the fold key) and their own fold
  keys, absent for whole notes, so older builds read the same file. A renamed or deleted heading
  falls back to the whole note with a quiet notice, and the entry forgets the section.
- **Editing** edits the whole note, scrolled to the section; leaving editing returns to the section.
- **Tests:** entry round trip and fallback in Rust; section opening rules in TypeScript. Manual
  script for the menu, the drag, reuse of an open post-it and the fallback; screenshots for
  approval. Cross-provider review before the `floating.json` change lands.
- **Docs:** `DESIGN.md` (floating notes), `ARCHITECTURE.md` (floating state).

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
