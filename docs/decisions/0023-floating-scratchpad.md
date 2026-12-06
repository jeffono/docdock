# 0023 — The Scratchpad floats in a secondary window of its own kind

**Context:** users want the Scratchpad beside the app they write for, without the panel open. Post-its
already float notes in hardened secondary windows ([0014](0014-app-windows.md)), but they belong to
the active notes folder, save their places in its `.docdock/floating.json` and are revoked when the
folder changes. The Scratchpad belongs to the primary space whichever space is active
([0017](0017-named-spaces.md)), and its five pads are written only through `scratchpad_save`, which takes
a pad number, never a path.

**Decision:**

- **One window, its own kind:** `floats::Kind::Scratchpad`, at most one, in the same registry as
  post-its so the command barrier, labels, dragging, sizing, opacity, click-through, collapsing and
  hiding apply unchanged. It is never revoked, parked or saved by a folder change: its place is in
  `settings.json` (`scratchpad_window`), with whether it was open, and it reopens at startup.
- **Only one editor:** while it is open, the panel's `scratchpad_save` is refused and the tab shows
  that the Scratchpad floats. Bringing it back asks the window to close, which it does only once
  its pad is saved, as a post-it's close request.
- **Its own commands:** `float_scratchpad_*` reach only the live Scratchpad window that calls them
  (by its label) and run the panel's Scratchpad functions, which keep validating the pad number and
  the primary space. No path comes from the window. It gets no trust, unlock or folder choice: those
  stay in the panel. Its clipboard and external links go through commands that accept only its
  caller; links open in the browser only for `http`, `https` and `mailto`.
- **Through Rust:** Clipboard's "Send to Scratchpad" queues the text in Rust and the window takes it
  when told; Promote to note asks the panel to create and open the note and answers the window when
  that is done. Scratchpad changes on disk, a primary space change and the exit gate's finish
  request reach the window through its channel, as for post-its. It is always "editing": it takes
  focus when clicked, and exit waits for its save.

**Consequences:** the Scratchpad tab and the floating window share one component with two command
sets. The registry's folder rules learn one exception, tested with the barrier. A user who opens
the panel's tab while the window floats is sent to the window, never shown a second editor.
