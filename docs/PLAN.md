# Plan

Each stage shows its model level (see `AGENTS.md`) and cost: S (up to a day), M (days), L (one to two
weeks), XL (several weeks, high risk). Detail a stage before starting it. Completed stages are in the
git history (`git log --merges`) and releases in the tags.

## Next

No stage planned: choose the next one from "Later" or a new request.

## Later

Reassess later, without a stage:

- Inline calculator (advanced, M for the first step; references: Soulver, Calca, Obsidian Numerals):
  results drawn beside the expression in the editor, reading view and post-its, never written to the
  file, with "Copy result" and "Insert as text". Explicit triggers to avoid false positives (dates,
  versions, phone numbers): a line ending in `=` in any note, and a `calc` fence (variables, line
  references, totals; +M) through the fence renderers of [0019](decisions/0019-plugins.md). The
  Scratchpad may evaluate every complete expression. Results show as a muted chip, expanded only
  when long. Engine: `fend-core` (MIT, Rust, units, arbitrary precision) behind a Rust command with
  a timeout; Numbat (MIT/Apache) if units matter most. math.js needs a sandbox (parser CVEs in 2026);
  libqalculate is GPL; SoulverCore is Apple-only. Start with a half-day spike of the engines against
  real pt-BR lines: decimal commas (`1.234,56`) are the main cost. Currency rates need the network,
  so a Rust-mediated allowlisted fetch and a privacy decision ([0009](decisions/0009-note-privacy.md));
  natural language at Soulver's level is out of scope.
- Notes tucked at the screen edge (advanced, M; references: Stickene, KotoNotes, JetBrains tool
  window stripes, Vivaldi web panels): a post-it state beside `collapsed` that turns it into a tab
  next to the edge handle and shows only that note, at the post-it's size, when summoned. It fills
  the gap between pinned items (need the whole panel) and collapsed post-its (take screen space),
  reusing the post-it window, edit lease and floats registry. Risks: each tab's activation stretch
  versus maximized windows' scroll bars, room for 3–5 tabs, behavior when the panel opens or is
  pinned, multi-monitor, DPI and non-activating focus, and the limit of 8 floating windows. Open
  product questions: tabs always visible or only near the cursor, hover or click, and how a tab is
  labeled. A cheaper test of the need first: global shortcuts (not Ctrl+Alt+digits, which the editor takes) opening the first pinned
  notes as post-its (standard, S).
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
