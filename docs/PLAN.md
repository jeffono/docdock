# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

- Stage 1 (colored text) is on branch `colored-text`, detailed below.

## Next

Appearance, then reordering sections, in this order.

1. **Colored text** (advanced, M; decision record first, it is a data format): `[text]{.name}`
   (Pandoc/Quarto bracketed span) in the shared parser, reading view and editor marks; names map to
   a palette in Preferences (name, light and dark values, contrast warning, add/edit/remove), whose
   defaults are the eight base16 hues (red, orange, yellow, green, cyan, blue, purple, brown). An
   unknown name renders as plain text. For Obsidian, also read exactly `<span style="color:#hex">`
   and `<mark style="background:#hex">` (what its color plugins write; never general HTML, content
   is untrusted), with an option to write that form instead. A slash command applies a color.
2. **base16 themes** (standard, M): import base16 schemes and pick a light and a dark one, mapped
   onto the color tokens (base00 bg, base01 surface, base02 selected, base03 muted, base05 fg,
   base08–0F accent, danger, warning, success and code colors), recoloring the default palette of
   stage 1 by hue; user-added colors keep their values. "Restore default" returns to the identity.
   Importing VS Code themes (code colors first) only if still missing afterwards (M–L).
3. **Reorder sections** (standard, S–M): press and hold a rail line (~300 ms) until it lifts, then
   drag; no modifier, since Alt+drag moves post-its. Alt+Shift+↑/↓ with the caret in a heading moves
   its section. Each move is one undoable edit.

### Stage 1 detail: colored text

- **Format:** [0021](decisions/0021-colored-text.md): `[text]{.name}` for text color,
  `[text]{.bg-name}` for background, both in one span; Obsidian's exact `<span style="color:#hex">`
  and `<mark style="background:#hex">` are read too, and written instead when chosen.
- **Palette** (Preferences, Appearance): name, light and dark value, a contrast warning against the
  page in each theme, add, edit and remove; "Restore default" returns the eight base16 hues. A
  checkbox writes colors as HTML for Obsidian. It travels with note text's font and size.
- **Showing:** the reading view and the editor color the text, or tint the background with the
  color at a low share; the editor hides `[` and `]{…}` away from the cursor, as it does for links.
  Rules come from a stylesheet built from the palette (the CSP forbids style attributes).
- **Applying:** a color button in the selection's formatting bar and a "/color" command open the
  palette (text and background, and "Remove color"); with no selection it colors the word at the
  cursor. Each application is one undoable edit.
- **Tests:** parsing (nesting, escapes, links inside, invalid attributes, HTML forms), applying and
  removing, palette validation in Rust. Screenshots for approval.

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
