# 0020 — Tasks read both Obsidian Tasks formats and write the chosen one

**Context:** tasks live in ordinary notes, shared with Obsidian (Tasks plugin) on the desktop and
with Markor, Zettel Notes or Obsidian Mobile on Android through folder sync. Obsidian Tasks has two
formats: emoji signifiers (`📅 2026-12-05 🔁 every week`), its default and the most widespread, and
Dataview inline fields (`[due:: 2026-12-05] [repeat:: every week]`). Users report emoji are hard to
type without tooling and clutter the text; Dataview fields are plain ASCII and readable anywhere but
longer. Obsidian Tasks reads only the one format chosen in its settings and offers no conversion;
Task Genius reads both. todo.txt-style `due:` tokens, one note per task (TaskNotes) and Logseq or
org-mode `SCHEDULED:` lines were rejected: no Markdown task app in this ecosystem reads them in
ordinary notes.

**Decision:** DocDock reads both formats on every line, each field in either form, and writes in
the format chosen in Preferences (emoji by default). A line that already holds fields keeps its own
format when DocDock changes it, so a note is never converted behind the user's back. Done dates use
`✅` in emoji and `[completion:: …]` in Dataview, as Obsidian Tasks writes them; both `[]` and `()`
brackets are read, `[]` is written. Notes are never rewritten in bulk to change format.

**Consequences:** a vault mixing formats works in DocDock but only partly in Obsidian Tasks, which
reads one format: users must choose the same format in both apps. Changing the preference affects
only fields DocDock writes from then on. The parser and the writer carry two field syntaxes, tested
as one model.
