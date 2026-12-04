# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## In progress

- Stage 1 (section folding and navigation rail) is on branch `section-folding`, awaiting screenshot
  approval and the cross-provider review.

## Next

Long notes, then appearance, in this order.

1. **Section folding and navigation rail** (advanced, M). Detailed below.
2. **A section in a post-it** (standard, M): open one section as a floating window, scrolled to it
   with the section expanded and the others folded, the rail reaching the rest. The section is kept
   in the floating window's saved state; a renamed or deleted heading falls back to the whole note
   with a quiet notice. Editing edits the whole note, scrolled to the section.
3. **Fonts and text size in Preferences** (standard, S): text and code font (curated stacks, then
   installed families, reusing the Tweak window's font picker) and text size, overriding the
   `--font-*` tokens; "Restore default".
4. **Colored text** (advanced, M; decision record first, it is a data format): `[text]{.name}`
   (Pandoc/Quarto bracketed span) in the shared parser, reading view and editor marks; names map to
   a palette in Preferences (name, light and dark values, contrast warning, add/edit/remove), whose
   defaults are the eight base16 hues (red, orange, yellow, green, cyan, blue, purple, brown). An
   unknown name renders as plain text. For Obsidian, also read exactly `<span style="color:#hex">`
   and `<mark style="background:#hex">` (what its color plugins write; never general HTML, content
   is untrusted), with an option to write that form instead. A slash command applies a color.
5. **base16 themes** (standard, M): import base16 schemes and pick a light and a dark one, mapped
   onto the color tokens (base00 bg, base01 surface, base02 selected, base03 muted, base05 fg,
   base08–0F accent, danger, warning, success and code colors), recoloring the default palette of
   stage 4 by hue; user-added colors keep their values. "Restore default" returns to the identity.
   Importing VS Code themes (code colors first) only if still missing afterwards (M–L).
6. **Reorder sections** (standard, S–M): press and hold a rail line (~300 ms) until it lifts, then
   drag; no modifier, since Alt+drag moves post-its. Alt+Shift+↑/↓ with the caret in a heading moves
   its section. Each move is one undoable edit.

### Stage 1 detail: section folding and navigation rail

- **Sections:** a heading's section runs to the next heading of the same or a higher level, or to a
  thematic break (`---`, `***`, `___`), whichever comes first; the break itself stays visible. Only
  headings start sections; content before the first heading is never folded. Built from the shared
  parser's tree (`render.ts` already sees `ATXHeadingN`, `SetextHeadingN`, `HorizontalRule`), as one
  pure function from text to section ranges, used by the reading view, the editor and the rail.
- **Reading view** (expanded card, post-it): a fold chevron in the heading's left gutter, shown on
  hover and while folded, as the note list's chevrons; a folded section shows its heading and a
  muted "…". Click toggles; Alt+click folds all other sections at that level. Find, a link to a
  heading, the double click to edit and task focus unfold whatever hides their target.
- **Editor:** the same ranges through CodeMirror's `foldService`, with the same chevron and
  commands (Ctrl+Shift+[ / ] fold and unfold at the caret; check conflicts in the shortcut list).
  Typing inside a folded range unfolds it.
- **Auto-collapse** (Preferences, off by default): opening a section folds its siblings, as an
  accordion; scrolling never folds anything.
- **State:** fold state is derived, never in the `.md`. Kept per note in the notes folder's
  `.docdock/folds.json` (atomic, like `collapsed-groups.json`; never in settings, see
  [0009](decisions/0009-note-privacy.md)), keyed by heading path and occurrence, following renames
  and moves like pinned items; keys whose heading is gone are dropped. Reading and editing share it.
- **Navigation rail:** in post-its and the editor, short horizontal lines at the right edge, one per
  heading, width by level (H1 long, H2 medium, H3+ short), the current section in `--color-fg` and
  the rest `--color-line`; hover shows the heading in a tooltip, click scrolls to it (unfolding it).
  Shown only for notes with at least three headings that overflow their view. In the expanded card
  in the panel, where the card scrolls inside the list, a sticky line with the current section's
  heading instead; clicking it opens a heading menu.
- **Tests:** section ranges (levels, Setext, breaks, code fences containing `#` or `---`,
  frontmatter), fold-key matching after edits and renames, and the store's atomic write. Manual
  script for chevrons, rail, sticky heading and auto-collapse; screenshots for approval.
- **Docs:** `DESIGN.md` (notes, post-its, editor, Preferences), `ARCHITECTURE.md` (sections module,
  fold store).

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
