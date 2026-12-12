# Architecture

How the system works: modules, how they connect and the invariants that span them. Details of each
module are in its code comments, visible behavior in `docs/DESIGN.md` and why costly choices were made
in `decisions/`.

## Structure

```text
src/                     UI (Svelte 5 + Vite)
  App.svelte             Screen composition, no business rules
  lib/ipc.ts             Only entry point that calls Rust
  lib/i18n.ts            Interface text in English and pt-BR, and error codes to text
  lib/clipboard.ts       Copy and cut kept out of clipboard history and cloud clipboard
  lib/panel-tabs.ts      Pure tab cycle and top-bar mouse-wheel switching rules
  lib/text-transforms.ts Pure text transforms, chaining and contextual suggestions
  lib/theme.svelte.ts    Theme setting applied as the root color scheme
  lib/features/<name>/   Components, state and tests: notes, tasks, scratchpad, clipboard, web, tab (edge tab),
                         preferences, image-preview, floating, tweak-panel (development builds only)
  lib/plugins/           Plugin contract v0 (manifests, messages) and the host of sandboxed frames
  sandbox/               Plugin frame code (Mermaid), built from `/sandbox/*.html` and never run in the UI
  lib/ui/                Generic visual components
  lib/styles/tokens.css  Colors, spacing and typography
src-tauri/src/           Backend (Rust)
  lib.rs                 Only assembles the app and registers modules
  clipboard.rs           Windows Clipboard History (`Win+V`) mirror service, without persistent state
  main_window.rs         Creates app windows (`main`, the image preview, floating windows) hardened alike
  preview.rs             Side image preview: pure placement beside the panel and its commands
  floats.rs              Pure floating-window rules: `floating.json`, fitting to monitors, Alt reveal
  floating.rs            Floating windows: registry, worker, commands and lifecycle
  panel.rs               Pure panel state machine
  handle.rs              Pure edge handle rules: where it sits, when it shows, which stretch opens
  motion.rs              Slide duration and easing; tunable live in development builds
  dock.rs                Thread connecting cursor, state machine and windows
  tray.rs                Tray: icon, screen side, exit and Windows startup
  shortcut.rs            Global panel shortcut
  web.rs                 Web page window, with untrusted content
  plugins.rs             `docdock-plugin` scheme: sandboxed plugin frames, their policy and checks
  blocking.rs            Content blocking in the page window: filter lists, engine and hiding scripts
  permissions.rs         Site permission requests of the page window: rules, remembered choices, waiting
  reader.rs              Reader view: the page's article as Markdown
  screenshot.rs          Pure page capture rules: full-page clip, size limits, image validation
  paste_source.rs        Pure rule naming a note made from a paste after the window it came from
  notes.rs               Notes folder, settings, listing, reading, atomic saving, renaming, moving,
                         deleting with undo, leftovers, local images and `_pinned.md` reads and writes
  pinned.rs              Pure line rules for `_pinned.md`
  attachments.rs         Pure reference matching for attachment images
  trash.rs               The notes folder's own 30-day trash for deletes without a Recycle Bin
  i18n.rs                Interface language, from the Windows display language
  error.rs               Errors sent to the UI as codes
  updates.rs             Update check, download and the exit gate shared with Quit
  watch.rs               Tells the UI when notes or the primary space's Scratchpad change, or a folder leaves/returns
  spelling.rs            Editor spell checking on its own thread, across the user's languages
  dev.rs                 Tweak window backend, development builds only
  commands/              Tauri commands: thin delegating layer
  platform/              Operating-system-specific code
```

```mermaid
flowchart LR
  F["features/*"] --> IPC["lib/ipc.ts"]
  IPC -- "invoke / events" --> C["commands/"]
  C --> D["pure rules"]
  C --> P["platform/ (Win32)"]
  D --> V[(".md notes folder")]
```

## Shared rules

- **Commands** are accepted from the `main` window and, each from its own disjoint list, from
  secondary app windows such as the image preview (`by_window` in `lib.rs`,
  [0014](decisions/0014-app-windows.md)). Events always name their window with `emit_to`;
  secondary windows have no capability and hear Rust only through an IPC channel they hand over.
  Errors are `{ code, ...fields }` (`error.rs`) and `i18n.ts` turns each code into text; `detail` carries the operating system's message. Commands that touch the notes folder run off
  the main thread, since an offline share can take seconds to answer.
- **Settings** live in `settings.json` in the app configuration directory and hold only preferences
  and the spaces' folder paths, names and ids, never note content or names ([0009](decisions/0009-note-privacy.md)). One
  locked writer loads, changes and saves them atomically; a missing or invalid field falls back to
  its default without invalidating the others. State that changes at runtime (site exceptions and
  permissions) is published to memory only after a successful save, and handlers read only memory.
- **Note text** (`note_text.rs`, `fonts.ts`): the settings keep font family names and a size step,
  never CSS; the page builds each stack, escaping the name. Rust caches the choice for the windows'
  updates: the panel gets a `note-text` event, post-its their channel update, the preview its next
  update. Each window sets `--note-font-sans`, `--note-font-mono` and `--note-zoom` on its root,
  which the `.note-text` scope (`content.css`) applies to note bodies and the editor's host. The
  colored text palette ([0021](decisions/0021-colored-text.md)) travels with it, validated in Rust
  as names and `#rrggbb` values; `color-sheet.ts` turns it into class rules in one constructed
  stylesheet that the document and each editor's shadow root adopt, since the CSP forbids style
  attributes. Obsidian hex colors get a rule each, added as notes show them. The base16 schemes
  for each theme ([0022](decisions/0022-base16-themes.md)) travel with it too, kept whole and
  validated in Rust; `themes/theme.ts` maps one onto the `--color-*` and `--palette-*` tokens,
  moving text colors until they read (`color.ts`), and sets them on the root before the palette is
  rebuilt. The catalog (`base16-schemes.json`, rebuilt by `scripts/base16.mjs`) loads with
  Preferences only; imported schemes are a separate setting with their own commands.
- **Language:** Rust reads the Windows display language once at startup (any Portuguese gives pt-BR,
  everything else English); the tray uses it and the UI receives it before mounting.
- **Theme:** `system`, `light` or `dark`, read before mounting and applied as the root `color-scheme`,
  which tokens and the editor's shadow root inherit. Native windows receive it too, and Tauri forwards
  Windows theme changes to WebView2, including pages' `prefers-color-scheme`. A window's forced theme
  does not reach its page's `light-dark()`, so Rust caches the choice and sends it in post-its' and
  the preview's updates, whose pages set `color-scheme` as the panel does.

## Panel

`panel.rs` is a pure state machine; `dock.rs` drives it on one thread that polls the cursor every
50 ms, receives UI requests and animates, so opening, closing and animating never compete.
Coordinates are physical pixels with per-monitor DPI awareness (PMv2).

```text
Hidden → Arming (cursor at edge, waiting) → Open → Pinned
Open → Summoned (a click gives the panel or its page focus, or the shortcut)
Hidden → Summoned (by shortcut) → Dismissed (cursor still at edge) → Hidden
```

- **Windows:** `main` holds the UI; the web page is its own window (`web.rs`), owned by the panel
  ([0003](decisions/0003-panel-and-web-pages.md)). Both exist at their final size, parked beyond the
  screen edge, and slide together in one `DeferWindowPos` transaction, frame by frame after
  `DwmFlush`, along the curves in `motion.rs`; the WebView is never resized. The parked position lies
  outside every screen, and the window region is clipped to the monitor's columns each frame (empty
  while parked). Layout, resolution, DPI or taskbar changes, read at each poll, move the windows
  without animation.
- **Trigger and edge handle:** pure rules in `handle.rs` decide the outermost monitor on the chosen
  side, the activation stretch, the reveal area, the rush and where the cursor counts as inside the
  panel (including taskbars and app bars in its columns, until they are used). The handle is the
  panel's tab, drawn by the panel's own WebView (`features/tab/EdgeTab.svelte`): `main` is
  transparent and wider than the panel by the tab's depth, and `SetWindowRgn` shapes it to the panel
  plus the tab's outline so clicks beside the tab reach the windows below. Rust gives the UI the tab's
  size (`panel_tab_shape` and the `panel-tab-shape` event), so the geometry has one source. Because
  the viewport reaches beyond the panel, the UI places dialogs, menus and tooltips within the
  panel's columns (`ui/place.ts`). While parked the window is click-through
  (`WS_EX_LAYERED | WS_EX_TRANSPARENT`); only the open, resting tab takes clicks, sent as `panel_tab`.
- **Focus:** the window has `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW` and opens by cursor without
  activation. A UI `pointerdown` requests activation, so the panel becomes summoned at the next poll;
  then focus governs, not the cursor, and the panel closes when focus moves to another app or the UI
  asks (`panel_close`). A focused page counts as panel focus; null focus, common during system
  transitions, is ignored. Pinned, neither cursor nor focus closes it. Each poll remembers the last
  foreground app outside the panel, which gets focus back on close.
- **Hidden panel:** the window is disabled, because when the foreground app closed, Windows activated
  the off-screen panel despite `WS_EX_NOACTIVATE`. After the slide out, `dock.rs` ends the session
  (Undo copies, shortcut recording, trash purge) and emits `panel-hidden`.
- **Esc:** in `main` the UI owns it, one layer at a time, and only the last layer asks Rust to close.
  Rust reads the key only for a focused page, which has no channel to Rust.
- **System menu:** `platform::suppress_key_menu` swallows `WM_SYSCOMMAND(SC_KEYMENU)` on `main`, and
  `platform/edge.rs` disables WebView2's `Alt`-release accelerator in `Owner::Ui`, so `Alt` and
  `Alt+Arrow` preview navigation never trigger the Windows window menu while keeping `Alt+F4`.
- **Focus band:** Rust emits `panel-focus` when the panel window or its page gains or loses the
  foreground; DOM focus events cannot see the page window.
- **Shortcut** (`shortcut.rs`): registered by Rust as virtual keys, so the UI's physical key is
  mapped to the layout's key first (`platform/keyboard.rs`). Validation is a pure function. Recording
  unregisters the current combination and always ends: on losing the foreground or hiding, after 30
  seconds, or when a reloaded UI reads the state. A saved combination that fails at startup falls
  back to the default for the session. The press never closes the panel by itself: Rust emits
  `panel-search` with whether the panel was already foreground, and the UI decides between focusing
  the search bar and asking to close. The key also grants `SetForegroundWindow`; if activation still
  fails, the cursor rule applies. With the native folder picker open, the shortcut and the tab do
  nothing: the picker is modal and would re-enable the hidden window.
- **Capture exclusion** ([0009](decisions/0009-note-privacy.md)): `platform/capture.rs` sets
  `WDA_EXCLUDEFROMCAPTURE` (or `WDA_MONITOR` before Windows 10 2004) on each top-level window while it
  is still hidden, including every recreation of the page window. Best effort: failures are logged.
  Chromium-native popups (the default context menu, `<select>` lists) are separate windows it does not
  reach.
- **Memory while parked:** `platform/memory.rs` sets WebView2's memory target to low on both webviews
  while parked and back to normal when a slide starts; `dock.rs` derives the level from that state.
  Scripts keep running, so autosave and file events stay live; `TrySuspend` would pause them.
- **Side preview** ([0014](decisions/0014-app-windows.md)): one reusable `image-preview` window,
  created hidden on first use by an asynchronous command and handed to `dock.rs`, which alone shows,
  places and hides it, so it never races a slide. It serves grid images (`Kind::Image`), closed
  markdown notes (`Kind::Note`), and the opaque post-it drag ghost (`Kind::PostIt`). It is a tool window that never activates, stays
  disabled and is click-through for good, so it is not one of the panel's windows for focus, hover,
  slides or memory. The UI (`features/image-preview/trigger.ts`, pure) sends the element's CSS box
  (plus natural size for images via `image_preview_show`, or note path via `image_preview_show_note`);
  `preview.rs` turns them into physical pixels from the panel window's origin and DPI and places the
  callout beside the panel, past the edge tab (`preview::place` or `preview::place_note` up to
  `NOTE_SIZE` 360 × 400); the dock publishes where the frame's arrow points to the preview window and
  shows the window in one step under the preview's lock (`apply_placement`). For notes, `ImagePreview`
  fetches the text via `image_preview_note` (allowed only from `preview::LABEL`), clips it via pure
  `note-clip.ts` (100 lines / 12,000 chars), renders through `renderNote`, and shrinks the bubble height
  via `ResizeObserver` around `arrowY` (except `Kind::PostIt`, which renders full post-it sheet framing). When `note_preview` is `Alt`, `dock.rs` polls
  `platform::alt_held()` every 50 ms while the panel is open in Notes and emits `panel-alt` to `main`
  so `Alt+hover` (including unfocused) and `Alt+focus` work immediately. It shows only over the resting open panel in Notes without a
  dialog; hiding the panel, a placement change (monitor, side, tab, width), showing the page, a
  dialog, the shortcut, dragging, the folder going away or another folder chosen hide it, and Rust
  then tells both windows (no path on the preview's channel, `image-preview-closed` to `main`, also
  for a show still on its way, so `main` drops the shows it queued after it). Every show, hide and
  close starts a new generation: a show publishes its target only while its generation is current and
  no other folder was chosen since it validated the path, and the dock thread checks the generation
  and shows the window under the same lock, so a slow show never outlives a hide or a locked vault.
  That lock is never taken on the main thread, which showing the window waits for. What the preview
  window hears carries a separate version, which changes only with the target shown. The window
  decodes the next image before swapping and drops any image or rendered note DOM when it hides.
- **Floating windows** ([0014](decisions/0014-app-windows.md)): up to 8 `float-<n>` windows, of
  two kinds: images and post-its. `floating_open` validates the image, reserves a registry label,
  asks the dock thread where the preview would show the image (`Request::PlaceFloat`, through
  `preview::place` and `preview::image_rect`) and builds a hidden secondary window, a tool window
  prepared with `WS_EX_NOACTIVATE` and enabled (`platform::prepare_floating`). Under `SAVING` it
  checks that the folder, the image, the epoch and the window are all still there and saves the entry;
  only then does it show the window topmost with `SetWindowPos` (never Tauri's `show` or
  `set_focus`), and only if no close or folder change came meanwhile (`floating::save_and_show`).
  A close after the save removes the entry itself, and a folder change after it destroys the window
  but keeps the entry, rightly saved in the folder it opened on, so nothing is rolled back across
  folders. Floating windows stay in place when the dock slides. For the post-it edit activation
  exception, see [0014](decisions/0014-app-windows.md). Dragging and resizing go
  through Tauri's `start_dragging` and `start_resize_dragging`, from the window's own commands.
  A drag, an opacity change or a click on a revealed window with Alt held calls
  `platform::mask_alt_release`: until Alt is up, a low-level keyboard hook on its own thread
  replaces the user's Alt release, from inside the hook, with the unassigned key 0xE8 followed by
  a copy of that release, so the app in use, which saw Alt alone, does not open its menu bar.
  Tapping 0xE8 at once is not enough: Alt's autorepeat re-arms Electron's and Chromium's menus.
  The release is held back only once `SendInput` confirms its copy is in; otherwise it goes on,
  and Alt never stays down. Every floating window also suppresses `SC_KEYMENU`
  (`platform::suppress_key_menu`), as `main` does, for when it has focus.
  The window is the image plus a transparent `floats::SHADOW_PAD` gutter on every side, and keeps
  the image's aspect ratio: from the natural size on opening, from the saved size on restoring,
  and from the image itself once it loads (`float_natural`), which shrinks a window saved with
  other proportions to fit the image without moving its corner.
  A `WM_SIZING` subclass, installed on the window's thread (`platform::constrain_sizing`), lets
  `floats::constrain_sizing` decide every rectangle of a resize, the work area winning over the
  minimum size; `float_zoom` grows or shrinks a window already shown around its center within
  `floats::zoom_rect`'s bounds, never showing, raising or activating it, and with no Win32 call
  under the registry's lock; placing and restoring reshape it with
  `floats::contain`. Later windows cascade down and away from the panel, within the room beside it
  (`floats::cascade`). Zooming inside the window and panning are the page's own
  (`features/floating/zoom.ts`). `main` hears which images open windows show (`floating_list`,
  then `floating-paths`, emitted whenever a window opens, closes or goes) and marks them with a
  badge laid in each rendered image's corner (`features/floating/detach.ts`), which closes their
  windows (`floating_close_path`); paths compare as `attachments::normalize` does. Closing by
  path, from the tray ("Close all floating windows") or one window at a time all go through the
  same user close. Reading post-its reuse the same image helpers; their channel updates carry
  `floatingPaths` from that report to keep badges synchronized. Their `float_note_image` command
  derives the folder and epoch from the calling post-it, validates the image there, and uses
  the same reservation and opening path. `floats::beside_note` supplies placement beside the
  post-it's own native rectangle through the preview's sizing and the shared cascade rules.
  A post-it (`floating_open_note`, `floating_drag_start`/`floating_drag_end`, `PostIt.svelte`) opens the same way beside
  the note's card, or via pointer-capture drag (`floating_drag_start` preparing either
  `Kind::PostIt` via `preview::begin_post_it` or grabbing an open `Existing` post-it window, tracked
  on `wait_frame()` by `dock.rs::step_note_drag`, keeping the panel held open outside the edge and
  cancelling on Esc / secondary button via `panel-drag-cancel`, then spawning at `rect` and hiding
  the ghost seamlessly once `PostIt` calls `float_ready`) at `floats::NOTE_SIZE`. The title bar
  collapses via `float_set_collapsed`: Rust derives a bar-height rectangle with `collapsed_rect`
  and restores the expanded height on reopening the body, fitting it to the work area.
  The sizing hook uses `constrain_free` with the post-it minimum and locks the height while
  collapsed, so only the width can change. Persisted geometry always uses the expanded height.
  Ctrl+wheel sizes its text, saved as the entry's `textScale`. It reads its note through `float_note`
  from the folder it opened on (`notes::floating_note`) whenever Rust raises its `revision`:
  `watch.rs` hands every change it reports to the worker (`floating::notes_changed_requested`),
  which first moves the post-its of the folder it watched, live and saved by id, along the renames
  it saw there, in their order; a read that a rename or folder change overtook is dropped.
  Inline editing uses the shared `MarkdownEditor` and the `edit-state.ts` state machine.
  The panel and post-its coordinate through the Rust edit lease, and the inline editor saves
  through `float_save_note` and pastes or drops images through `float_paste_image`
  ([0014](decisions/0014-app-windows.md)).
  For "Open in panel", note links and the items of its card menu (`features/notes/NoteMenu.svelte`,
  shared with the panel's card), `float_note_action` asks the dock thread for `Request::Note`.
  "Show in File Explorer" instead uses `float_reveal`, which binds the calling post-it to its
  note and folder identity. The panel uses `notes_reveal`; both validate relative paths through
  `notes`, hold ancestors and dispatch `platform::reveal` off the UI thread with the item named
  below the folder's chosen path, not its canonical one, which the shell refuses on a WinFsp vault.
  The shell selects the item in its parent through PIDLs (`SHOpenFolderAndSelectItems`), preserving
  commas and Unicode; where its parser still refuses the file, `explorer /select` with the quoted
  path takes over.
  Other actions summon the panel as the shortcut does, except for Pin, Unpin and Copy link, and emit
  `panel-note` to `main` with the post-it's epoch. The panel drops the request when
  `floating_edit_current` detects a folder change. Card actions use the card's own handlers,
  which check again that no post-it edits the note. Note link actions carry the destination relative
  to the post-it's note and use the panel's listing and clipboard, reading or editing. Web links
  follow the preference read through `float_link_destination`: `float_open_external` opens the system
  browser, and `float_open_page` emits `panel-open-page` to `main`, which summons the panel and opens
  the page as its own links do; both refuse image windows (`floating::link_caller`), and the
  floating Scratchpad uses them too. The menu reads whether the
  note is pinned through `float_pinned`; Close stays in the post-it. Commands of one kind refuse
  windows of the other.
  Click-through is `WS_EX_LAYERED | WS_EX_TRANSPARENT`; while any window has it, one worker thread
  polls every 50 ms and, with Alt (not AltGr) over a window, clears it until Alt and any drag it
  started are released (`floats::reveal_step`). The same worker saves moves, resizes and fades
  500 ms after they pause, and once more in `exit_ready`, off the main thread, before the exit gate
  lets the app go; exit waits for that save. The registry is never locked on the main thread, since its holders change window
  styles, which waits for it: the main thread's window events and the tray's unlock only message
  the worker, and the command barrier and `note-asset` read a separate set of live labels held
  only for the lookup.
- **Floating windows and the notes folder:** each window belongs to the folder it opened on, by
  path and marker id (`notes::FolderIdentity`), and to the registry's epoch. A folder leaving
  (`watch.rs`) starts a new epoch. Rust parks editing post-its as described in
  [0014](decisions/0014-app-windows.md) and destroys the other windows without touching the file.
  When the same folder returns, the registry adopts its parked post-its into the current epoch
  and rereads their notes instead of opening duplicate windows. Choosing or trusting a folder
  first finishes the editors, then revokes the windows before changing settings
  (`floating::begin_switch`). It holds opening and restore until the switch ends, then starts
  another epoch and reopens the configured folder's windows. Work started on an
  earlier epoch never registers or shows a window, nor saves a move or a pruned entry. A close
  marks its window first and forgets its entry before destroying it; a revocation that overtakes
  it forgets the entry itself, while the folder is still configured, so a closed window never
  returns with its folder.
  `note-asset` answers a floating window only while the configured folder is still the one it
  opened on. Every read and write of `.docdock/floating.json` checks, under `SAVING`, as the
  attachment cleanup holds it, that the folder is still the identity it started on, and fails with
  `FolderChanged` against any other, including one chosen at the same path. Lock order: `SAVING`,
  then the floating registry. The file (`floats.rs`, version 1) keeps each window's id, kind
  (`image` or `note`), path, physical rectangle, opacity and a post-it's text size and optional
  `collapsed` flag (absent means expanded, with no version bump), and for a post-it showing one
  section, its fold key (`section`) and its own fold keys (`sectionFolds`, absent until the window
  first applies the section), both absent for whole notes. A section post-it's folds go there
  instead of the note's `folds.json`; opening a section of a note already floating retargets that
  window, and a heading gone makes the window forget its section (`float_forget_section`). It preserves entries of
  unknown kinds and leaves files of other versions alone. A corrupt file reads as empty. Startup
  and the folder's return reopen windows unlocked and fit them to the current monitors
  (`floats::fit_to_monitors`, or `fit_collapsed` for collapsed post-its). The restore drops
  entries for missing images and notes and keeps entries it cannot check. Closing a window
  forgets its entry; a window destroyed otherwise keeps it.
- **Floating Scratchpad** ([0023](decisions/0023-floating-scratchpad.md)): `floats::Kind::Scratchpad`,
  at most one, in the same registry (`floating::open_scratchpad`, `ScratchpadFloat.svelte` around
  the same `Scratchpad.svelte` with the window's commands, `scratchpad/api.ts`). It belongs to no
  notes folder: revocations and folder switches keep it, it is never parked, and its place and
  whether it floats are in `settings.json` (`scratchpad_window`), reopened at startup
  (`restore_scratchpad`). It is activatable from the start and always counts as editing
  (`Live::edits`): a close only raises `close_requested` until the window saved and calls
  `float_close`, and the exit, a folder choice or a primary change (`scratchpad_finish_float`)
  waits for its `float_finished`; it then takes no edit while `Update::held` lasts. Clipboard text
  still waiting keeps it from closing or answering, until added or discarded. While it is
  registered, even closing, the panel's `scratchpad_save` fails with `scratchpadFloating`; `report`
  tells `main` through `scratchpad-floating`. `float_scratchpad_*` check that the caller is the live
  Scratchpad window and run the panel's functions, which validate the pad and the primary space.
  Clipboard's text waits in Rust (`scratchpad_send`, `Update::inbox`) until the window takes it;
  promotion emits `scratchpad-promote` to `main` and waits for `scratchpad_promoted`; watch events,
  trust, a primary change and the end of a folder choice raise its `revision`.
- **Tweak window** (development builds only, `dev.rs`): a `tweak` window on the same UI page with
  event permissions only; app commands still reject it. It sends its state to the panel as
  `tweak-state`, and `dock.rs` reads the live tuning, or the constants in release builds, once per
  poll. Release builds contain neither the module, the commands nor the frontend code. Its UI is in
  "Tweak window" in `docs/DESIGN.md`.
- **Limit:** the panel works over windowed and borderless full-screen apps, not exclusive-mode games.

## Tray, startup and updates

`tray.rs` and Preferences share the screen side and Windows startup operations, and each emits an event
so the other follows. Startup is the `DocDock` value in the current user's `Run` key
(`platform/autostart.rs`), quoted, never duplicated in `settings.json`; changing it clears Task
Manager's earlier choice, and at startup an entry naming a missing or unquoted executable is pointed at
the running one. The tray glyph follows the taskbar's theme and DPI (`platform/taskbar.rs`). A second
instance exits.

`updates.rs` checks at production startup, every six hours and on Windows resume; development builds
disable updates. Triggers share one check or download, and Rust verifies the download and keeps it in
memory. Each published state also updates the tray item's label and enabled state. Its action checks
again unless a download is ready, when it requests a restart; a failed install keeps the verified
download and offers the restart again, never a fresh download. Quit and update share a
native exit gate. An event asks the UI to freeze input and finish
the panel note and Scratchpad edits through their save guards, then finish post-it edits through
the Rust handshake. Exit requires a successful acknowledgement
([0008](decisions/0008-distribution.md)).
Windows NSIS relaunches after installing.

To cut a release, align package, Cargo and Tauri versions and `Cargo.lock`, commit, push through normal
review, then manually run Release on main; the workflow rejects mismatched versions or a stale
`Cargo.lock` before signing. Before publishing, put brief release notes at the top of the draft, above
the workflow's stability notice: user-visible changes since the previous release in English, a few
bullets under New, Improved and Fixed (omit empty headings), without internal names, stage numbers or
commit lists. Inspect the draft's assets and publish it as a regular latest release; never publish an
older draft as latest after a newer one. Local release builds also need
`TAURI_SIGNING_PRIVATE_KEY` (file path or contents) and the matching password variable. `pnpm icons`
rebuilds the bundle icons and tray glyphs from `src-tauri/icons/source/`.

## Notes

### Folder and its availability

`notes.rs` lists `.md` files recursively, skipping hidden folders, symlinks and junctions. A subfolder
that cannot be read is skipped and reported (`skipped`); the UI keeps what it knew from it
(`features/notes/listing.ts`) instead of treating it as deleted. Rust sends raw text to the UI, which
has no filesystem permission.

A locked vault, an unplugged drive or an offline share takes the folder away, and creating it again
would write plaintext under a vault's mount point ([0009](decisions/0009-note-privacy.md)). So:

- `notes_folder` reports `available`, `unavailable` or `missing` (pure `availability`): available only
  if it lists, missing only when its parent lists without it.
- The folder carries an identity marker, `.docdock/folder-id`, and `settings.json` records the id
  expected. Choosing a folder is the trusted moment that adopts or creates it; a folder whose marker
  is absent or different is `unrecognized`, never written to or marked automatically, until the user
  confirms it (`notes_trust`). Settings from before markers adopt an existing one. Pure rule:
  `identity`.
- Every command starts from `root`, which opens the folder, checks the marker and holds the handle
  until the command ends, so the folder cannot be renamed or deleted meanwhile. No write path creates
  the folder or its parents.
- Accepted gaps, outside 0009's threats: writes still go by path, so a forced unmount between the
  check and a write, or a junction redirected after the check, can affect one write. Handle-relative
  writes would close them at a cost not justified today.
- Reading a note for the editor or a post-it, or an image for `note-asset`, resolves it below where
  the folder's handle really is (`Root::real`) and reads only if the file opened really is there
  (`read_resolved`), so a junction swapped in meanwhile, anywhere on the way, is refused. The search
  index's bulk reads go by path.
- `watch::monitor` checks the state every 2 s and emits `notes-changed` and `scratchpad-changed` on a
  change. On leaving, the UI (`folderAction` in `features/notes/folder-state.ts`) forgets every note's
  text, name and tag, and Scratchpad forgets clean text as well; Rust forgets what it keeps for Undo and
  closes the image preview and revokes the floating windows as described in
  [0014](decisions/0014-app-windows.md). Editors keep unsaved text in memory until saved on return
  or discarded.

### Spaces

Named notes folders ([0017](decisions/0017-named-spaces.md)). `settings.json` keeps `spaces` (`id`,
`name`, `folder`, `folder_id`, optional `vault_file`), `active_space_id` and `primary_space_id`.
`Settings::normalize` turns single-folder settings into one space with the fixed id `default`, so
every read agrees before a save records it, and points an active or primary id that names no space
at the first or the active space.

- Everything in "Folder and its availability" is about the active space: `root` opens it, and the
  listing, the index, the watch, `note-asset`, new notes (Promote to note included) and floating
  windows are its own. Preferences, Clipboard, Browser, theme, side, width and shortcuts stay global.
- Switching (`spaces_switch`) is a folder choice (`notes::switch_folder`): the UI leaves editors and
  finishes post-it edits, Rust revokes floating windows (`floating::begin_switch`), changes
  `active_space_id` under `SAVING`, counts the choice, forgets the Undo state and other memory of
  the folder before as when it leaves, resets the watch and preview, and reopens the target's
  windows on a new epoch.
- A switch drains first: Notes runs every async action that writes files or what is shown from an
  answer through `work` (`features/notes/drain.ts`). `changeFolder` and trust make the list inert,
  so nothing new starts, cancel a drag still held, wait for everything running, continuations
  included, then leave the editor and call Rust. The new folder's list then starts at once: the
  switch waits for neither its reading nor its indexing, the spaces are read again whatever Rust
  answered, a read's failure counts only while it is the latest, and the index of the folder before
  never holds up the new one's (`FolderIndex.reset`). A slow action delays the switch. The Scratchpad's trust runs the same way (`exclusive`). No space switch before the
  folder shown was first read, and a folder read answered before a later choice is dropped. Deletes
  also drop their answer once the folder left (`sameFolder`), which no drain covers.
- **Kept spaces:** a switch keeps what the space left showed in memory (`SpaceCache` in
  `features/notes/space-cache.ts`): its search index, listing, folders, collapsed groups, pinned
  items and their texts, bound to its space id and the marker id `notes_folder` checked
  (`ActiveFolder.folderId`). Taken right before the settings change, the index is a copy
  (`FolderIndex.snapshot`), so a sync still running, which may read the folder after, never lands
  in it. Switching back restores it only for an available folder with the same marker id, then
  rereads the listing, pinned items and texts, and syncs the index, which rereads only notes whose
  modified time changed; any other answer drops it. Inactive spaces are not watched, so a note
  changed or deleted meanwhile shows stale until that reread. The UI names what it keeps
  (`spaces_cached`); `watch::monitor` looks at each such folder at every poll, on a loop of its
  own so a hung look at the active folder never delays it, each on its own thread
  (`watch::poll_cached`, with the checks `open_chosen` makes), and emits `space-cache-gone` once it is unavailable, missing or has
  another marker, or when its look is still running at the next poll, as for an offline share; a
  choice, a trust or a removal drops at once those the settings no longer record with that marker
  (`watch::prune_cached`). The total is capped (`KEPT_LIMIT`, in characters) and the least recently
  left space goes first. Nothing is kept on disk; the first open of each space after startup reads
  it whole.
- Every change of the active folder or the marker accepted for it (choosing, switching, trusting)
  is a choice: it takes `ISSUED` for writing, then `SAVING`, decides under them with the space id
  the user confirmed (`FolderChanged` if it is no longer that one), and counts in `CHOSEN`.
  Trusting the primary space while another is active, and a primary change, take `ISSUED` for
  writing but are not counted: the active folder's work stays valid, and the Scratchpad's trust
  checks under the locks that its space is still the primary one. As a backstop for anything not drained, every panel command that writes in the active
  folder carries the count read with the folder shown (`Folder.choices`); `notes::issued` refuses it
  once another choice came and holds `ISSUED` for reading through the command. Reads are not bound:
  the UI drops their late answers by `generation`. Link rewrites carry their folder token, captures
  their marker id, post-its their folder identity and epoch, and the Scratchpad its folder path.
- `watch::monitor` applies a leave or return only under `issued` with the count read before it
  looked, so a choice in between is never undone; trusting restarts the watch. `notes-changed`
  carries the count its watcher started under: the UI drops a notice older than the folder it shows
  (`staleNotice`), and the floating worker follows its renames only under `issued` with that count. A late listing restarts the watch only if no choice came since. The shell's
  Recycle Bin answer is remembered only if no choice came while it was asked, and a delete only
  reads it, asked before (`warm_bin`), never under `ISSUED`.
- The Scratchpad lives in the primary space (`scratchpad_root`), opened and checked by its marker
  as `root` does and never created; each read first moves any draft an earlier version left in
  `.docdock/` (`migrate_scratchpad`, [0024](decisions/0024-scratchpad-folder.md)). While another
  space is active, `watch::scratchpad` watches the primary's folder but reports only Scratchpad
  changes (`scratchpad_change`), and `watch::monitor` polls its availability; both emit
  `scratchpad-changed`. The UI reads `scratchpad_folder` rather than `notes_folder`, trusts with
  `scratchpad_trust` and unlocks the primary's vault file. `scratchpad_open` answers the folder it
  read with the text, and every save names that folder: a save refused once the primary is elsewhere.
  The editor takes edits only once the latest load completed, and a load never clears unsaved
  text: it saves it first to the folder it was read from, or keeps it with its notice.
- A primary change sets `primary_space_id` and moves the space first in the order: each folder
  keeps its own `_scratchpad/`, none moved or overwritten. The UI saves the current Scratchpad
  first and asks when either space may hold any of them (`spaces_has_scratchpad`, null when it cannot tell,
  which the question names as unavailable).
- Removing a space only forgets it; the active and primary spaces are refused (`spaceInUse`), as is
  adding a folder that is already a space, or a copy carrying another space's marker id
  (`spaceExists`).
- Cross-space search is stateless: `notes_search_other_spaces` (off the main thread) opens each
  space but the active one with `open_chosen`, lists it as `list` does and reads each note with
  `read_resolved` (a note it cannot read, such as one over `MAX_NOTE_BYTES`, answers its name only);
  a space that is unavailable, missing or unrecognized is only named in `skipped`, never read or
  created. Nothing is kept once it answers. The UI matches the texts with the active search's
  rules (`matchOtherSpaces` in `features/notes/other-spaces.ts`, through `syncIndex` and `search`),
  keeps only `spaceId`, `spaceName`, `path`, `title`, `snippet` and `modified`, and drops them when
  the query or the folder changes or the panel hides. A space that is no longer available once all
  are read is answered as skipped. Inactive spaces are not watched, so a vault that locks while the
  panel stays open with the same query keeps its matches on screen until one of those happens: an
  accepted gap, as they were read while it was open. Opening a match goes through `switchSpace` and
  opens the note only once its space is active and available.
- Known limits, accepted when closing M24: each fails safe, losing no content and showing no locked
  space's text. A Notes reload superseded by a switch and retried can still answer after a newer
  one and show the folder unavailable until the next availability notice. A move waits only for
  reads below the folders it touches, so moving a folder that holds another space's folder, while
  a cross-space search reads that space, can be refused by Windows and is reported as a failed
  move. A Scratchpad read of the previous primary that hangs keeps the new primary's read queued
  behind it, leaving the Scratchpad read-only until the hung read ends.

### Writing without losing content

`notes_backfill_dates(path?, prefix?, dryRun?)` explicitly fills missing frontmatter dates from
filesystem creation/modification times (creation falls back to modification). `notes::backfill`
validates the trusted root and note paths, preserves BOM, existing line endings and unrelated YAML,
and preserves every existing `created` and `updated`/`modified`/`lastmod` value, including invalid
scalars and block YAML. Invalid values count as conflicted only when neither missing date can be
added. The internal `_pinned.md` file is excluded. Both timestamp editors share date and edit
fixtures, insert missing keys immediately after the opening delimiter and use the first line ending.
It runs off the main thread and writes under `SAVING` through the normal byte-version-checked atomic
replacement, without
recreating disappeared notes. The edit registry stays locked during each write so panel and post-it
leases are skipped without a race. It returns `{ updated, skipped, conflicted }`; only active edit
leases count as skipped, and complete notes count in no fields. A dry run counts notes needing dates in `updated`, including active editors,
without changing files. The IPC helpers are `notesBackfillDates` and `notesMissingDates`. The search
index retains a `missingDates` flag for the card action, true only when a closed (or absent) block
lacks a `created` or modification key, as the backfill decides, so the card never offers a write
that can only conflict; folder and Preferences
actions use a fresh dry-run count before confirmation, then display the write report.

- **Versions:** `notes_open` returns the raw text and a version (a hash of the bytes, valid in one
  run). `notes_save` writes only if the file still has the base version and answers `conflict`
  otherwise; saves are serialized and the check is confirmed against the version actually replaced.
  An empty base expects absence. Text goes to disk exactly as received.
- **Atomic writes:** temporary and backup files sit beside the target with a non-`.md` extension, and a
  write never deletes a file it did not create. A note goes through `ReplaceFileW`; if the backup is
  not our base version, an external write slipped in and is put back. Settings and derived state use a
  synced temporary file and rename.
- **New files** go through `move_new`, which never replaces an existing file. Parent folders are held
  against rename and checked for links while writing.
- **Leftovers:** a save interrupted between its renames leaves a `.docdock-bak`. Opening a folder lists
  them and offers to restore each under a free name; nothing is overwritten or deleted.
- **Autosave** (`features/notes/autosave.ts`): the panel note, Scratchpad and post-it editors each
  allow one save in flight and queue the latest edit. A conflict stops saving and keeps the text.
  A guarded leave flushes pending changes and refuses on conflict or error. For post-its it
  covers closing and lease transfers as well as folder choices, Quit and updating.
- **Editorial dates** ([0015](decisions/0015-frontmatter-timestamps.md)): the search index exposes
  effective creation and modification times for ordering, groups and cards, keeping filesystem mtime
  separately for cache invalidation. The `date:` filter alone also accepts the event `date` field.
  `frontmatter-dates.ts` edits timestamps without serializing unrelated YAML. `DateSession` compares
  against the session's initial text and stamps at most once on guarded leave, after byte-checked
  autosaves succeed. A same-text watcher reload preserves the session; external replacements and
  discard reset it. Panel and post-it editors share this rule, including exit-gate flushes; blur
  autosaves never stamp. New notes seed absent dates when `record_frontmatter_dates` is enabled
  (default true); only valid single-line modification dates are updated, even when disabled. Invalid
  values remain untouched; leave-edit may add `updated` only if that name is absent. Missing creation
  dates use filesystem creation time, falling back to modification time, supplied with `OpenNote`
  for both editors. A floating edit receives the preference in its lease grant, without extending
  its IPC permissions. A blur flush cannot complete a later guarded leave.
- **Scratchpad** (`features/scratchpad/Scratchpad.svelte`): five fixed pads inside the primary
  space's folder, `_scratchpad/scratchpad_01.md`…`scratchpad_05.md`
  ([0024](decisions/0024-scratchpad-folder.md)).
  `SCRATCHPAD_DIR` at the root is left out by name wherever hidden folders are: `walk` (listing,
  folders, leftovers, so search and cross-space search), `internal_path` (every note command),
  `create_folder_in` and `shown_change`; the attachment scan (`scan_notes`) reads the pads.
  `scratchpad_open` and `scratchpad_save` validate the
  numeric pad index (1–5) in Rust; no draft filename comes from the UI (see "Spaces"). All share `ReplaceFileW` conflict
  handling, vault protection (`0009`: missing files create nothing until non-empty content is
  written) and the exit gate. `watch.rs` emits `scratchpad-changed` without triggering a note
  relist, while external edits reload a clean Scratchpad as `Updated from disk`.
  `scratchpad_contents` returns five content flags with the folder identity, using the same protected
  reads; whitespace-only and missing files count as empty, while unreadable files count as content.
  Indicator refreshes are best-effort and never block the current pad's load or reload. The selected
  pad's dot follows live text.
  Switching locks editing and flushes the old autosave before opening the next pad; a failed flush
  retains the old text and undo history. Each autosave captures its pad, folder and base, and each
  pad's CodeMirror state (including history and selection) is cached in memory with its saved disk
  version. Returning restores that state only if the folder and disk version still match, with fresh
  view callbacks and compartments; otherwise it opens from disk. Folder changes and restarts clear
  the cache. Watcher events during a load or folder switch defer one reload until unlocked. The last
  selected index is a per-user `settings.json` preference (`selected_scratchpad`, via `scratchpad_selected` / `scratchpad_select`), defaulting to
  1 if absent or invalid; InPrivate WebView storage would not survive restarts.
- **External changes:** `watch.rs` groups `notify` events into one `notes-changed` with the renames it
  could pair. The UI follows renames, then rereads the listing, `_pinned.md` and the notes it shows;
  only a clean editor takes new text. Reads started before a folder change or rename are dropped.

### Rename, move and delete

- **Rename and move** share one move (`relocate`) under the save lock with a version check; a taken
  name answers `renameConflict`, and pinned items and collapsed state follow. The editor holds saves
  while a move runs, so none reaches the old path. A move rewrites the note's relative links for its
  new folder (`movedLinks` in `features/notes/links.ts`), as an edit in the editor or a versioned save
  that never recreates the note.
- **Links in other notes** ([0018](decisions/0018-inbound-link-rewrites.md)) follow every rename,
  move, archive, unarchive and folder move once it succeeded, without holding it up
  (`rewriteInbound` in `Notes.svelte`). Before the move, once no rewrite runs (`inboundToken`), the UI
  takes `notes_folder_token` (choices counted and marker id, read under `SAVING`, which `choose`
  holds from the settings change to the count); every later step refuses with `folderChanged` once
  the folder is not the one it names. `notes_referrers` (`notes/referrers.rs`) preselects the notes
  that mention the moved file's or folder's name and counts the notes and subfolders it could not
  examine; `inboundChanges` (`features/notes/inbound.ts`) keeps those whose links `inboundLinks`
  changes, leaving the notes the move itself took to `movedLinks`; `notes_rewrite_links` takes
  `SAVING` per note, checks the token and the edit lease (`floating::with_unedited`) again under it,
  and writes a versioned save that never recreates the note and is `written` only if it replaced the
  version read (`replace_note` with `exact`); a note already holding the new text is `same`, neither
  counted nor undone; a `failed` one carries the save's error, which the UI shows as a save's, with
  the leftovers refreshed. Scans, writes and their Undo run one at a time in move order
  (`queueInbound`), and moves wait for it, after a rename under way and after leaving an editor that
  may name an untitled note, so a later scan sees an earlier move's writes. A rename reads its note
  from the editor only after that wait, and a title that could not be applied stays in the field. The
  notice's time starts once the counts show. The move's notice counts the
  notes updated, skipped and not checked (a rename, which has none, reports them in the list notice)
  and holds each rewrite, the text before and after, for Undo; nothing is read or written once the
  folder changed.
- **Undo of a move**, of a note or a folder, as of an archive, lives in the UI's notice until the panel
  hides (`removed.moved`, `undoMove` in `Notes.svelte`), and a move that ends after the panel hid or
  the folder changed shows none: the same move back (`relocateNote`, `relocateFolder`) to the path
  left, or a free name there, so pinned items, collapsed state and floating windows follow as for any
  move. The folders above that path are created again if removed since, as Unarchive does (`undo`
  of `relocate_file` and `move_folder_in`).
  The notice also holds each link rewrite the move made, the text before and after with the note's
  path and folder before; `revertedLinks` puts the text from before back, pointed from the free name
  if Undo took one, while the note still holds what the move wrote, and otherwise recomputes its
  links, keeping a later edit. Links in other notes go back the same way once the move back ended
  (`revertedInbound`), pointed at the free name if Undo took one, read with `notes_link_texts` and
  written with `notes_rewrite_links`, both with the move's folder token; Undo first waits for the move's own rewrites and ends only once its
  reverts are written. A change made since is never overwritten, and a note skipped, edited or
  changed is reported. The texts are dropped with the notice, and with
  every note's when the folder goes away.
- **The item moved is the item checked:** a move opens the note or folder once
  (`platform::open_to_move`, with delete access and without sharing deletion, so no other process can
  rename, replace or delete it meanwhile), checks it through that handle (a note's version is read
  from it) and renames it through the same handle (`platform::rename_open`, never replacing). It
  answers that item's file identity, volume and file index, which a rename keeps, read from the
  handle under the save lock, and Rust remembers it for the panel session (`MOVED`, cleared by
  `forget_deleted`). Undo passes it back and Rust checks it on the item it holds for the rename:
  another that took the path since is refused (`movedSince`), whatever its content. A save replaces
  the note's file (`ReplaceFileW`), which gives it another index, so each save of the app's own
  (`replace_note`) carries the identity over from the file replaced (the backup) to the one written,
  and Undo still finds the note; a note another app replaced since is refused, one it wrote in place
  is taken. Known limit: the carry-over reads the temporary and backup identities by path, so another
  process swapping the app's own temporary or backup file inside one save could pass as the note.
  A move that ends after the panel session it began in remembers nothing (`remember_moved` checks
  the session under the trash lock). `MOVED` is a leaf: nothing is taken while it is held. An open
  never waits (a sharing violation fails at once and is retried), so the lock order stays `SAVING`,
  the floating registry, then `READING`.
- **The rename itself** (`rename_held`) waits for the app's own reads below the notes folder
  (`READING`, one lock per folder read, keyed by its real path and taken around listing and reading
  notes and images; a move waits only for reads of the folders holding what it moves, in path order,
  so a read hung in another space never holds it): Windows refuses to rename a folder
  while any handle is open below it (`ERROR_ACCESS_DENIED`, on NTFS as on a vault mounted by WinFsp),
  and a save sets off such reads, the listing and texts reread on its change event and the images of
  the card it leaves, which would overlap a move started right after leaving the editor. Another
  process opening the file just saved, such as a scanner, is waited for about 1.5 s (`patiently`),
  for the open as for the rename; a taken name never is.
- **Folder move** (`notes/folder_move.rs`): one directory rename under the save lock into an existing
  folder, never over a taken name (the UI then tries " 2" and so on), into itself or below, into or
  out of `_archived` (source and target parent must not be short-name aliases), or while any editor
  holds a note inside: the move runs holding the editors' registry (`floating::with_folder_unedited`),
  so no edit lease starts meanwhile, and answers `folderEditing`. A note or folder deleted in this
  panel session, to the Recycle Bin or the folder's own trash (`InTrash`, until `forget_deleted` or
  its restore), keeps the path its Undo needs: inside the folder it refuses the move
  (`folderUndoPending`), and where the folder would go it takes another name. The UI refuses as long as
  its notice offers that Undo, since a notice from the trash outlives the panel session. Pinned items, collapsed card and group keys follow; so do
  post-its and floating images inside, through the floating worker, whose rename pairs may name a
  folder. The panel leaves an editor on a note inside first and refuses while a post-it edits one. Each moved note's relative links are
  rewritten with `movedLinks` given the moved folder, so links between notes inside keep reaching
  each other; links in other notes to anything inside follow as for a note. Its Undo is a folder move
  back.
- **Archive** ([0016](decisions/0016-archived-notes.md)): `notes/archive.rs` moves a note into
  `_archived/` (root name compared ignoring case) keeping its folders, and back, with the file part
  of `relocate` (`relocate_file`), which creates the missing folders above the target under the save
  lock once the base version matched; Rust refuses any other folder. The UI picks the path
  (`features/notes/archive.ts`) and rewrites links, its own and other notes', as for a move. Archiving removes the note's pinned
  items and remembers the list's change until the panel hides (`forget_deleted`, checked under its
  lock so a late archive keeps no record); unarchiving it, as Undo does, puts them back with `repin`
  under the name it took. Undo of an unarchive is a plain move back, so its pinned items follow. The
  UI closes the note's post-it.
- **Delete** goes to the Recycle Bin (`platform/recycle.rs`), whose copy is read back and kept in
  memory for Undo until the panel hides; meanwhile the path is reserved, so a late save cannot
  recreate it. Where the bin would delete for good (a vault, a network share, a full bin), the item
  goes to the folder's own trash (`trash.rs`), inside the notes folder, kept 30 days, restorable from
  Preferences; the shell's decision for each item is final (bin missing, item over its limit or bin set
  to delete at once). Folders go the same way, with Undo only from the trash. Pinned items are removed
  and Undo restores them. Whether the shell can address the folder at all is asked once per folder
  (`remembered_reach`), warmed with the trash purge: a vault mounted by WinFsp takes about 2 s to
  refuse, and its items go straight to the trash. Only a refusal of the path itself is remembered,
  until another folder is chosen; any other failure tries the bin as before.
- **A note's images** follow it after the panel hides: those in `attachments/` folders that it
  references and no other note does, live or in the trash, by the
  [unused attachments](#unused-attachments) reference rule.
  The delete moves only the note and records their paths as pending (`Pending`), with the folder's
  marker id and the panel session, never their bytes, so an Undo needs nothing for them; it drops the
  record. A hide ends the session (`forget_deleted`); the UI then leaves the editor the guarded way
  and, once that save succeeded, calls `notes_send_pending`, so a note that just gained a link to a
  file is on disk first. The request names the session its hide ended, so a late one never takes a
  later session's images. Only records of ended sessions go, and only if the folder is still the one
  recorded, by path and, under the save lock, by marker id and no folder chosen since. Each is checked again under that lock,
  ignoring only the deleted note's own trash entry, and the images still unused go into that entry
  under `.images` ([0013](decisions/0013-trash-entries-with-images.md)), so restoring the note brings
  them back, or, where the note went to the bin or the entry is confirmed gone, as "Send to bin" sends
  them. Any doubt or error keeps an image in place, only logged, where "Unused attachments" lists it; so
  does a folder going away or chosen anew, a failed save, or the app closing first.
  Accepted gaps: the record holds paths, not file identities, so an image another app replaces under
  the same name before the panel hides goes in its place (to the bin or the entry, recoverable); and a
  sync client holding an entry's folders or adding a conflicted copy of its note can leave images in
  an entry that keeps its old date or does not restore from Preferences.
- **Restoring an entry with images** returns each to its own path, never under a free name its note's
  link would miss nor through a link (`place_image`), each on its own. One whose name is taken, that
  cannot move or has an unsupported extension stays in the entry and never holds back the note or
  the other images. The entry then holds only images, lists and restores as an
  item, and is renamed as made now (`trash::renew`), so its 30 days start again; the answer says so
  (`imagesLeftInTrash`, with their count) while the note is back.
- **The save lock** (`SAVING`) also covers emptying and purging the trash, so an entry never goes while
  a restore or a session's end moves something in or out of it. `DELETED`, the memory for Undo, is
  only ever locked after it.

### Unused attachments

The cleanup considers supported [local embeds](#rendering-and-editing) under folders named
`attachments` at any depth, ignoring case and skipping hidden folders, symlinks and junctions.
Only images, including SVG, follow a note on deletion and restoration. PDF, CSV, audio and video
are eligible for manual cleanup from Preferences.
An attachment is in use if a Markdown or HTML link resolves to it relative to the note, or the
note contains its filename as a substring.
Matching ignores case and recognizes percent encoding. Notes in the folder's trash use their
original paths, including notes inside deleted folders. An image a path in `.docdock/floating.json`
names is in use too, whatever the file's version, so deleting a note never sends away the image a
floating window shows: both paths compare once resolved (either separator, `.` and `..`, empty
parts, case) and as the file the saved path reaches. The scan reads Markdown text in Rust and keeps
it in memory only. A scan that cannot read a note or folder stops. Before moving a selected attachment,
Rust scans again under the save lock and skips files now in use. Archived notes are ordinary notes
here. Accepted gap: a reference through a
Windows 8.3 short name (`MAPA~1.PNG`) is not recognized; DocDock never writes one.

### Pinned items

Decision in [0005](decisions/0005-pinned-items.md). `pinned.rs` is pure text in, text out, and keeps
every non-item byte and line terminator. `notes.rs` reads and writes the file with the notes' atomic
replacement: pin and unpin retry on a concurrent change, while reordering requires the displayed
version and fails with `pinnedChanged` otherwise. Collapsed state and the restore copy live in
`.docdock/` inside the notes folder; older AppData copies migrate once the folder is available and
recognized.

### Search and list

`features/notes/search.ts` keeps an in-memory index in the UI, synced from `notes_list` modification
times and `notes_texts`; it tracks `hasGallery` using `markdown.ts`'s `hasImageGallery`, and nothing
about tags or text is persisted. `query.ts` parses free text, `#tag`, `date:`, `is:link` and
`has:gallery` tokens (rules in "Search filters" in `docs/DESIGN.md`), and `is:archived`: `search`
answers notes in `_archived/` apart (`archived`), so they never count as an exact title, and only
that token puts them in `hits`. `features/notes/list.ts` is
the pure
model of cards, sections and keyboard actions; `Notes.svelte` runs the effects. `grouping.ts` splits
folder breadcrumbs and defines segment-boundary ancestry. `list.ts` filters collapsed groups, counts
hidden unpinned notes across descendants, and keeps an active editor mounted. Folder and date labels
are navigation keys; section jumps include collapsed groups. `notes.rs` atomically stores the set of
collapse keys in `.docdock/collapsed-groups.json`, beside pinned `collapsed.json`, under a dedicated
mutex and the trusted root guard (0009). Folder deletion drops descendant keys; a folder move and
watcher folder rename pairs remap them, including empty folders. `.docdock/folds.json` atomically
stores each note's folded heading keys under its relative path, with the same folder guards. The
entries follow note and folder renames and moves and are dropped on deletion. Global settings hold no
folder names. The edited card keeps a fixed key, so pinning, a `_pinned.md` change or a rename moves it
instead of rebuilding the editor.
`tauri.conf.json` disables native file-drop interception so HTML drag and drop works.

### Rendering and editing

Both views use one parser ([0007](decisions/0007-one-markdown-parser.md)). Reading turns the syntax tree
into an allowlisted model of DOM nodes, never HTML. `MarkdownEditor.svelte` holds the decoupled
CodeMirror 6 editor core in an open shadow root (reused by `Editor.svelte` with frontmatter and local
image paths, and `Scratchpad.svelte` without them), because its styles must load as adopted or linked
sheets under the CSP. It tracks raw text apart from CodeMirror's offsets so mixed line endings survive
edits, reloads, undo and redo; no Markdown is serialized. Code fences load local Lezer grammars on
demand (`code-colors.ts`) for both views.

`notes/sections.ts` derives folding and navigation ranges from the shared parser's top-level
headings and thematic breaks. Ranges index the original note string, including mixed line endings.
Fold keys encode the heading titles along the section path and the occurrence of that path.
`folds.ts` holds the pure fold rules (toggle, Alt, accordion, reveal, jump); `reading-folds.ts`
marks rendered blocks hidden and adds the chevrons, and `editor-folds.ts` maps the same sections onto
CodeMirror's fold state, so the editor's own rules unfold a range the cursor enters. The panel keeps
fold keys per window in `fold-store.ts` over `notes_folds`, bound to the folder choice (`issued`):
a switch empties the cache and refuses older reads and writes, and nothing is written for a note
before its stored set was read. A post-it reaches only its own note's through `float_folds` and
`float_set_folds`, which confirm under `SAVING` that the window still shows the note it named.
Keys whose heading is gone are dropped when a view loads them; an edit that moves an editor fold
off its heading puts it back on that section. The editor's fold shortcut matches the typed
character, not CodeMirror's US key names, so it works on layouts such as ABNT2.

The Markdown extensions recognize highlights, fold markers on callouts and dollar-delimited TeX.
Reading loads Temml on demand and builds detached MathML with trust disabled. The reader accepts
only allowlisted MathML elements and strips attributes outside the presentation allowlist. The note
stylesheet supplies display math layout within the existing CSP. A failed formula shows its source.
The editor keeps TeX source visible and decorates highlights and callout titles.

Reading task checkboxes are enabled in the expanded panel card and in post-its. The parser's
normalized marker offset maps back to the raw note, including mixed line endings. The panel
rewrites the note with the displayed version. A post-it sends the marker byte offset and displayed
version. Rust checks that they address its registered note and uses the existing floating save
path. Both reload on conflict. Post-it task controls can take keyboard focus on request while the
note stays in reading mode, as does a post-it's text selected by dragging, for Ctrl+C, which the
post-it copies itself; `float_focus_task` also moves keyboard focus into the page, since
activating the window alone may leave it outside. A double
click in either reading view hands the editor an `EditStart` (`notes/reading-position.ts`), which
the shared `MarkdownEditor` applies only to the same text.

**Local embeds** use Markdown image syntax and resolve relative to the note. PNG, JPEG, GIF, WebP
and SVG are images in both views. In reading, MP3, M4A, Ogg audio, WAV, MP4 and WebM use native
players. `notes/assets.rs` serves at most 1 MiB of playback data per `note-asset` response. A GET
without a range returns the whole file within that limit, or the first chunk with `206` and
`Content-Range`. CSV previews come from a bounded IPC read with UTF-8 BOM support, RFC 4180 quoting
and at most 256 KiB, 100 rows and 20 columns. PDF cards call the validated PDF command only when
activated. Windows opens the associated app with its default verb. The shell path excludes namespace
suffixes and can use the configured drive path if the canonical UNC path cannot be parsed by the
shell. The drive path's directories stay held through dispatch and it must resolve to the same PDF.
Non-image embeds in the side preview show their labels. The editing view keeps their Markdown
source visible.

**Code-fence renderers** ([0019](decisions/0019-plugins.md)): the model marks a fence whose language
a built-in manifest lists (`lib/plugins/contract.ts`; only `mermaid`) when its source is within
Mermaid's limit. Only the expanded panel card and post-its pass `fences` to `renderNote`; there
`lib/plugins/host.ts` wraps the code blocks of the note's first 20 fences (`MAX_FRAMES`; later ones
stay code) with an iframe (`sandbox="allow-scripts"`, no referrer, no tab stop, no pointer input)
from `http://docdock-plugin.localhost/sandbox/<entry>`. On load the host posts the source; the frame
answers sizes, which replace the code block, or an error (or a height above `MAX_HEIGHT`, 4096 px),
which removes the frame and keeps the block. The block waits hidden for the first answer and shows
after 1.5 s without one; `replaceReading` gives a redrawn note's frames the heights the previous
ones had, in order, so a redraw neither flashes code nor jumps. The host finds a frame by its window
in a `WeakMap`, filled on load: nothing global holds a frame, its code block or its source once it
leaves the note ([0009](decisions/0009-note-privacy.md)). Compact cards, the side preview and the
reader keep code. The frame (`src/sandbox/mermaid.ts`) imports Mermaid lazily and draws with
`securityLevel: "strict"` and the app's tokens resolved in its own document, its text size
included, so a drawing's natural width matches the note's text; it never draws wider than that, and
`frame.css` strips Mermaid's shadows. It redraws on a theme change and reports its height on
resize. Vite builds it as a second page (`vite.config.js`); the UI's own page never loads it.

**Note links** carry their relative Markdown destination as data on an inert reading anchor.
`notePath` in `features/notes/links.ts` resolves it inside the notes folder and ignores its fragment.
The panel matches the result against the current listing, ignoring case, and expands that card
through the editor's save guard. In editors, `editorLinkAt` (`features/notes/editor-links.ts`) finds
the same links in the syntax tree; `link-actions.ts` maps a gesture to the preferred or the other
destination and accepts only `http`, `https` and `mailto` URLs (`systemLink`), which Rust checks
again before opening. CodeMirror's `[[` completion in the panel uses the listing and
indexed titles to insert a relative Markdown link with percent-encoded path segments.

**Spelling** uses the Windows Spell Checking API (`spelling.rs`), not WebView2's checker, which drops
its marks whenever CodeMirror redraws a line and checks only WebView2's languages. The UI sends single
words, never note text, and a word is misspelled only when every language flags it.

**Pasted images** and image files dropped in the editor are taken by `MarkdownEditor` itself, the
same on every surface, which only says where they go (`images`: the panel's `notes_paste_image`, a
post-it's `float_paste_image`; the Scratchpad, with no note beside it, takes none). They arrive as a
raw IPC body. Rust checks the
signature and size. Paste and page capture share the attachment writer, which names the image after
the note's file stem as a short plain slug (lowercase, accents folded, words joined by hyphens, cut at
one within 30 characters) and takes the first free name for that extension (`my-note.png`,
`my-note-2.png`, …) in `attachments/` beside the note. `move_new` prevents overwrites, and the relative Markdown link percent-encodes the
file name. Zeros after a JPEG's or PNG's end, which Edge pads dragged images with, are dropped. After
one failed IPC request Tauri sends every later one as JSON until the page reloads, so the image
commands also take bytes as a JSON array of numbers. Drops from other apps (`features/notes/drop.ts`)
are read during the drop event; appending reads the note once, before attaching images, and saves
with that version: a note changed, moved or replaced meanwhile is left alone with `dropChanged`, and
images already attached are left to the unused-attachment cleanup. **Copy and cut** in `main` go through
`lib/clipboard.ts` and `platform/clipboard.rs`, which mark the text to stay out of clipboard history
and cloud clipboard. **Clipboard History (`Win+V`)** (`clipboard.rs` + `platform/clipboard.rs` +
`features/clipboard/Clipboard.svelte`) runs on a dedicated STA thread with a message-only window
(`HWND_MESSAGE`), pumping Windows messages while awaiting WinRT `Clipboard` async calls (because
`IAsyncOperation::join()` deadlocks on live OLE clipboard reads in an unpumped STA), debounce-emitting
`clipboard-changed` from `AddClipboardFormatListener` and `Clipboard::HistoryChanged` without
requiring focus or persisting history to disk. Transformed copies write through `write_private_text`
so `Win+V` stays clean.

### Tasks

`features/tasks/tasks.ts` is the pure Obsidian Tasks model: parsing task lines in both formats
([0020](decisions/0020-task-format.md)), completing and reopening (with the next occurrence of a
recurring task), editing a line's fields, grouping, sorting and quick-add tokens. `suggestions.ts`
is the catalog of field values shared by the Tasks field and the editor's auto-suggest
(`editor-completion.ts`, a CodeMirror source on task lines); `labels.ts` turns fields and dates into
interface text and reads dates typed in `TaskDialog.svelte`. The format, grouping and order are
`settings.json` preferences (`tasks_preferences`). The panel's note editor provides the
`taskDetails` facet, so only it offers the "Task details" slash command; the dialog's changes
replace the cursor's line only while it still reads as it did.
`source.ts` gathers tasks from `Notes.taskSources()`, which reads the search index (no extra disk
reads; reactive through `indexVersion`). Before a write it finds a task again only while the note
still holds the text the task was listed from, at the same position among its tasks and on the same
line, so a note changed meanwhile, even with an identical task elsewhere, is never written. Writes
go through `Notes` (`toggleListedTask`, `appendTask`) under its drain (`work`) and folder-choice
count: the note is read now with `notesOpen` and rewritten only over that version with
`notes_rewrite_unedited`, which checks and holds the edit lease under `SAVING` through the write
(`floating::with_unedited`), so neither the panel nor a post-it can start editing in between. `Tasks.md` is created with
`notesSave` and an empty base, which never replaces a file; one made meanwhile is then rewritten.
The index follows through the folder's watch; until then the tab shows the toggle it asked for.

### Note content on disk

`main` runs InPrivate (`incognito(true)`); the page window keeps a normal profile under
`%LOCALAPPDATA%/com.jeffono.docdock/EBWebView`. Note text reaches the UI through IPC and becomes DOM
nodes, `note-asset` answers with `no-store`, and release builds use no `localStorage`, IndexedDB,
service workers or Cache Storage (only the development tweak window keeps presets in `localStorage`).
These are source-level guarantees: GPU caches, crash dumps and paging are the runtime's, and the app
never deletes the shared profile, which would erase website sessions.

## Untrusted content

Decisions in [0004](decisions/0004-untrusted-content.md) (CSP, `main` navigation, `note-asset` and
capabilities), [0003](decisions/0003-panel-and-web-pages.md) (the page window) and
[0019](decisions/0019-plugins.md) (plugin frames).

- **Local embeds:** Rust checks extensions on both sides of resolution. Only `main` and live post-its
  from the active folder can read CSV or dispatch PDF through IPC, or request playback media through
  `note-asset`. The image windows use the image-only part of the protocol. CSV and PDF have no
  protocol response.

- **Plugin frames** (`plugins.rs`): the `docdock-plugin` scheme answers only `main` and live
  post-its (`main_window::renders_plugins`), GET only. In production it serves `/sandbox/*.html` and
  `/assets/*.js|css` that exist in the embedded build (the resolver would fall back to `index.html`);
  in `tauri dev` it fetches from Vite only the frame's routes (`plugins::dev_route`: the frame
  documents and code, the Vite client and prebundled dependencies, plain queries), following no
  redirect. Every answer, refusals included, carries
  `Content-Security-Policy: sandbox allow-scripts; default-src 'none'`, scripts and styles only from
  its own origin, `frame-ancestors` the UI origin, and `Access-Control-Allow-Origin: null` for the
  opaque document's module scripts. HTML answers get a `docdock-host` meta naming the UI origin,
  the only one the frame accepts messages from and posts to (`location.ancestorOrigins` reads
  `null` under the frame's `no-referrer` policy in runtimes that follow the standard). The opaque origin is what keeps the frame off the IPC: Tauri
  counts a registered scheme's origin as local, so a frame holding it would pass `by_window` as
  `main`, while `Origin: null` fails to parse. A subframe's requests carry its WebView's label, so
  `note-asset` also refuses requests with `Origin: null` or a plugin referrer
  (`plugins::from_frame`); the frame's policy and `main`'s `frame-src` already keep it out. App
  windows install `platform/guard.rs` with `plugins::frame_allowed`: subframes navigate only within
  the plugin origin and no frame launches an external scheme. WebView2 runs initialization scripts
  in subframes too, so the frozen prototype applies only when `window === window.top`.
- **Page window IPC (as of Tauri 2.12.5):** Tauri injects its scripts into every WebView and frame, so
  pages see `window.ipc` and `__TAURI_INTERNALS__.invoke`, but every call fails: no capability names
  the `web` window, so the ACL rejects plugin and core commands and remote-origin app commands, and
  `by_window` rejects local-origin ones (the dev UI or `note-asset` loaded in the page). Never grant
  the `web` window a capability. Plugins must not add init scripts that change web APIs:
  `tauri-plugin-dialog` replaced the page's `alert` and `confirm`, so native dialogs use `rfd`, and
  opener's link script is disabled.
- **Navigation guard:** `on_navigation` sees only the main frame, so `platform/guard.rs` cancels iframe
  navigations to app origins and every external scheme launch. The page window is created blank and
  navigates only after the guard, observers, content blocking, permission handler and mobile identity
  are installed; one lock covers the open, and a window whose setup failed is never navigated.
- **Reading from the page:** Rust evaluates fixed scripts in an isolated world through WebView2's
  DevTools protocol (`platform/browser.rs`), never `ExecuteScript`, addressing the context by its
  `uniqueId` so a read never lands in another document. Reads take turns, run only between
  navigations, are dropped if the page's revision changed, and the response is bounded and checked as
  untrusted. The page selection, the reader view ([0011](decisions/0011-reader-view.md)) and cosmetic
  filtering use this path.
- **Edge features** (`platform/edge.rs`): accelerator keys and context menu items outside an allowlist
  are filtered natively in both windows, because Edge's dialogs either cannot close in the panel or
  take focus from it. Ctrl+Tab and Ctrl+Shift+Tab on the page emit `panel-toggle-mode` (`1` / `-1`) to `main`.

## Browser

- **Browser mode:** a shown page replaces the note list; hiding it disables its window but keeps its
  document and history. `platform/browser.rs` observes the page and emits `web-state` (URL, title,
  history) and `web-visible` to `main`; the page sends nothing.
- **Address bar:** `suggestions.ts` holds the pure intent and selection rules. Rust queries the
  provider's suggestions without cookies, referer or redirects, bounded and as text
  ([0006](decisions/0006-search-suggestions.md)), and builds result URLs from the chosen provider or a
  custom `%s` template. Visited addresses go to `address-history.json` in the app configuration
  directory. Suggestions and bars over the page cut a region out of the page window (`web_overlay`)
  instead of moving it.
- **Mobile identity:** before its first navigation the page gets an Android user agent and matching
  Client Hints through `Emulation.setUserAgentOverride`, keeping the installed engine versions; `main`
  keeps its own.
- **Content blocking** ([0010](decisions/0010-content-blocking.md)): a `blocking` thread loads the
  cached engine or rebuilds it from the cached lists, and refreshes lists in the background.
  `platform/blocker.rs` filters every request of the page window with `WebResourceRequested`, never
  the document the user opened. Cosmetic hiding registers a document-start script per main-frame
  navigation and follows up with isolated-world passes after commit. The page profile uses WebView2's
  balanced tracking prevention. Site exceptions (`blocking::site_key`, eTLD+1) live in settings.
- **Site permissions** ([0012](decisions/0012-site-permissions.md)): `platform/permission.rs` answers
  every request of the page window and resets what the profile saved before the first navigation;
  `permissions::decide` is the pure rule. Waiting requests are tied to their document and an on-screen
  epoch that changes on every show and hide; while one waits, the panel stays open as for a dialog.
- **Page captures:** native items in the page's context menu emit `web-capture` to `main` only, with
  the revision the menu opened on; the page cannot trigger it. The engine renders the image
  (`Page.captureScreenshot`), not the screen, one capture at a time, failing if the page navigates;
  `screenshot.rs` bounds the size. `notes_create_with_image` refuses if the folder changed since the
  capture started, writes the image then the note, never overwrites and never deletes.
