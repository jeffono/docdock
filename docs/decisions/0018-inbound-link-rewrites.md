# 0018 — Rewriting links in other notes when a note or folder moves

**Context:** a rename, move, archive or unarchive rewrites only the moved notes' own relative links
(`movedLinks`); since links between notes became something the app writes and follows, every move
breaks the links other notes hold to it. Fixing them means DocDock edits notes the user did not
touch, possibly many, possibly open elsewhere or changed by another app meanwhile, which content in
ordinary files ([0002](0002-content-in-files.md)) and "never lose content" make costly to get wrong.

**Decision:**

- **What is rewritten:** after a move succeeded, every relative Markdown link and image destination
  (inline and reference definitions) in another note that resolves, as the reader resolves it, to a
  moved note, or to any path below a moved folder, is pointed at the new path: a link by `notePath`,
  never when the reader opens it as a web or email address, an image by `imagePath`, a reference
  definition as an image where `imagePath` resolves it and as a link otherwise. Anchors,
  titles, link style and the encoding of untouched segments stay; external, absolute, `#` and
  unresolved destinations, code, frontmatter and raw HTML (shown as text, [0007](0007-one-markdown-parser.md))
  never change. Matching ignores case, as the file system does. Notes the move itself moved keep
  `movedLinks` alone.
- **Which notes:** every `.md` note in the folder, `_archived/` included, hidden folders and
  `.docdock/` excluded. Rust only preselects, off the main thread, the notes whose text, raw or
  percent-decoded, contains a moved note's or folder's name ignoring case, read with `read_resolved`,
  which never reads past `MAX_NOTE_BYTES`, and answers their text and version, how many notes and
  subfolders it could not examine (a note gone meanwhile does not count); the UI's rule decides, so
  the one Markdown parser decides. Texts not rewritten are dropped at once
  ([0009](0009-note-privacy.md)).
- **Which folder:** the UI takes a token of the notes folder (choices counted and marker id) before
  each move, after every earlier rewrite ended, and every later step, the scan, each write and the
  Undo's reads and writes, refuses once the folder is not the one it names, so a folder chosen
  during a move never receives its rewrites. A choice holds the save lock from the settings change
  to the count, so no check passes on a choice half made.
- **Writing:** the rewrites go back to Rust in one command, which takes the save lock for each note
  on its own and checks again under it that the folder is the one the token names and that no
  editor, the panel's or a post-it's, holds the note's edit lease: a note being edited is skipped,
  never changed in its editor. Each is a versioned save that counts as written only when it replaced
  the version read, so a change made since is never overwritten, a note gone meanwhile is never
  recreated, and a note that already held the new text is neither counted nor undone. A note edited,
  changed, gone or failing is skipped. Rewrites and their Undo run one at a time in move order, and
  a move starts only once none runs, so a later move's scan sees an earlier one's writes and a scan
  never misses a note a later move took. The notice's time starts once it shows the counts. Nothing asks first and no preference turns it off: the notice reports "Updated links
  in N notes" and, in amber, how many were skipped and how many could not be checked, and Undo covers
  a mistake.
- **Undo:** the move's Undo also reverts each rewrite, reading and writing with the move's folder
  token, under the same rules: the text from before where the note still holds what the move wrote, otherwise the
  rule applied backwards to the current text, keeping later edits; a skipped note is counted again.
  The texts live in the notice and are dropped with it. A rename has no Undo: its notice only
  reports the counts, and renaming back points the links back, in canonical form.

**Consequences:** a move can touch many files and sync clients see them all change; a note being
edited in the panel or a post-it, or changed by another app at that moment, keeps its broken link,
and the notice says so, as it does for notes the scan could not examine. Links written in raw HTML or
wikilinks are not followed, and a destination spelled with HTML entities or backslash escapes
(`&#65;.md`, or `&#35;` for a fragment's `#`) is not found by the preselection or not split as the
reader splits it. A rewrite whose save fails with another app's edit kept aside reports it as a
save does, among the leftovers to restore. A scan reads the whole folder on each move, bounded by
the preselection and the per-note size limit.
