# 0018 — Rewriting links in other notes when a note or folder moves

**Context:** a rename, move, archive or unarchive rewrites only the moved notes' own relative links
(`movedLinks`); since links between notes became something the app writes and follows, every move
breaks the links other notes hold to it. Fixing them means DocDock edits notes the user did not
touch, possibly many, possibly open elsewhere or changed by another app meanwhile, which content in
ordinary files ([0002](0002-content-in-files.md)) and "never lose content" make costly to get wrong.

**Decision:**

- **What is rewritten:** after a move succeeded, every relative Markdown link and image destination
  (inline and reference definitions) in another note that resolves, as `notePath` and `imagePath`
  resolve, to a moved note, or to any path below a moved folder, is pointed at the new path. Anchors,
  titles, link style and the encoding of untouched segments stay; external, absolute, `#` and
  unresolved destinations, code, frontmatter and raw HTML (shown as text, [0007](0007-one-markdown-parser.md))
  never change. Matching ignores case, as the file system does. Notes the move itself moved keep
  `movedLinks` alone.
- **Which notes:** every `.md` note in the folder, `_archived/` included, hidden folders and
  `.docdock/` excluded. Rust only preselects, off the main thread, the notes whose text, raw or
  percent-decoded, contains a moved note's or folder's name ignoring case, read with `read_resolved`,
  which never reads past `MAX_NOTE_BYTES`, and answers their text and version, how many notes and
  subfolders it could not examine, and a token of the folder scanned; the UI's rule decides, so the
  one Markdown parser decides, classifying a destination as the reader does (`notePath`,
  `imagePath`). Texts not rewritten are dropped at once ([0009](0009-note-privacy.md)).
- **Writing:** the rewrites go back to Rust in one command, which writes under the save lock only
  while the folder is still the one the token names, and each note only while no editor, the panel's
  or a post-it's, holds its edit lease: a note being edited is skipped, never changed in its editor.
  Each is a versioned save against the version read, so a change made since is never overwritten and
  a note gone meanwhile is never recreated. A note edited, changed, gone or failing is skipped.
  Rewrites and their Undo run one at a time in move order, so a later move's scan sees an earlier
  one's writes. Nothing asks first and no preference turns it off: the notice reports "Updated links
  in N notes" and, in amber, how many were skipped and how many could not be checked, and Undo covers
  a mistake.
- **Undo:** the move's Undo also reverts each rewrite, through the same command with the move's
  folder token: the text from before where the note still holds what the move wrote, otherwise the
  rule applied backwards to the current text, keeping later edits; a skipped note is counted again.
  The texts live in the notice and are dropped with it. A rename has no Undo: its notice only
  reports the counts, and renaming back points the links back, in canonical form.

**Consequences:** a move can touch many files and sync clients see them all change; a note being
edited in the panel or a post-it, or changed by another app at that moment, keeps its broken link,
and the notice says so, as it does for notes the scan could not examine. Links written in raw HTML or
wikilinks are not followed, and a destination spelled with HTML entities or backslash escapes
(`&#65;.md`) is not found by the preselection. A scan reads the whole folder on each move, bounded by
the preselection and the per-note size limit.
