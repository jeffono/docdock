# 0014 — Secondary app windows

**Context:** M16 shows note images in a window beside the panel (`image-preview`), and M16's
floating images and M17's post-its add more (`float-*`). They load the same UI page as `main` and
show note content, so they need its protections ([0004](0004-untrusted-content.md),
[0009](0009-note-privacy.md)), but none needs `main`'s commands: a script that reached one of them
must not reach the notes folder, the panel or the page window. Tauri's capabilities do not cover app
commands from a local origin, and `note-asset` answers every WebView unless it checks the label. In
Tauri 2.12.5, `core:event:allow-listen` lets a window subscribe to events sent to any window, such
as `main`'s `notes-changed` with note paths, and `allow-unlisten` removes other windows' listeners.

**Decision:**

- **One hardened builder** (`main_window::app_window`) for `main` and every secondary app window:
  InPrivate (`incognito`), `Object.freeze(Object.prototype)` in the top-level document, navigation
  only within the UI origin (`on_navigation(stays_in_ui)`), subframes only from the plugin origin
  and no external schemes (`platform::guard`, [0019](0019-plugins.md)), no new windows
  (`on_new_window(Deny)`), no Tauri file-drop
  handler, excluded from capture while still hidden, and Edge's keys and menu items filtered
  (`edge::filter`, `Owner::Ui`). Secondary windows (`main_window::secondary_window`) also refuse
  every external drop through WebView2 (`SetAllowExternalDrop(false)`), except post-its
  (`Drops::Editor`): like `main`, they keep WebView2's drops for images dropped into the editor,
  and their page refuses files dropped anywhere else. Navigation stays limited to the UI origin. A window whose setup fails after it was built is
  destroyed, never reused half-hardened. The theme comes from settings; Rust's theme changes reach
  every window.
- **Command barrier by label** (`by_window` in `lib.rs`): `main` reaches `main`'s command list. A
  secondary window reaches only the secondary list, and each of those commands also checks its
  caller's label. Only `image-preview` and the live `float-<n>` labels Rust registered count as
  secondary (`is_secondary_window`); any other window, `web` and `tweak` included, reaches no app
  command. Rust registers a floating window's label before building it and removes it when the
  window closes or is destroyed. Folder revocation removes labels before destroying their windows,
  with the parked-edit exception below. Labels are numbered per run and never reused, apart from the
  ids saved in `floating.json`. A `float_*` command acts only on its caller, the window named by its own
  label, never by an argument, and only while the registry holds it, so the preview reaches none of
  them and a floating window reaches no other.
- **Post-it commands:** `float_set_collapsed`, `float_begin_edit`, `float_end_edit`,
  `float_save_note`, `float_paste_image`, `float_finished` and `float_clipboard_write` apply only
  to the calling post-it. Save and image paste require an active edit; clipboard write, an active edit or a reading post-it the
  user can select text in (shown, expanded and taking clicks), for its Copy and Ctrl+C.
  `float_save_note` and `float_paste_image` accept no path: the image goes beside the registered
  note, checked as a save is.
  Under `SAVING`, Rust checks the opening folder's identity with `root_matching` and looks up the
  label's registered note path again using the granted edit lease generation. It checks the base
  version and uses `ReplaceFileW` as described in
  [Writing without losing content](../ARCHITECTURE.md#writing-without-losing-content).
  A missing note can be recreated only through an explicit "Keep mine".
- **Edit lease:** Rust grants one editor per note across the panel and post-its. A transfer first
  asks the current editor to finish. Finish requests fail closed on a save failure, a parked
  editor or a timeout.
- **Folder revocation:** editing post-its keep their labels and park with their note content
  hidden ([0009](0009-note-privacy.md)); access to the note stays bound to its opening folder
  identity. A parked window is destroyed once its edit is clean or discarded.
- **Assets:** `note-asset` answers only `main`, `image-preview` and registered live `float-<n>`
  windows (`main_window::reads_images`); any other label, `web`, `tweak` and an unregistered
  `float-*` included, gets 403. Playback media and the CSV and PDF commands are limited to
  `main` and live post-its bound to the active folder. See [0004](0004-untrusted-content.md).
- **No capability:** secondary windows get none, so the ACL refuses them every core command: no
  event listening or sending, no `core:window:*`. Rust decides their geometry, visibility and focus.
- **Updates over an IPC channel:** a secondary window hands Rust a `tauri::ipc::Channel` through its
  secondary command when it loads, and Rust sends it everything it must show through that channel,
  replacing an older one after a reload. Messages carry a version that changes only with what is
  shown, so the window keeps the latest whether it arrives as the command's answer or on the
  channel. `main` still uses events; Rust never broadcasts with `app.emit` and always names the
  window with `emit_to`.

**Consequences:**

- A new secondary window means a label rule in `main_window::is_secondary`, commands in the
  secondary list that check their label, and its own channel; `page_ipc.rs` tests the barrier and
  the ACL with the production rule.
- A secondary window cannot move, show or close itself, nor talk to `main` directly: anything it
  needs goes through a secondary command, and anything `main` needs goes through Rust.
- Channel messages up to 8 KB run directly in the window; larger ones would need Tauri's channel
  fetch command. A path is far below that.
- The image preview never takes focus or clicks: Rust shows it without activating and it stays
  disabled and click-through, so the panel's hover and focus rules ignore it.
- Floating windows take clicks with `WS_EX_NOACTIVATE` set. On the user's double-click in a
  post-it's body or click on its pencil, Rust clears that flag for the edit and requests activation.
  On leaving, Rust restores the flag and gives the foreground back if the post-it still owns it.
  The panel's focus tracking ignores the app's own windows. Dragging and resizing still run in
  Rust through the caller's commands.
- The [path-based write gap](../ARCHITECTURE.md#folder-and-its-availability) between path resolution and
  `ReplaceFileW` also applies to `float_save_note`: a junction swap in that interval can affect
  the write. An external rename can leave a pending save pointing at the old name before the
  watcher pairs the rename. If a replacement at that name has identical base bytes, it can receive
  the save. A different base version yields a conflict.
