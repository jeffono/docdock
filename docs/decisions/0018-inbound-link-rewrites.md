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
  percent-decoded, contains a moved note's or folder's name ignoring case, read with `read_resolved`
  within `MAX_NOTE_BYTES`, and answers their text and version; the UI's rule decides, so the one
  Markdown parser decides. Texts not rewritten are dropped at once ([0009](0009-note-privacy.md)).
- **Writing:** each note is a versioned save against the version read (`notesRewrite`), so a change
  made since is never overwritten and never recreates a note gone meanwhile; a note open in the panel
  editor gets the change as an edit there. A note a post-it edits, a version conflict or an error
  skips that note. Nothing asks first and no preference turns it off: the notice reports "Updated
  links in N notes" and, in amber, how many were skipped, and Undo covers a mistake.
- **Undo:** the move's Undo also reverts each rewrite, with the same version checks: the text from
  before where the note still holds what the move wrote, otherwise the rule applied backwards to the
  current text, keeping later edits; a skipped note is counted again. The texts live in the notice
  and are dropped with it.

**Consequences:** a move can touch many files and sync clients see them all change; a note edited in
a post-it or changed by another app at that moment keeps its broken link, and the notice says so.
Links written in raw HTML or wikilinks are not followed. A scan reads the whole folder on each move,
bounded by the preselection and the per-note size limit.
