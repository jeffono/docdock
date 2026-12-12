# Design

The first part is the identity, chosen by the user: read it for any UI work. The rest specifies visible
behavior per feature: read only the section touched. Values live in `src/lib/styles/tokens.css`; how
they are implemented is in `docs/ARCHITECTURE.md` and the code.

# Identity

A neutral, compact system utility. Only the user changes the identity.

## Principles

- **Quick reference:** the panel is narrow and opens briefly. Content first, with minimal controls.
- **Density:** more content per screen, without crowding the text.
- **Subtle:** color is a signal, not decoration.

## Color

- Neutrals for almost everything. Blue accent marks only selection, enabled state, links, focus and the
  primary action.
- Light and dark themes follow Windows by default, with a System, Light or Dark choice in Preferences.
  Every new color starts in both themes, in `light-dark`. Fixed colors outside `tokens.css` fail
  `check:fast`. A base16 scheme chosen in Preferences replaces the color tokens of its theme
  ([0022](decisions/0022-base16-themes.md)); the identity stays the default.
- Red only for errors. Amber (`--color-warning*`) only tints notices that need attention without being
  errors, such as Undo after a delete. A discreet green (`--color-success*`) only tints a notice that
  confirms an explicit action finished cleanly, such as adding missing dates. A light scrim (`--color-scrim`) dims the panel only behind a
  dialog, and a card while it is being deleted.
- Code syntax uses the GitHub Light Default and GitHub Dark Default colors: red keywords and
  operators, dark-blue strings, blue constants, properties and definitions, violet functions, orange
  types, green tags and gray comments; punctuation and other identifiers keep the foreground color.
  Same in reading and editing, without added emphasis or italics.

## Typography

- Segoe UI throughout, and Cascadia Mono only for code. Preferences may change note text's font,
  code font and size (Appearance); the rest of the app keeps these.
- Body in `--font-size-md`. Lists, fields and tables in `--font-size-sm`.
- Weights 400 and 600, no decorative italics; Markdown emphasis uses italics as content.

## Space and shape

- Spacing only from the `--space-*` scale, in 4 px increments.
- Controls use `--size-control`, bars use `--size-bar`, icons `--size-icon` and corners `--radius-sm`.
- `--color-line` lines separate areas; shadows only for a hovered floating window (see
  "Floating images") and field suggestion boxes floating over content.
- One content column for the whole panel: bars, section labels and cards start `--space-4` +
  `--space-2` from the panel's left edge (the chevron gutter) and end `--space-3` from the right edge.
  Nothing else uses its own margin.

## Components

Use `src/lib/ui/` before creating anything. Create a component only if nothing existing works.

| Component       | Use                                                                                           |
| --------------- | --------------------------------------------------------------------------------------------- |
| `Button`        | Primary action (at most one per area), neutral secondary action, or danger (deletes for good) |
| `IconButton`    | Secondary action, always labeled; toggles on and off; `quiet` for card actions                |
| `TextField`     | Single-line input; Esc leaves the field                                                       |
| `Menu`          | In-panel menu of items with optional check and shortcut                                       |
| `ConfirmDialog` | In-panel question before a costly action, focus on Cancel                                     |
| `Notice`        | Amber-tinted message with an icon and actions; `attention` for Undo, `success` for green      |
| `Icon`          | Lucide stroke, text color, width 2                                                            |

Field suggestion dropdowns use the shared classes in `src/lib/ui/suggestions.css`: an absolute
popover below its field wrapper or containing bar, above the content without moving it. Bar popovers
follow `--panel-inset-left` and `--panel-inset-right`; a dialog field uses its own content width.
The box uses `--color-line`, `--radius-sm`, a soft shadow in `--color-float-shadow` and a 96% surface
background (`--color-suggestion-bg`) with `--space-2` backdrop blur. Only the background is translucent;
text and the selected row stay opaque. Rows have `--space-2` horizontal padding, and long lists scroll
inside the box. This covers Tasks quick-add, Notes filter completion, Browser address/history and the
Move picker. The Move picker keeps its floating list inside the viewport along with its dialog.
Clipboard search filters its history without a suggestion dropdown. Web actions in the Notes results
remain a list section, as specified below; editor completions stay anchored to their caret.

Menus, dialogs and popups are drawn in the panel's WebView: no native popup takes the panel's focus.
The CSP forbids inline styles, so no component depends on a `style` attribute.

## States

- **Hover:** lighter surface.
- **Focus:** 2 px accent outline, keyboard only.
- **Selected or enabled:** `--color-selected` background with accent text.
- **Empty:** one sentence explaining what to do and the action immediately below.
- **Error:** in red, near the cause, saying what happened.

## Motion

- The panel slides in 150 ms and the edge handle in 100 ms, with a cubic ease-in-out (`motion.rs`).
  CSS transitions use `--duration`; reduced motion removes them.
- Nothing animates for decoration or delays access. The one exception that calls for attention is the
  delete notice (see "Deleting").

## Text

- English by default and pt-BR, in `src/lib/i18n.ts`; tray labels in `tray.rs`. Short and direct.
- Buttons with infinitive verbs: "Open", "Choose folder".
- No exclamation marks, technical jargon or blaming the user.
- Tooltips and accessible labels include working shortcuts, such as "Pin (Ctrl+D)".

# Behavior

## Panel and edge handle

- **Opening:** touching the screen edge beside the handle (a centered stretch of 300% of the tab
  height, clipped to the work area) opens the panel after 150 ms. A rush, reaching the edge at 500
  logical pixels per second or more, opens it at once: in real use the pause only slowed an
  intentional move, so the threshold is low on purpose. The shortcut (Ctrl+Alt+Space by default)
  opens it and goes to the search bar with its text selected.
- **Closing:** without focus (hover only), it closes when the cursor leaves; passing over the taskbar
  or an app bar in the panel's columns does not count as leaving, but clicking there does. Clicking
  the panel or using the shortcut gives it focus; it then stays until focus moves to another app, or
  Esc or the shortcut from the search bar. A pinned panel closes only by unpinning or the tab: Esc or
  the shortcut from its search bar returns focus to the previous app and it stays shown.
- **Focus band:** while the panel or its page has focus, a 2 px `--color-accent` band runs the full
  height of the inner edge, over the border, without moving anything.
- **Side and width:** right by default, or left (Preferences or tray), mirroring everything. 460
  logical pixels wide by default, at least 320 and at most half the work area; a 6-pixel grip on the
  inner edge resizes it (arrows when focused, double-click restores the default). The native page is
  clipped two logical pixels inside the panel's sides and bottom so the band stays visible.
- **Edge handle:** a tab that bulges out of the panel's inner edge, 20 logical pixels deep and 152
  tall, joined by S-curves 28 pixels tall, filled with `--color-bg` and without a line between tab and
  panel. The inner-edge line (1 px `--color-line`, or the focus band) runs around its outline. The
  user's wordmark (`src-tauri/icons/source/wordmark.svg`), 52 pixels long, reads from bottom to top,
  in `--color-fg` when pinned or focused, otherwise `--color-muted`. Closed, it slides in, vertically
  centered on the work area, while the cursor is within 400% of the tab height of it (or beside the
  activation stretch, if longer), and slides out when the cursor leaves; a rush skips it. Open, it
  slides with the panel; a click released on its shape closes the panel, even pinned. No hover state,
  tooltip or focus; dragging does nothing.

## Top bars

- **Top bar:** subtle Notes, Tasks, Scratchpad, Clipboard and Browser tabs (`Notes | Tasks | Scratchpad |
  Clipboard | Browser`; `"Scratchpad"` and `"Clipboard"` keep their English names in pt-BR), then the
  Preferences gear (Ctrl+,) and the panel pin (Ctrl+Shift+D), filled when active and 12% smaller
  than other icons. No app name or page title. Ctrl+Tab / Ctrl+Shift+Tab cycle tabs anywhere in
  the panel, including editors and the web page. When enabled in Preferences, rolling the mouse
  wheel over the top bar switches tabs even while the panel is unfocused (without taking focus).
  A continuous gesture stops at Clipboard going forward and Notes going backward. Entering
  Browser from either stop takes a new gesture after 250 ms without scrolling.
  Ctrl+1…5 selects Notes, Tasks, Scratchpad, Clipboard or Browser directly while the panel has
  focus, including in its editors; it leaves Preferences, and open dialogs keep their keys.
  Tabs keep their natural width and scroll horizontally when they do not fit, without a scrollbar.
  Small triangular arrows mark only the edges with hidden tabs and scroll on click. Dragging the
  tabs scrolls after a small movement threshold; releasing a drag does not select a tab. Switching
  tabs brings the active tab into view.
- **Second bar:** the same search field and "+" action in both modes. In Notes, with two or more
  spaces, a quiet switcher left of the field shows the active space's name (cut with an ellipsis)
  and a chevron; it opens a menu of the spaces in their order, the active one checked, each with its
  Alt+1…9 shortcut. Choosing one leaves the editor through its save guard, as choosing a folder does. Until the switch ends, the list stays as it was but takes no input, and the switch waits for what is under way (a delete, a move, a held drag is cancelled); nothing new opens meanwhile. A space visited earlier in the session shows its list, folders and pinned items at once, then updates the notes changed meanwhile; the first visit after startup lists it from disk. In Browser a quiet shield sits
  left of the address field, its icon at the bar's content edge, with compact horizontal spacing.
- **Shield:** shield means content blocking on, shield-off allowed. One click toggles the whole
  registrable site and reloads the page, without a popover. The tooltip names the site and state.
  Hidden without an HTTP(S) page, disabled while saving.

## Unified address bar

- **Clearing:** Notes search, the Browser address and Clipboard search show a quiet × at the field's
  end while nonempty. Clicking it or Ctrl+Backspace clears the whole field and keeps focus there.
  In Notes and Clipboard, Ctrl+Backspace also clears and focuses search from elsewhere in the tab,
  except in editable elements (including editors in shadow roots) or while a dialog or menu is open.
  In Browser it works only in the address field.
  General's "Esc also clears the search" is off by default. When on, Esc clears a nonempty field
  before its usual next action; an open query completion still closes first. When off, Esc goes
  straight to that action. Menus and editors keep their own Esc behavior.
- **Notes mode:** the search persists until the user replaces or deletes it; unless enabled above, Esc, creating a note,
  opening a page, hiding the panel and focus loss never clear it. Returning to the bar with Esc or the
  shortcut selects its text. Enter always activates the selected entry. URL-like text offers an
  explicit Open entry after notes, selected by default only with an http(s) prefix; otherwise
  matches, then Create, keep priority, including names such as `todo.md` and `1.5`. Other text offers
  "Search the web", which, like typing `?`, enters `?` mode with remote suggestions. Ordinary note
  searches stay local unless "Web suggestions while searching notes" is on: then engine phrases appear
  after 300 ms and at least three characters of free text, never for filters or while editing. Web
  actions follow the notes as a last "Search the web" section, with note row geometry.
- **Browser mode:** the bar shows the page URL; typing offers Open/Search, matching local addresses,
  then engine suggestions. With suggestions closed, ↓ opens the five most recent local addresses
  without asking the engine. Suggestions float below the bar in the shared suggestion box, with icons for
  search, history and Open; the page is cut out behind them without moving. Esc restores the URL and
  dismisses suggestions before the next Esc closes the panel. Untrusted suggestions appear as text.

## Note list

One list fills the panel under the search bar. Every note is the same card component; pinned and other
notes differ only in section and starting state.

- **Sections:** titles in small semibold primary text, uppercase, slight letter spacing. "Pinned"
  cards in `_pinned.md` order, then "Notes" as one-line rows. Typing filters both in place; pinned
  matches stay cards. The root `_pinned.md` is hidden from list and search, and so are notes in
  `_archived/` (see "Archiving"), except pinned ones. A "Create “…”" suggestion,
  floating under the bar with its Ctrl+↵ hint and never moving the list, appears when no visible
  title matches exactly; the first match is selected, so Enter expands it and Ctrl+Enter or ↑ reaches
  Create. Moving the selection into the list puts the suggestion away until ↑ returns to it. A
  filter query with tags never adds that list item (Enter on an empty filter creates nothing) but
  offers "Create note with #tag" as the last entry of the same dropdown, after tag, date and filter
  completions, reachable with the arrows.
- **Dates:** cards display the effective modification date, with its full local date and time on
  hover. Ordering and date groups use frontmatter dates with filesystem fallback as specified in
  [0015](decisions/0015-frontmatter-timestamps.md). Reading never changes dates. Leaving a changed
  panel or floating editor updates its existing modification key once; "Record dates in frontmatter"
  in General (on by default) also adds dates to new notes and edited notes lacking them. Autosave
  while typing does not change frontmatter.
- **States:** line (title, modified date and first tag, +N for more); preview (about eight lines,
  fading at the bottom only when clipped; the default for pinned cards); expanded (full content, no
  height limit or inner scroll, sticky header); editing. Only line versus open is remembered across
  restarts, with the notes folder. One card is expanded at a time; expanding another returns the
  previous one to preview. A Notes row expands in place and returns to a row when closed; there is no
  separate note view. Opening grows the card from its top while the entries below slide (translation
  only); a card whose end falls below scrolls into view in twice `--duration`, never pushing its top
  out. Hiding the panel or losing focus keeps the expanded card, the search and the scroll; returning
  to the search bar does not scroll the list. A card whose note is being edited in a post-it shows
  "Editing in a floating window" and disables Rename, Move and Delete.
- **Mouse:** the header and the chevron toggle line and open; the preview body and "Show all" expand
  the card; an expanded pinned card ends with "Show less". Links work in reading. Outside editing,
  middle-clicking a closed `.md` note or any `.md` note's header toggles its floating post-it, and
  hovering any closed `.md` note (pinned or unpinned) can show a side preview (see Side preview
  and Preferences).
- **Names:** a card shows the frontmatter title, else the file name. When the file name differs from
  the title beyond characters a file name cannot hold, the file name follows the title in muted text.
  A note in a subfolder shows its folder path before the title, muted and regular, except inside a
  folder group that names it.
- **Content:** rows and lines show a snippet with matches highlighted; previews and expanded cards show
  the content, hiding the frontmatter title (the header has it). The expanded card lists every tag.
- **Selection:** a line keeps the selected background, accent title and accent border; an open card
  only the accent border; the editing card none, since its border marks it. The chevron, in the
  gutter, points right for a line and down for an open card, and shows on hover, selection and
  keyboard focus; its space is always reserved.
- **Header actions:** no expand or collapse button. From right to left: pin (a bookmark, filled when
  pinned, distinct from the panel's thumbtack), then the pencil when expanded, and the globe "Open
  page" for a note with an http(s) `url:`. `--space-1` gaps, `--size-control` targets, muted icons
  without border or background; hover changes only foreground contrast. They show on hover, selection
  and keyboard focus, and always while editing, with the pencil filled and in accent. On hover,
  focus or selection the inset row box appears, the title slides right and metadata slides left, while actions
  fade in, using only transform and opacity over `--duration`; ellipsis survives in both states.
  Hovering a date shows the full local date and time.
- **Order:** a muted, borderless text button at the right of the Notes header shows Name, Date
  modified or Date created with ↓ (newest first, Z–A) or ↑. Its menu has the six orders with a check,
  a separator and the checkable "Group by date" and "Group by folder" (checking one clears the other);
  it flips above its button near the bottom and returns focus on keyboard dismissal. Preferences >
  General has the same control. Default: modified, newest first. Only unfiltered Notes are sorted;
  searches keep relevance and Pinned keeps file order. Creation time comes from the filesystem.
- **Dates:** absolute by default; "Use relative dates" in Preferences shows now, minutes and hours
  within today, then calendar days, weeks from 7 days, months from 30 and years from 365. One
  30-second tick refreshes dates and groups.
- **Date groups:** off by default; only unfiltered Notes ordered by date. Name order keeps the choice
  but disables the item with a hint. Quiet, regular-weight sentence-case labels: Today, Yesterday,
  Previous 7 days, Previous 30 days, earlier months of this year, then earlier years, by local
  calendar date; ascending order puts older groups first. Arrows select date labels too.
- **Folder groups:** off by default; unfiltered Notes in any order. Root notes first without a label,
  then each folder labeled with its breadcrumb, a subfolder after its parent. Ancestor segments and
  separators use `--color-muted`, the leaf uses `--color-fg`, without tree indentation. A muted
  Lucide `folder` icon, `folderOpen` while expanded, precedes the breadcrumb, at the
  label's font size. A `--space-3` vertical gap precedes each top-level folder only, so subfolders
  stay visually attached to their parent. Labels appear for folders with
  notes at any depth (pinned included) or completely empty ones, not for folders holding only other
  files, never for an empty `attachments` folder, and never for `_archived` or its folders. Arrows select labels too, with a spoken path; selectable labels gain a triangle and a
  `--space-3` inset on hover, focus or selection, accent when selected. A label's menu (right click,
  Shift+F10, Menu key) has "Add dates", "Move folder" (Ctrl+M, see "Moving") and "Delete folder" (see
  "Deleting"). Note card menus (including post-its) and folder menus offer "Show in File Explorer"
  near the end, separated before Delete: Explorer opens the parent with the item selected, including
  for a folder. It remains available while a post-it edits the note.
- **Collapsing groups:** click, Enter or Space toggles a selected folder or date label; Right expands
  and Left collapses. The triangle points right when collapsed and down when expanded, at the same
  size; collapsed labels keep it visible and show the total hidden note count muted at the right.
  Expanding scrolls the list as needed to show the group's notes, never past its own label. A folder hides direct notes and all descendant folder groups; expanding
  it preserves each child's collapse choice. Pins remain visible. State follows the notes folder
  across restarts, and folder keys follow renames and deletes. Section jumps reach collapsed labels
  so their notes can be revealed; expanded sections still land on their first note. Search ignores
  collapse choices. Collapsing first saves any active editor and aborts if saving fails.
- **Unreadable folders:** an amber `Notice` under the search bar says "Some folders could not be
  opened, so their notes may be missing or out of date.", with the paths muted below; notes known from
  them stay. Its close button folds it into a quiet alert icon at the end of the bar, after "+", which
  reopens it with Space; the bar keeps its height. The choice lasts for the session; the notice leaves
  once every folder opens.
- **Folder away:** an unreachable notes folder replaces the list with the empty state: one sentence,
  the path muted and Choose folder. "Unavailable" names the usual causes (a locked vault, an unplugged
  drive, an offline share) and says it opens again when back; "not found" adds that a moved folder is
  chosen again; "not the folder you chose" says nothing is written to it, a locked vault's folder
  opens again once unlocked, and notes moved there are accepted with "Use this folder" or by choosing
  it again. List, previews, pinned items and tag suggestions disappear. An editor with unsaved text
  stays as the only card, with a notice that the text is saved when the folder is back, and Discard my
  changes; Preferences shows the same sentence under the path. With a vault file configured, these
  places also offer Unlock.
- **Other spaces:** with two or more spaces, a search ends with the quiet text button "Search other
  spaces" (after the archived results button, reached with the arrows), which reads "Searching other
  spaces…" meanwhile. Matches then follow under one section heading per space, named after it, in
  the spaces' order: one-line rows with the folder muted before the title and the snippet below,
  muted with highlights; "No matches in other spaces." when none. A muted line names the spaces not
  searched and why (unavailable or locked, folder not found, not the folder chosen). Changing the
  query drops them. Click or Enter switches to the match's space as the switcher does, then expands
  the note there.
- **Web pins:** one-line cards in Pinned: link label as title, host as secondary text, no chevron or
  preview. Click or Enter opens the page in the panel; the bookmark removes it. New pages are saved as
  notes instead.
- **Missing pinned notes:** a "note not found" row with a quiet remove icon; Enter or Delete removes it.
- **Reorder pins and drag to float:** drag a pinned header with the pointer while staying in the
  panel: the card stays visible with an accent border and the other cards slide smoothly once the
  pointer crosses a slot midpoint (`--duration`); releasing inside Pinned saves, Esc or right-click
  restores. Dragging any `.md` note's header (pinned or unpinned) out past the panel keeps a normal
  cursor with no fade and shows the opaque floating post-it sheet beside the cursor (or moves an
  already open post-it live); releasing outside opens or keeps the post-it there, while returning
  inside restores the list. Or Alt+Shift+↑/↓ on the selected pinned item, which stays selected.
  Unavailable while editing; a stale file gives a nearby error.

### Creating and editing

- **Creating:** "+" creates a note in Notes (typed text becomes its title, otherwise Untitled) or saves
  the current page in Browser: title, URL and quoted selection, or the whole article in the reader
  view. Ctrl+V of an image alone (no text), with the search bar or the list focused in Notes, creates
  a note holding it, named after the window it came from: the clipboard's owner, or the window the
  panel opened over when that is a capture tool (Snipping Tool and the like), its program's name cut
  from the end ("Page - Google Chrome" gives "Page"); otherwise "Pasted image". Every way of
  creating opens the new note expanded and editing; a pasted image's opens with its title selected.
- **Dropping from other apps:** images (files, or images dragged out of a browser) and text dragged
  over the panel in Notes open it as the edge does. While the drag lasts, a "New note" card with a
  dashed accent border covers the search bar and "+"; over it, or over a note, the target takes the
  selected background and an accent border. On "New note" the drop becomes a note named as a pasted
  image's, after the window the panel opened over (else "Pasted image", or the text's first words),
  and the panel takes focus with the title selected. On a note not being edited it is added to the
  end as a paragraph of its own; in the editor it goes where it is dropped. Files that are not images
  are refused with a notice. Browser mode takes no drops.
- **File names:** a note's file name is cut at a word within 60 characters for a title typed or
  written in the frontmatter, and within 30 for one the app makes (a window or page title, a note's
  first words), shorter still when the notes folder's path is long, so the whole path stays within
  the 260 characters most Windows programs open. A title typed or taken from a window that is cut
  this way also goes whole into the frontmatter, which the card shows. Images are named after their note in lowercase, without
  accents and with hyphens (`receitas-de-pao-2.png`), within 30 characters, so their links read
  without escapes. Existing files are never renamed for this.
- **Editing:** the pencil, Ctrl+E on the selected card or a double click on its text (which selects
  the clicked word, kept where it was on screen). One card edits at a time and shows its own save
  status, conflict and errors. If the search would hide it, it stays at the top until editing ends.
  The header keeps a filled accent pencil (gaps set its eraser and tip apart), matching the post-it
  editor, labeled "End editing (Esc / Ctrl+E)"; clicking it saves and returns to reading through the
  same save guard.
  Closing the card, expanding another, typing in the search or hiding the panel first leave editing,
  which saves; on a conflict or error nothing else happens until it is resolved.
- **Renaming:** while editing, the title is a borderless field; focused, the line under the header
  turns accent. F2 on the selected card or in its editor enters it with the title selected; Enter, ↓
  or Esc (which restores the title) go on to the text, and leaving the field renames. The file name
  follows the title in the same folder, with " 2" and so on when taken; when it cannot hold the title,
  the title is also written to the frontmatter. Links other notes hold to it follow, as for a move
  (see "Moving"); a rename has no Undo, so the list notice reports them, green when none was skipped. A note still named `Untitled` or `Untitled N` is named
  on leaving the editor from the frontmatter title, else a first heading, else its first words.
- **Card menu:** right click on a note card, Shift+F10 or the Menu key opens Rename (F2), Pin or Unpin
  (Ctrl+D), Move (Ctrl+M), Archive (Unarchive for an archived note), "Open as floating window" (or
  "Close floating window"), "Add dates" for a note missing them, a separator and Delete
  (Ctrl+Delete), shortcuts muted at the right. At the pointer, or under the header from the
  keyboard. A post-it has the same menu (see "Floating notes"). Text fields, the editor and
  selected reading text keep the native menu; web pins and missing items have none.
- **Moving:** Move, or Ctrl+M from the search bar or list, opens a picker placed and dimmed as a
  dialog: "Move “title”", a focused field and a fixed-height list of "Root folder" and every folder,
  filtered as typed, with a check on the note's own folder; "Create folder “name”" with a plus icon
  ends the list when none matches, and `/` nests. Arrows and the pointer move the highlight, Enter or
  a click takes it, Esc or the scrim cancels. The note keeps its file name (or " 2"), stays selected,
  and an edited note stays in its editor. Folders a move leaves empty stay. An amber `Notice` with a
  folder icon, a neutral Undo and a quiet close says "“title” moved to “folder”." and behaves as the
  delete notice; Undo, until the panel hides, takes the note back to its folder (" 2" if its name was
  taken meanwhile, the folder created again if removed) with its pinned items and floating window,
  and its links as they were, unless it was edited since: then only its links are pointed back. It
  selects the note. Links in other notes to it follow the move without asking; once done the notice
  adds "Updated links in N notes." and, when some note was being edited (in the panel or a post-it)
  or changed meanwhile, how many kept their old links, and how many notes or folders could not be
  checked. Undo points them back the same way, and an amber list notice counts the notes it could not
  restore. A rename reports the same counts in the list notice, green when nothing was skipped, and
  has no Undo: renaming back points the links back, in canonical form. A note moved away or replaced by another since is not taken: an error says Undo
  can no longer take it back, and the notice closes. `_archived` and its
  folders are not listed, nor offered to create: Archive and Unarchive take notes there.
- **Moving a folder:** "Move folder", or Ctrl+M on a selected folder label, opens the same picker,
  "Move “path”", without the folder itself and its subfolders. The folder goes whole with its notes,
  images and subfolders, keeps its name (or " 2"), and its label stays selected. A note inside being
  edited leaves editing first; one edited in a post-it blocks the move, as for Delete folder. So does
  a note or folder deleted from inside whose Undo is still possible: the error says to close the
  notice and hide the panel first. Its pinned items, collapsed groups and floating windows follow.
  Links between its notes keep working, its notes' links to other places are rewritten, and links in
  other notes to anything inside follow as for a note. The notice, with a folder icon, says "Folder “name” moved to “parent”."
  and Undo takes it back as a note's.
- **Archiving** ([0016](decisions/0016-archived-notes.md)): Archive moves the note to the same folders
  under `_archived/` at the root, Unarchive back (" 2" and so on when the name is taken), as Move
  does, creating missing folders. Archiving unpins the note and closes its post-it. A note edited in a
  post-it cannot be archived. An amber `Notice` with an archive icon, a neutral Undo and a quiet close
  says "“title” archived." or "“title” unarchived.", with the links updated in other notes as for a
  move; it behaves as the delete notice, and Undo, until
  the panel hides, takes the note back with its pinned items and selects it. Otherwise the selection
  moves to the next item. A search with archived matches ends with a quiet muted row, "Show N archived
  results", selectable with the arrows and Enter like a note; it adds them below the others until the
  query changes. Archived notes never suppress "Create".

### Deleting

- **Notes:** Delete in the menu, or Ctrl+Delete on the selected card from the list (not the search bar
  or editor, where it deletes a word), deletes at once, without asking; an edited note leaves editing
  first. A `Notice` under the search bar, amber with a trash icon, a neutral Undo and a quiet close,
  says "“title” moved to the Recycle Bin." (Undo until the panel closes) or, where the bin refuses it
  (a vault, a network folder), "Deleted “title”. It stays in the trash for 30 days (Preferences)."
  (Undo while it is in the trash). Images in `attachments/` folders that only this note uses
  follow it, and the notice counts them: "“title” and its 2 attachments moved to the Recycle Bin."
  or "Deleted “title” and its 2 attachments. They stay in the trash for 30 days (Preferences)." They move
  after the panel hides and the note left open is saved, if no note uses them by then: until then
  Undo needs nothing for them, and one that cannot go stays in place, under "Unused attachments". It leaves after 10 seconds in sight, or when
  closed, undone or replaced; time stops while hovered, focused, hidden or under the Move picker. To be noticed, it slides
  down and fades in over two `--duration`, then Undo pulses twice (accent outline, selected
  background, five `--duration` each); with reduced motion it appears at once with that look. Undo
  brings back the note and its pinned items and selects it; otherwise selection moves to the next
  item. A delete taking over 300 ms, as on a network folder, dims the card under `--color-scrim`
  with a centered pill (`--color-surface`, 1 px `--color-line`, `--radius-full`, `--font-size-sm`):
  three small `--color-muted` dots pulsing in turn, still with reduced motion, and "Deleting…"; it
  takes the pointer and stays at least 500 ms, so it never flashes. A note over 2 MB is not deleted: the notice says it is too large to keep a copy for Undo and
  to delete it in File Explorer.
- **Folders:** "Delete folder" deletes at once: an empty folder is removed, any other goes whole to the
  Recycle Bin or the trash. A folder with notes shows "Folder “name” moved to the Recycle Bin." with
  only a close button, or the trash text with Undo. Root has no label to delete.

### Keyboard

- **Tab stops:** search bar → "+" → folded unreadable-folders icon → recovery actions when shown (Undo,
  Restore leftovers, Restore pinned items; in Browser, the permission bar's Block and Allow) → list →
  order button → top bar buttons → resize grip, reversed with Shift+Tab. The list is one stop;
  entering without a selection selects the first item, shown only by the card's selection style. Card
  controls and label buttons stay clickable and labeled outside the Tab sequence. The list is a
  labeled region of plain groups, not a listbox; the selected item has `aria-current` and a polite
  live region announces it.
- **List keys** work from the search bar and from anywhere in the panel except a text field or the
  editor, where typing a character goes to the search bar. Enter acts on the selection even on a
  focused button; Space presses the button. → and ← in the bar act on the card only with the caret
  at the end of the text.
- **Esc** leaves one layer at a time: the image preview, editing, then back to the bar with its text
  selected, then from the bar it closes the panel.

| Shortcut                  | Action                                                                                                      |
| ------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Ctrl+Tab / Ctrl+Shift+Tab | Cycle Notes / Tasks / Scratchpad / Clipboard / Browser                                                      |
| Ctrl+1…5                  | Select Notes / Tasks / Scratchpad / Clipboard / Browser                                                     |
| Ctrl+PgUp / Ctrl+PgDn     | Cycle the five Scratchpads, including from their editor (wraps at either end)                               |
| ↑ / ↓                     | Select a card, folder/date label or row; on a long expanded card, first scroll about three lines to its end |
| Alt+↑ / Alt+↓             | Select the previous / next item directly                                                                    |
| Alt+Shift+↑ / Alt+Shift+↓ | Move the selected pinned item up / down                                                                     |
| Ctrl+↑ / Ctrl+↓           | Jump to the previous / next section (first note, or collapsed label); list focus only                       |
| PgUp / PgDn               | Scroll the list by about one screen                                                                         |
| → / ←                     | Expand / collapse a group, or open / close one card level: line, preview, expanded                          |
| Enter                     | Toggle a group, expand the selected item, run "Create", or remove a missing pinned item                     |
| Delete                    | Remove the selected missing pinned item                                                                     |
| Ctrl+Delete               | Delete the selected note; outside text fields                                                               |
| Ctrl+M                    | Move the selected note or folder to a folder; from the search bar or the list                               |
| Shift+F10 / Menu          | Open the selected note or folder menu                                                                       |
| Space                     | Toggle a selected group; on a focused grid thumbnail, show or hide it beside the panel                      |
| Ctrl+Enter                | Create a note with the exact typed text                                                                     |
| Ctrl+D                    | Toggle pin on the selected card from search or the list; in the editor, see below                           |
| Ctrl+Shift+D              | Toggle the panel pin                                                                                        |
| Ctrl+Backspace            | Clear and focus Notes or Clipboard search (Browser: in the address field)                                   |
| Ctrl+,                    | Open / close Preferences                                                                                    |
| Ctrl+/                    | Open / close the shortcut sheet                                                                             |
| Ctrl+E                    | Toggle editing on the selected card                                                                         |
| F2                        | Rename the selected card                                                                                    |
| Ctrl+F                    | Focus the search bar and select its text; the editor finds in the note first                                |
| Ctrl+Shift+K              | Open the space switcher (two or more spaces); outside the editor                                            |
| Alt+1…9                   | Switch to the space at that position                                                                        |
| Esc                       | Leave editing; next, return to the bar and select its text; from the bar, close                             |
| Ctrl+Alt+Space (default)  | Open and go to the search bar with its text selected; from the search bar, close                            |

### Search filters

- **Filter menu:** in Notes with a folder ready, a quiet filter icon inside the right end of the search
  field (accented while any filter is active) opens an in-panel menu toggling Links (`is:link`), Image
  galleries (`has:gallery`), Archived (`is:archived`), Date presets (`date:today`, `date:7d`, `date:month`, `date:last-month`),
  up to 30 folder `#tag` filters, and Clear filters (keeping free text).
- **Type:** `is:link` keeps notes with an http(s) `url:` in frontmatter and pinned web links;
  `has:gallery` keeps notes with two or more consecutive local images in a grid; `is:archived` lists
  and searches only notes in `_archived/`.
- **Tags:** whitespace-delimited `#tag` tokens must each match a complete frontmatter tag, ignoring case
  and accents, alongside the free text. Body hashtags are ordinary text; a lone `#`, `# Title` and
  hashes inside words or URLs stay literal. Tags with spaces or quotes use a JSON-quoted token, such as
  `#"two words"`.
- **Dates:** `date:` offers Today (`date:today`), Last 7 days (`date:7d`), This month (`date:month`)
  and Last month (`date:last-month`), with localized labels. Years, months, days and inclusive ranges
  also work: `date:2026`, `date:2026-10-03`, `date:2026-10..2026-11`, `date:2026-10..`, `date:..2026`.
  The date is the frontmatter `created`, else `date`, else the modified time. Invalid or reversed
  tokens are ignored. All filters and free-text words apply together.
- **Completion:** while the caret is in a token (`#`, `date:`, `is:`, `has:`), matching suggestions
  appear below the bar: arrows select, Enter or Tab inserts the token and a space, a click accepts,
  Esc dismisses first. The partial token is ignored for filtering until accepted.
- **Creating:** queries with filters never offer automatic Create. Ctrl+Enter and "+" create from the
  free text only (untitled for tags only), seeding the tags in the frontmatter so the note stays in
  the results; type and date filters are ignored. The web search row offers only the free text.

## Note editor

- **Place:** the editor lives in the card, in place of its content; no separate view or toolbar. The
  card keeps its header; the small Saving… / Saved status sits left of the actions, absent on conflict
  or error, whose notices sit at the top of the body. The editing card has an accent border, and its
  text keeps the reading padding, so toggling does not move it. Reading is the default.
- **Cursor room:** moving the cursor scrolls the list to keep it about three lines from the top and
  bottom of what shows, never under the card's stuck header.
- **Live formatting:** syntax is visible on selection lines and hidden elsewhere, in `--color-muted`
  wherever it shows: heading, quote, list and task marks, emphasis and code delimiters, a link's
  brackets and destination, and color span marks. A cursor touching an
  inline code span or fenced block shows both delimiters, including the info string. During a pointer
  gesture the reveal waits, so text does not move under a click.
- **Images:** an image shows as itself until the cursor reaches its line, which shows its Markdown
  with a small copy of the image before it (`--size-bar` tall, up to three times as wide, cropped,
  1 px `--color-line`, `--radius-sm`, `--space-2` from the text); the copy and the Markdown's "!" are
  one step for the cursor, which at the image's start stands before the copy. Lines of two or more
  local images, alone on their lines, show as the reading view's grid until the cursor enters them,
  which shows each line with its small copy; a click on a thumbnail puts the cursor at its Markdown.
  A line of text between image lines splits their grid in two, in the editor and the reading view.
  Shortly after an edit, images that change size never push the cursor out of view. Paste an image or drop image
  files from Explorer into the editor to insert them at the current selection. A drop inserts images in order. Single line breaks join consecutive pastes and
  images dropped together into one paragraph. The editor ignores non-image files.
- **Conflicts:** a primary Keep my version and a secondary Discard my changes above the text; errors in
  red beside it.
- **Footer:** muted word and character counts ("words"/"chars", "pal."/"car."), reading (300–175
  words per minute) and speaking (160–130) time ranges and, with images, an `image` icon and their
  count, for the selection or the whole note. Frontmatter and images' Markdown are excluded from the
  counts. The focused card in reading shows only characters, reading time and images, everything
  while the footer is hovered; a note of images alone shows only their count.
- **Tags:** light theme uses the selected background and accent text in both views; dark theme keeps
  the surface background and muted text.

| Shortcut                                      | Action                                                                                     |
| --------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Ctrl+B / Ctrl+I / Ctrl+Shift+X / Ctrl+Shift+` | Toggle bold / italic / strikethrough / inline code                                         |
| Ctrl+J                                        | Join the current and next line, or all selected lines; strip following list/quote prefixes |
| Ctrl+K                                        | Insert a link; put the cursor in its destination, or its label when empty                  |
| Ctrl+Alt+1…6 / Ctrl+0                         | Toggle heading level / make paragraph; AltGr+digits still type characters                  |
| Ctrl+Shift+8 / Ctrl+Shift+7 / Ctrl+Shift+9    | Toggle bullet / numbered / task list                                                       |
| Ctrl+Shift+.                                  | Toggle blockquote                                                                          |
| Enter / Backspace                             | Continue / remove Markdown list or quote markup                                            |
| Tab / Shift+Tab                               | Indent / outdent list items                                                                |
| Ctrl+/                                        | Open / close the shortcut sheet                                                            |
| Ctrl+;                                        | Add a frontmatter property: a new line in the block, created if needed, with keys offered  |
| /                                             | Open slash commands at the start of a line or after whitespace                             |
| Alt+Shift+A                                   | Cycle lowercase → Sentence case → Capitalize Each Word → UPPERCASE                         |
| Ctrl+Shift+[ / Ctrl+Shift+]                   | Fold / unfold the section around the cursor; by the character, so `{` / `}` count too      |
| Ctrl+E                                        | Toggle reading and editing from anywhere in the panel                                      |
| Ctrl+F / Ctrl+H                               | Find / replace in the note, starting from the selection; Ctrl+F again goes to the bar      |
| Enter / Shift+Enter, F3 / Shift+F3            | Next / previous match                                                                      |
| Ctrl+D                                        | Select the next occurrence of the selection, adding a cursor                               |
| Alt+click                                     | Add a cursor                                                                               |
| Esc                                           | Close the transform menu, completion list or find panel before leaving editing             |

- **Formatting:** inline commands wrap the selection, unwrap matching markers or insert a pair at an
  empty cursor; block commands touch only line prefixes. Every command is one undo step.
- **Pairs:** `(`, `[`, `{` and quotes insert their closer, and typing the closer steps over it. Quotes
  after word characters stay literal (`don't`); backticks stay literal. Backspace removes an empty
  pair first.
- **Formatting bar:** a compact bar floats above a single non-empty selection after mouse release,
  hiding while dragging, on blur or while read-only. Icon buttons: bold, italic, strike, inline code,
  heading 1, bullet list, task list, quote, link, property and color; the last opens a menu for case changes,
  sorting lines either way and removing duplicate lines. Surface, line and control tokens, no shadow;
  editor focus and selection are kept; buttons stay outside the Tab sequence; the menu takes arrows,
  Home/End, Enter or Space and Esc.
- **Colors:** the bar's palette button and "/color" open a picker below the selection or cursor: a
  "Text" row of swatches, each an "A" in its color, a "Background" row, each an "A" on its tint, and
  "Remove color". Arrows move between swatches (↑ / ↓ between rows), Enter or Space applies, Esc
  closes; any edit, move or blur closes it too. A choice colors the selection, changes the span the
  cursor is in, or starts an empty span at the cursor, and keeps its text selected; text and
  background join in one span.
- **Transforms:** case changes use the interface locale on each selection or the word at the cursor,
  keeping Markdown punctuation; the shortcut skips equivalent styles and starts at lowercase for mixed
  case. Shared transforms also cover cleaning (digits only, letters and digits, normalize
  whitespace, remove accents), line operations (remove empty lines, join lines, sort A–Z / Z–A,
  deduplicate) and formatting (clean URL tracking params, URL decode, format/minify JSON). Line
  actions expand to whole lines; sorting is numeric and ignores case and accents; deduplication
  keeps the first exact match. Each change is one undo step and selects the result.
- **Slash commands:** `/` at a line start or after whitespace, outside code, URLs and frontmatter,
  opens the quiet completion list, filtered by localized label or English id. Esc, moving away or no
  match closes it and keeps the text. Commands format the line, insert a code block, divider, link or
  local date, or add a property, in one undo step.
- **Find and replace:** one compact row stuck to the top of the editing card: replace toggle, field, a
  muted "3 of 12" count, match case (Aa) and regular expression (.*) toggles, previous, next and close.
  The replace row shows after Ctrl+H or the toggle. Matches look like list search highlights; the
  current one has an accent outline.
- **Frontmatter:** stays YAML text, revealed as a framed raw block on click or keyboard activation.
  Typing at a line start offers missing common keys (title, tags, aliases, date, author, description,
  status, url), and typing a tag offers the folder's tags, in a quiet monospace list. Unreadable tags
  have a muted wavy underline and a tooltip. Leaving editing repairs comma-separated plain words into a
  list and quotes plain `word: word` items in a flow list, as one undoable edit; ambiguous YAML stays
  untouched, and typing never repairs.
- **Spelling:** misspelled words have a wavy danger underline, waiting until the cursor leaves the
  word. A right click on one, outside links, offers up to six suggestions (or "No suggestions") and Add
  to dictionary; other text keeps the native menu.

## Tasks

Open Markdown tasks (`- [ ]`) of the active space's notes, in either Obsidian Tasks format (emoji or
Dataview text fields, [0020](decisions/0020-task-format.md)), so the same files work in Obsidian,
Markor or Zettel Notes on a phone through folder sync. Archived notes and `_pinned.md` are left out;
tasks in quotes and code blocks are not gathered.

- **Bar:** one field adds and searches, then a calendar button (field options) and "+". Typing
  filters by the task's text and its note's title, ignoring case and accents; Enter or "+" appends
  the text as `- [ ] text` to `Tasks.md` at the space's root, created when absent, and clears the
  field. Tokens become fields: `due:`, `scheduled:` and `start:` take `YYYY-MM-DD`, `today`,
  `tomorrow`, a weekday or `+3d`/`+2w`; `repeat:` takes `daily`, `weekly`, `monthly`, `yearly`,
  `weekdays`, `2d`, `3w`, `6m`, `1y` or a quoted rule; `priority:` takes highest to lowest. Esc
  clears the field, then closes the panel.
- **Syntax help:** the focused empty field lists the field tokens; a word with `:` lists that
  field's values (labels in the interface language, token at the right in Cascadia Mono), dates in
  calendar order; Ctrl+Space lists matches for any word. Arrows select, Enter or Tab inserts, Esc
  dismisses first. The calendar button opens a menu of the fields, each with its values and, for
  dates, "Other date" that leaves `due:` to type. Below the field, quiet chips preview what will be
  written (priority, repeat, dates).
- **Group and sort:** a quiet "Group: Date · Sort: Date" button at the right opens a menu: group by
  Date (Overdue, Today, Upcoming, No date; a task that starts after today is Upcoming), Note,
  Folder, Tag (inline and frontmatter tags; a task shows under each) or Priority; sort by date,
  priority or position in the note. Kept as preferences. Group headings collapse with their chevron
  for the session and show a count; by Note, an arrow opens the note and rows omit its title. Done
  today follows by default, so a mistaken completion can be undone. The menu also offers Completed:
  In their own group / In each group, persisted with grouping and sorting. In each group replaces
  Done today with a quiet, smaller, muted chevron row "Completed (n)" at each group's end, collapsed
  by default for the session. Completed tasks keep their ordinary note, folder, priority and tag
  groups (including every matching tag); by date they always belong to Today. Groups containing
  only completed tasks remain visible. The completed row shares the task selection appearance.
- **Rows:** checkbox, text, then in `--font-size-sm` muted the priority (when not normal), a repeat
  icon (tooltip with the rule), the date (Today, Tomorrow, a weekday within a week, else day and
  month) and the note's title, which opens it in Notes. Lines separate groups only, never tasks
  within a group. Rows and group headers have symmetric `--space-2` vertical padding. Checkboxes
  use `--font-size-md`; the quiet pencil uses a `--size-icon` + `--space-1` target with a
  `--font-size-sm` icon. On hover or selection it opens "Edit task". Rows and headers use the
  Notes list's inset box, rounded corners, selected background and accent border, without an expand
  chevron on tasks. The right inset and pencil space stay reserved in every state so selecting a
  task never wraps its text or changes its height.
- **Keyboard:** one tree selection covers group headers and visible tasks, with accent focus and
  automatic scrolling. From quick-add, ↓ walks the open suggestions first and enters the list
  past the last one (or at once with none open), and Ctrl+↓ closes them and jumps to the first
  group's start; Esc or ↑ at the first row returns to quick-add.
  ↑/↓ move one row, Home/End go to the first/last, PgUp/PgDn move a visible page. Ctrl+↑/↓ jump to the previous/next group, as in Notes. ← collapses a
  header or selects the task's header; → expands a header, then enters it. Space completes/reopens
  a task; Enter edits it. Either toggles a selected header, including Completed. Completed rows
  participate in arrow navigation; Ctrl+arrows skip them and jump only between top-level groups. Ctrl+Enter opens the task's note.
  Selection follows a task when its group changes and falls back to a header or nearby row when
  removed or hidden. The dialog returns focus to the list after Save or Cancel.
- **Edit task:** an in-panel dialog with the text, Due, Scheduled and Start (typed as tomorrow, fri,
  +3d or a date, in English or the interface language, shown back as a label; an unreadable date
  disables Save), Repeat (text with a menu of common rules; an unreadable rule is flagged) and
  Priority. Save writes only what changed, in the line's own format.
- **In notes:** on a task line of the panel's note editor, typing the start of a field name (`du`,
  `ven`, `rep`, `every`…) or Ctrl+Space suggests that field's values and inserts the field as written
  in the note (`📅 2026-12-05` or `[due:: 2026-12-05]`); the slash command "Task details" opens the
  same dialog for the cursor's task.
- **Completing:** checks at once. The note gets the done date (`✅` or `[completion:: …]`); a
  repeating task gets its next occurrence on the line above, its dates moved as Obsidian Tasks moves
  them. Reopening removes the done date. Note checkboxes in the expanded panel card follow the same
  rule; post-its only flip the mark. A repeat rule the app cannot read (it reads Obsidian's day,
  week, month and year rules, weekdays, ordinal weekdays and `when done`) is not completed, with a
  notice, so no occurrence is lost.
- **Format:** Preferences offers Emoji or Text (Dataview); both are read. New fields follow it, while
  a line that already holds fields keeps its own format.
- **Refusals:** a note being edited in the panel or a post-it is not written ("The note is being
  edited; finish there first."); one changed since it was read is not either, and the list updates.
- **Empty:** "No open tasks. Type one above and press Enter; it goes to Tasks.md."; with a search
  that matches nothing, "No tasks match. Press Enter to add this one."; without a ready folder,
  "Open a notes folder in Notes to see its tasks."

## Scratchpad

A dedicated tab with five fixed pads for drafting prompts and messages before pasting elsewhere.
The pads are `_scratchpad/scratchpad_01.md` through `scratchpad_05.md` inside the primary space's folder, whichever space
is active ([0024](decisions/0024-scratchpad-folder.md)). All are excluded from the note list, with atomic saves, conflict handling, exit gate and vault protection. A missing file
is an empty pad.

- **Navigation:** five small dots (`--space-2`), close together, centered below the editor card. An
  outlined dot means empty (including whitespace-only text); a filled dot means content. The current
  pad's dot is larger (`--space-3`) and accent, and a speech bubble's tail in the card's colors opens
  the card's bottom border toward it.
  Each dot is labeled and titled "Scratchpad N" in both languages. Click a dot, scroll over the row,
  or press Ctrl+PgUp / Ctrl+PgDn anywhere in the tab, including the editor, to switch; stepping wraps.
  The current pad saves first; a failed save keeps its editor and notice. The last selected pad is
  remembered per user across restarts. Each pad keeps its undo history while the app is open in the
  same folder, unless its file changed externally while away. During a save error or conflict, the
  dots are disabled with a tooltip asking to resolve it before switching. A failure to remember the
  selection shows an error without a Discard action. External changes also refresh the other dots;
  an unreadable pad counts as filled.

- **Primary space away:** the usual unavailable, missing or unrecognized state with the primary's
  path, Unlock for its vault file and "Use this folder" when unrecognized. While another space is
  active it adds "The Scratchpad is saved in the primary space, Name. Change it in Preferences." and
  offers no "Choose folder", which would change the active space's folder.

- **Action bar:** quiet `Copy all` (switches briefly to `Copied`; writes through private clipboard),
  `Clear` (one undoable edit that leaves focus in the editor so Ctrl+Z restores it) and `Promote to
  note` (saves a new note named from the text without overwriting, clears Scratchpad as one undoable
  edit and opens the new note in the Notes editor), plus `Saving…` / `Saved` at the right. All act on
  the current pad, as does Clipboard's "Send to Scratchpad".
- **Editor:** full-height `MarkdownEditor` framed in a `--color-surface` card inside the panel's
  content column (1 px `--color-line` border, `--radius-sm`, keeping `--color-bg` continuous into
  the edge tab), with live Markdown formatting, slash commands, find and replace, spelling,
  `NoteStats` and text transforms, without frontmatter folding or metadata commands. Esc flushes
  and closes/unfocuses the panel once saved.
- **Floating window:** `Float` (picture-in-picture icon) in the action bar saves the pad and opens
  it in a floating window with a post-it's frame and controls (title "Scratchpad", collapse,
  opacity, click-through, Alt+drag, resize, text size and its keys), first `SCRATCHPAD_SIZE` in the
  middle of the cursor's monitor, then where the user left it, reopened at startup. It keeps the
  tab's content, without `Float`: dots, actions, notices and editor, always editing, taking focus
  when clicked; Esc only saves. "Open in panel" and close both bring it back. Meanwhile the tab
  shows "The Scratchpad is floating in its own window." with `Show` (expands and focuses it) and
  `Bring back`, plus Unlock and "Use this folder" while the primary space is away; the window's own
  notice offers "Open in panel" instead. Send to Scratchpad appends in the window and expands it;
  Promote to note opens the new note in the panel.

## Clipboard

A dedicated top-bar tab mirroring Windows Clipboard History (`Win+V`) without stealing focus or
writing history to disk.

- **Search and states:** a search bar at the top filters entries (accent- and case-insensitive) with
  match count. When Windows Clipboard History is off, the tab shows the current plain-text item if
  any with a notice and "Open Windows Settings"; when clipboard access is denied, a notice offers
  Retry; a quiet line notes when the current item holds non-text data (such as an image).
- **Cards and transforms:** single-clicking an item selects/expands it, showing plain text, a preview
  bar with `Restore original` beside live `NoteStats`, and in-place transform controls classified
  once from the original text so controls never shift when toggled: connected segmented tracks for
  mutually exclusive groups (case with compact symbols and tooltips, line breaks, sort direction,
  JSON formatting and extraction; clicking the active segment restores that group), independent
  toggle chips (`Clean URL`, `URL decode`, `Normalize spaces`, `Remove accents`, `Deduplicate`), and
  an inline `More` disclosure for secondary transforms (all running in deterministic canonical order);
  double-click or Enter copies. Actions: `Copy` / `Copy transformed` (writes transformed copies out
  of `Win+V` history), `Send to Scratchpad` (appends as one undoable edit), `Create note` and `Remove
  from history`. The first snapshot and any later snapshot with a new top item select, expand and
  scroll to that item when it matches the search.

## Rendered content

- Reading and editing share `features/notes/content.css`, scoped by `.note-content`. List paragraphs
  stay tight, like editor lines.
- **Sections:** a heading's section runs to the next heading of the same or a higher level, or to a
  thematic break, which stays visible; text before the first heading never folds. In the expanded
  card, post-its and the editor, a heading with something below it has a small muted ▼ in its left
  gutter, centered on its first line, as the note list's chevrons: shown on hover, and as ▶ while
  folded, when the heading ends in a muted "…". Notes leave a wider left padding (`--space-4` plus
  `--space-3`) so the chevron clears both the heading and the edge. A click toggles the section;
  Alt+click folds every other section at its level and opens it, or, on the only one open there,
  opens the others again; either way the clicked heading keeps its place on screen. With "Fold other
  sections when opening one" (Preferences, off by default), opening a section folds its siblings.
  Links to an anchor, focusing a task, the double click that starts editing and the editor's cursor
  (find, typing) unfold what hides their target. Folds are kept per note in the notes folder and
  shared by reading and editing.
- **Navigation rail:** post-its and their editor, for notes with three headings or more that
  overflow, show short 2 px lines at the right edge, vertically centered, one per heading (H1
  `--space-4` wide, H2 `--space-3`, H3+ `--space-2`): the current section in `--color-fg`, the
  rest `--color-line`. Under the pointer the lines swell as a wave, up to 1.6 times as long for the
  nearest, which also grows to 3 px in `--color-muted`; at once a speech bubble (`--color-surface`,
  1 px `--color-line` border, `--radius-sm`) names its heading, centered on that line with its
  tail pointing to it. A click opens that section and its parents and scrolls to it. The text keeps
  room for the rail, which keeps `--space-1` clear of the scrollbar. In the editor, holding a line
  (300 ms, without moving) lifts it in the accent; dragging shows a 2 px accent line at the nearest
  place the section may land (before a section of its level or above, or at the end) with the
  bubble naming it there, and releasing moves the section with its subsections, keeping its level,
  as one undoable edit; Esc or a release before it lifts cancels. Alt+Shift+↑ / ↓ with the caret in
  a heading swaps the section with its previous or next sibling.
- **Current heading:** the panel's expanded card scrolls inside the list, so instead of the rail,
  lines stuck under the card's header name the sections of the text in sight, outermost first, one
  row each indented by depth with no rule between them (`--font-size-sm`, semibold, parents in
  `--color-muted` and the innermost in `--color-fg`, accent on hover, `--color-surface`, 1 px
  `--color-line` below the stack). A section gets its row once its heading scrolls under the
  stack. Any row opens a menu of the note's headings hanging from the stack with no gap, indented
  by level, the current one in accent; choosing one opens it and scrolls it below its parents'
  rows.
- Images load lazily. Consecutive lines of a paragraph holding only two or more local images,
  separated by whitespace or line breaks, show a grid of square thumbnails; a line of text between
  them splits the grid, and a lone image stays in its text; in a preview they are smaller (at least twice
  `--size-control`, `--space-1` apart) and the preview grows to show whole any grid starting
  within it, then a faded line of what follows. Tab reaches them in the expanded note. A plain
  `<br>` counts as a line break in a grid. Raw HTML elsewhere shows as plain text.
- Local audio and video use native controls across the available width and start paused. CSV
  displays a horizontally scrollable table, with a muted line when the preview is truncated. PDF
  shows a compact button with a file icon and its Markdown label or filename. Activating it opens
  the associated Windows app. Tab reaches the player and the PDF button in the expanded note.
  The side preview shows labels for non-image attachments.
- **Side preview:** hovering a grid thumbnail (including its floating-window badge) for 300 ms,
  or focusing it and pressing Space, shows
  the image larger in a window beside the panel's inner edge, past the edge tab, vertically centered
  on the thumbnail and 24 logical px from the work area's other edges. It takes at most 72% of the
  room's width and 76% of its height (never under 120 px), at most the image's natural size and
  never upscaled. When enabled in Preferences, any closed `.md` note (pinned or unpinned) also shows
  in the same callout frame (`360 × 400` logical px max, shrinking vertically to content down to
  56 px with compact image grids and a bottom fade when clipped; "Empty note" when blank): 300 ms on
  hover, 150 ms on list/bar keyboard selection in "Hover or focus" mode, 60 ms when switching between
  notes, or immediately while Alt (not AltGr) is held over a hovered or focused note in "Alt + hover
  or focus" mode (hover also works when the panel is unfocused). The frame is styled like the panel:
  `--color-bg` with a 1 px `--color-line` outline, 8 px corners, `--space-2` around the content
  (images `--radius-sm`), no shadow, and a callout arrow 8 px deep and 16 px tall on the panel's
  side. It never takes focus or clicks, so the panel stays open and hovered as before, and is
  excluded from capture. Once shown, moving between thumbnails switches at once. Esc (its own layer),
  Space again on thumbnails, a click, scrolling, dragging, focus leaving, editing, Browser or
  Preferences, any menu or dialog, the shortcut and hiding the panel also hide it. Not shown with
  too little room beside the panel (120 logical px).
- **Floating images:** in the panel and in a post-it's reading view, a local image, single or a
  grid thumbnail (not one inside a link), has a
  `pictureInPicture` badge in its top right corner, `--space-1` from the edges, with
  `--color-surface`, a 1 px `--color-line` border and `--radius-sm`, scrolling with the image and
  never moving the note. Its icon is `--size-icon` minus `--space-1`, inside a `--size-control`
  target. It shows, outlined, on hover or when the thumbnail has focus, and opens
  the image as a floating window ("Open as floating window"). While a floating window shows the
  image, the badge stays, its small window filled, and closes that window ("Close floating
  window"); the image's menu (right click, Shift+F10 or Menu, named "Image actions") has the same
  toggle, and a middle click on the image opens it. Opening detaches the image into its own window
  where the preview would show it, each later window 24
  logical px lower and away from the panel (left of a panel on the right, right of one on the
  left), staying in the room beside the panel. From a post-it it opens beside that post-it,
  on the side with more room, with the same cascade, kept within the monitor's work area; if
  neither side has room, it opens near the monitor's center. At most 8 floating windows of all
  kinds can be open at once ("Up to 8 floating windows can be
  open; close one first." in the danger color otherwise). Floating images are borderless and have
  no title bar. They are topmost and excluded from capture. Clicking or dragging them keeps focus
  in the app in use. The window keeps the image's proportions, so the image fills it, with a
  transparent `--space-2` gutter all around. While hovered, a hairline (`--color-float-ring`) and a
  soft shadow (`--color-float-shadow`) trace the image's own edges, or a transparent image's
  outline: the identity's one shadow, since the window has no frame to show where it ends. A pill
  of controls appears `--space-2` inside the image's top right corner (`--color-surface`, 1 px
  `--color-line`, `--radius-full`): how large the image shows against its natural size, inner zoom
  included (`--font-size-sm`, `--color-muted`, tabular figures, hidden until the image loads,
  tooltip "Zoom (Ctrl+wheel)");
  then, past a 1 px `--color-line` divider, a small muted `blend` icon and a short opacity slider
  from 15% to 100% in 5% steps, its thin track `--color-fg` up to the small `--color-fg` thumb and
  `--color-line` after it, no accent; "Let clicks through" as a quiet
  `IconButton` whose pointer icon is outlined when off and filled when on; and Close. Over the
  image only the zoom and Close show; the rest join them, to their left, with the pointer over the
  pill, or whenever Alt reveals a window letting clicks through. Only the image fades: the pill stays opaque. Alt+wheel anywhere, or the wheel over the pill, changes the
  opacity. Ctrl+wheel zooms: the window grows or shrinks around its center, stopping at the image's
  natural size (1:1) on the way. The window, including its gutter, can grow to the edges of the
  monitor's work area. Past that the image zooms inside the window, toward the pointer, up to 8×,
  and zooming out returns to no inner zoom before the window shrinks. While zoomed inside,
  Ctrl+drag pans the image, never past its edges and settling on the center within 6 px;
  Ctrl+double-click returns to the whole image at its natural size where it fits, and a
  Ctrl+drag never moves the window. Ctrl and
  Alt together (AltGr) do none of these. Dragging
  the image or the pill's background moves the window; invisible strips 6 px either side of the
  image's edges and corners resize it, keeping its proportions, the opposite edge or corner in
  place, the image's shorter side at least 96 logical px and the window within the monitor's work
  area. Letting clicks through hides the controls and passes every click to the windows below;
  holding Alt (not AltGr) with the pointer over the window reveals the controls and takes clicks
  again, also for a drag started meanwhile, until released. Releasing Alt after using it on a
  floating window (a drag, the wheel, a click it revealed) opens no menu in the app in use.
  "Unlock floating windows" in the tray,
  available while any window lets clicks through, makes all of them take clicks again, and "Close
  all floating windows", available while any is open, closes them all as their own Close would. Windows
  reopen where they were, at their size and opacity, always taking clicks, at the next start or
  when the notes folder returns; one whose spot is now off every monitor moves onto the nearest. A
  locked vault, or another folder chosen, closes them at once, without forgetting them; a window
  whose image was deleted is forgotten.
- **A section in a post-it:** in the expanded card's reading view, a heading's context menu has
  "Open section as floating window", and Alt+dragging a heading out of the panel (as Alt+drag moves
  a post-it; a plain drag still selects text) opens the section at the cursor, the ghost showing
  that section alone.
  A note keeps one post-it: an open one shows the section instead (moved there when dragged). The
  post-it opens scrolled to the heading with the section, its parents and its own sections open and
  every other section folded; the rail reaches the rest. Its folds are its own, kept with the
  window, while whole-note post-its, the card and the editor share the note's. The title bar reads
  "Note › Section". It opens sized to its text, within the monitor's work area: wide enough for the
  heading on one line with a gutter's room after it, never narrower than a new post-it, and
  otherwise as wide as keeps the window a little taller than wide (1.2:1, up to 560 px); the height
  ends at the section's last line, folds included, a closing `---` left out. Any expanded post-it
  reading has the same "Fit to content" (`fitHeight` icon) among its title bar's hover actions. Editing edits the
  whole note from the heading, and reading returns to it. When
  the heading is renamed or deleted, the post-it shows the whole note with an amber notice and
  forgets the section.
- **Floating notes (post-its):** a note card's menu has "Open as floating window", outside editing a
  middle click on a closed card or any note's header toggles it, and dragging a note's header out of
  the panel opens a new post-it at the cursor (or moves and raises an already open one there). It opens
  the note for reading beside its card (or at the drop cursor), 300 by 320 logical px, cascading
  and limited to 8 together with floating images. While one shows the note, the item reads "Close
  floating window" and the card's header actions add a filled `pictureInPicture` that closes it.
  The window shares the floating image's topmost placement, capture exclusion, transparent
  `--space-2` gutter, hover hairline and shadow, opacity, click-through with Alt, tray items and
  reopening behavior. The sheet uses `--color-surface`, a 1 px `--color-line` border and
  `--radius-sm`. The note renders as in the panel, title included, inside `--space-2` by
  `--space-3` padding, which the text keeps from both edges even while it scrolls, scrolling with
  the wheel. The title bar shows the note name. On window hover, the pencil and Close appear on the
  right, after the text size while it is not 100%. With the pointer over the bar itself, or its
  opacity slider open, "Fit to content", "Open in panel", opacity and "Let clicks through" join
  them on their left, and the name slides right to reveal the collapse chevron on its left (also on
  keyboard focus), using the note list's transform and opacity transitions. While collapsed, the
  right-pointing chevron stays visible for expanding the note. Double-clicking the bar background also collapses or expands it. A collapsed post-it
  shows only the bar and resizes horizontally.
  Expanded reading reserves a bottom status bar on the note's own background, without a separator.
  Its counters appear while the pointer is anywhere over the post-it: characters, reading time and
  images, with words and speaking time added while hovering the counters themselves. A section
  post-it counts that section, including its heading and subsections; if the section is missing,
  it counts the whole note. Collapsing or editing hides the status bar.
  The opacity button opens a slider below the bar, expanding a collapsed note to make room. The
  slider goes from 15% to 100% in 5% steps. Pressing Esc, pressing outside the slider and its
  button, or moving the pointer off the window dismisses it. The wheel over the controls and
  Alt+wheel anywhere in the window also change opacity. The sheet and its title fade while the
  controls stay opaque. Dragging the title bar, or Alt+drag anywhere but its buttons, resize strips
  and menus (also while editing), moves the window. Dragging over the note selects its text, which stays in the app in use until a selection
  dragged out gives the post-it keyboard focus, so Ctrl+C copies it, kept out of clipboard history
  as in the panel; Escape gives focus back. Images, links and selected text do not drag out. Its
  edges and corners resize it freely, keeping each side of the sheet at least 96 logical px. A
  double click in the note body, or the pencil, edits the note in place, starting as in the panel
  where it was double-clicked (the pencil starts at the top): the window takes focus and the editor
  (live formatting, without spelling or note statistics, pasting and dropping images as the panel
  editor does) replaces the rendered note; a note edited
  elsewhere moves here once saved there, and a refusal shows "This note can't be edited right
  now." briefly. While editing, a filled accent pencil and Close stay visible without hover, with a
  quiet "Saving…" / "Saved" before them; the remaining controls appear on title-bar hover and
  "Let clicks through" hides. The pencil matches the panel editor and is labeled "End editing
  (Esc / Ctrl+E)". Only the title bar moves the window. A
  collapsed post-it expands to edit and stays expanded until reading again: the chevron is disabled
  and a bar double-click does nothing meanwhile. Clicking the active pencil, or pressing Esc or
  Ctrl+E, saves and returns to reading, giving focus back to the previous app; losing focus only
  saves. Close, and a close from outside, save
  first and stay open if that fails. "Open in panel" saves, leaves and opens the note expanded in
  the panel's editor. A save that finds the note changed shows "Changed elsewhere." with Reload and
  Keep mine above the editor, keeping the text and staying open until the choice succeeds; a
  failure shows its error below, to choose again. If the notes folder goes, the editor hides at once and
  "Waiting for the notes folder; your changes are kept." offers "Discard changes"; with nothing
  unsaved the window just goes, as others do. Ctrl+wheel, Ctrl+= and Ctrl+− (also while editing)
  size the text in 10% steps from 50% to 300%, kept with the window, over the text size in
  Preferences. Away from 100% the size shows in the title bar (`--font-size-sm`, `--color-muted`,
  tabular figures, tooltip naming these keys) just left of the pencil, where the controls the bar
  adds never move it; clicking it, Ctrl+0 outside the editor (where it makes a paragraph), or
  Ctrl+double-click while reading returns it to 100%. Links work as in the panel (see Rendered
  content): a note link expands its destination in the panel, and a web link opens in the preferred
  browser. Clicking a task or choosing "Focus
  floating note" in the panel's card menu gives the post-it keyboard focus for reading controls.
  Escape gives keyboard focus back. Local images in the reading view share the panel's floating
  image badges, image menu and middle click (see "Floating images"); an image's right click opens
  that menu instead of the note's. Images inside links and images in the editor have no floating
  image actions. A right click elsewhere outside the editor opens the note's card
  menu at the pointer, with the same items and rules but no shortcuts, and "Copy" first, above a
  separator, while text in the note is selected. A collapsed post-it first
  expands to make room, as for opacity, and
  moving the pointer off the window closes the menu. "Close floating window" closes the post-it as
  its Close does. Pin and Unpin act without opening the panel; the other items open it, which acts
  as from the card: Rename in its editor, Move with its picker, Archive and Delete with their
  notice and Undo, Add dates with its report. It follows edits and renames as they happen; a note
  moved or deleted outside its sight leaves only "This note was moved or deleted." in the middle of
  the sheet until it returns, and is forgotten at the next start.
- Code: inline code and blocks use the recessed `--color-bg` with `--radius-sm`; inline code has
  `--space-1` at each side; blocks have `--space-2` vertical and `--space-3` horizontal padding and a
  `--color-line` border. The editor frames code lines, fences included while visible, as one block.
- Mermaid diagrams (a ` ```mermaid ` fence) draw in the expanded note and in post-its, centered,
  at their natural size with text at the note's size (`--font-size-md`), never enlarged, scaled
  down only when wider than the note, and as tall as they need, on the note's own background. They
  use only neutral tokens, in both themes and redrawn when the theme changes: nodes `--color-bg`
  with `--color-muted` borders, lines and arrows `--color-muted`, text `--color-fg` in
  `--font-sans`, alternate fills `--color-selected`, groups and label backgrounds
  `--color-surface` with `--color-line` borders, and notes in the warning tints; no accent,
  shadows or gradients. While a diagram loads its fence shows nothing, and a redrawn note keeps
  each diagram's last height; after 1.5 s without a drawing the fence shows as code until the
  diagram is drawn. It stays code when it cannot be drawn or would be taller than 4096 px, and a
  note draws its first 20 diagrams and shows later ones as code. A diagram takes no clicks,
  selection or focus, and links inside it never open. Compact cards, the side preview, the reader
  view and the editor show the fence as code.
- Footnote references and labels are small raised text, references in accent; definitions are small
  muted text where they are written.
- GitHub alerts show the English kind names without icons. Note, Tip and Important use the accent.
  Warning and Caution use the danger color. The Obsidian `-` and `+` markers make the kind a fold
  control in reading, initially closed or open respectively. Text after a fold marker
  (`> [!NOTE]- Title`) replaces the kind name as the fold's title; after a bare marker, as on
  GitHub, the quote stays plain.
- `==Highlight==` uses the search-match colors in reading and editing. Colored text
  ([0021](decisions/0021-colored-text.md)) shows `[text]{.name}` in the palette color and
  `[text]{.bg-name}` on a tint of the other theme's value at 40%; the editor hides `[` and `]{…}`
  away from the cursor's line, as for links. A name outside the palette leaves the text uncolored.
  Obsidian's HTML colors keep their own hex value. Dollar-delimited equations
  render as inline or display math in reading. Under the Pandoc and Obsidian dollar rules,
  `$HOME/$USER` outside code is parsed as inline math. Escape the dollar signs as `\$` or use a
  code span to keep them literal. A malformed equation shows its TeX source.
- Task checkboxes toggle with a click or Space in expanded notes and post-its. They stay read-only
  in the side preview and compact cards. If the displayed version changed outside the view, a
  quiet "Changed elsewhere." notice appears and the note reloads.
- Links work in the expanded card, post-its and the Scratchpad (panel and floating), reading and
  editing; the side preview, compact cards and diagrams keep them inert. A web link opens in the
  destination chosen in Preferences → Browser: the system browser (default) or the built-in one,
  which from a post-it or the floating Scratchpad summons the panel on Browser with the page. Email
  links always open the mail handler.
- Links in reading: a click opens a web link in the preferred destination, and Ctrl+click,
  Shift+click and middle click in the other one. A click on a note link expands that note in the
  panel (from a post-it too), saving any open editor first; a missing note shows a quiet notice, and
  modified clicks leave note links alone. Tab reaches links in the expanded note.
- Links in editing: a click places the cursor. Ctrl+click opens a web link in the preferred
  destination or a note link as a click in reading does; Shift+click and middle click open a web
  link in the other destination. Alt+click stays for adding cursors. In the panel editor, type `[[`
  to find a note by title and insert a relative Markdown link.
- Link menu: right click, Shift+F10 / Menu on a focused link, or the same keys at the caret in an
  editor. Note links offer Open note and Copy link. Web links offer Open in browser (system) and Open
  here (built-in; Open in panel from a post-it or the floating Scratchpad), the preferred one first,
  then Copy link; email links, Open in browser and Copy link.
- Copy and cut in the panel put plain text on the clipboard, kept out of clipboard history (Win+V) and
  cloud clipboard, never cleared later. The web page copies as any browser does.

## Browser

- **Start:** Browser starts with a short hint and the field focused; switching tabs keeps the page and
  history.
- **Address controls:** the reader toggle sits inside the address field at its right end, with a
  compact lines-of-text icon, accented and pressed while reading. The clear button sits immediately
  before it, with space reserved for both controls. Back and Forward sit together without an extra gap
  between them, between the address field and the "+" action; their disabled states and keyboard
  shortcuts stay the same.
- **Context menu:** the page keeps only editing items and back/forward/reload, then, after a
  separator, "Capture visible area" and "Capture full page", also on a link, image or selection. They
  are disabled without the notes folder, while the page is unavailable or loading, in the reader view,
  under Preferences, and while a capture, save, note creation or folder choice is pending.
- **Captures:** each goes into a new note titled and sourced from the page. If the panel still shows
  that page in Browser when it is saved, and has not hidden it since, it returns to Notes with the note
  in the editor; otherwise nothing switches and a dismissible notice above the list names the note. A
  page too long for one image is clipped to its start, with a notice. On failure the page stays and
  the error line shows over its top.
- **Reader view:** replaces the page under the same bars with its article in the reading styles: the
  title as header, then text, headings, lists, quotes, code and tables, with its own scroll and no
  images. The toggle is disabled while reading the page; a failure says "No article text was found on
  this page." under the top bar. Links open in the page; "+" saves the whole article. The toggle,
  back/forward, opening a page, switching tabs or Preferences return to the page.
- **Permission requests:** a site asking for the location, camera, microphone or clipboard gets a
  `Notice` over the top of the page, under the address bar, on the panel background with a line below:
  the kind's icon (map pin, camera, microphone, clipboard), "example.com wants to use your location."
  and, when a frame of another origin of the site asked, a muted line naming it; then neutral Block and
  Allow, neither primary. The page is cut out behind it. Focus stays where it was, and the panel stays
  open until an answer; Notes, Preferences, the reader view, closing the panel or leaving the page deny
  it without remembering. Requests show one at a time; each answer is remembered for the site.

## Preferences

The gear opens a third view with quiet General, Appearance, Browser, Shortcuts, Trash and About section
buttons, wrapping when narrow. The page stays loaded but hidden. The gear or Esc returns to the
previous tab; either tab also leaves, and the global shortcut returns to Notes and search. Sections
scroll inside the panel with the same insets, tokens and neutral buttons, and no heading repeating the
tab label.

- **Missing dates:** a note menu offers "Add missing dates" only when a valid frontmatter creation
  or modification date is absent; it runs for that note immediately. Folder header menus offer the
  same action for their subtree. General shows the missing-date count beside frontmatter recording
  and, when nonzero, the action for the whole notes folder. Both bulk actions confirm a freshly read
  count, preserving valid dates and skipping active editors. A short result reports updated notes,
  adding skipped editors and conflicts only when nonzero (a dismissible list notice or nearby status
  in General). The list notice is green with a check when nothing was skipped or conflicted, amber
  with an alert otherwise.
- **General:** Spaces, note order, date grouping, relative dates, "Fold other sections when opening
  one" (off by default, with a hint), frontmatter date recording,
  closed note preview (`Off`, `Hover or focus` default, or `Alt + hover or focus` where mouse hover
  also works unfocused),
  "Web suggestions while searching notes" (off by default, with a hint that typed searches go to the
  provider), "Esc also clears the search" (off by default), "Check spelling" (on by default, with the languages found and where Windows adds more),
  panel side, "Switch tabs with the mouse wheel" (`Off`, `Shift + wheel` default, or `On`; works over
  the top bar even when unfocused) and "Start with Windows". Side and startup mirror the tray, also
  while open; startup is read from Windows, disabled until read, and keeps showing the actual state
  after a failure.
- **Spaces:** a hint (each space is a notes folder; Notes shows the active one, the Scratchpad is
  saved in the primary one) and a second one on vaults (a space's folder inside a Cryptomator vault
  takes its `vault.cryptomator` file, and Unlock opens a locked vault in Cryptomator), then one row
  per space between lines: its name in a field (renamed on
  Enter or leaving it; blank keeps the old name), quiet Move up, Move down and Remove; "Primary" and
  "Active" tags in the selected style; the folder path; for the active space, the unavailable notice
  and Unlock; the vault file, when chosen. Actions: Choose folder (active space only), Make primary,
  Choose vault (optional) and Clear for the vault. Add space below picks a folder and adds it last without switching (a folder that is already a space, or a copy of one carrying its `.docdock/folder-id`, says "This folder is already a space."); with
  no space yet, the hint and Choose folder instead. Remove is disabled for the active and primary
  spaces (its tooltip says why) and asks first, saying the folder and notes stay. Make primary moves the space
  first in the order, where Move down can still take it. It asks only when the current or new
  primary may already hold a Scratchpad file, saying each space keeps its own and the Scratchpad will
  show the new one's text, naming each space with its folder path and saying which one is
  unavailable; nothing is moved or overwritten.
- **Vault file:** per space, its path when chosen, with Choose vault (optional) (filtered to
  `.cryptomator`) and Clear. Unlock opens it in its app, where Cryptomator handles authentication, including Windows
  Hello. A missing file shows a nearby error asking to choose it again. The folder returns without
  another action once unlocked.
- **Appearance:** System, Light and Dark radio buttons, applied at once. "Color schemes": a hint,
  then "Light theme" and "Dark theme" fields that filter the bundled base16 schemes of that kind
  ("DocDock" first, each with a strip of its background, text and six accents), "Imported schemes"
  with a remove button each when any, then "Import base16 scheme…" (an imported scheme takes the
  theme it suits; a file that is not one shows a red line) and "Use DocDock's colors". Note text: a hint that it
  changes only notes (cards, post-its, the preview, the editor), "Text font" and "Code font" fields
  listing the default, the suggested families and the installed ones, each in its own font and
  filtered as typed, then "Text size" radio buttons (Small, Default, Large, Larger: 12, 13, 15 and
  17 px of body text, its spacing scaled along; in the panel Ctrl+= and Ctrl+− step through them and
  Ctrl+0 outside the editor returns to Default) and "Restore default text"; all applied at once, a
  post-it's own zoom on top. "Text colors": a hint with the syntax, "Adjust the other theme
  automatically" (checked; choosing one theme's value sets the other's to the same hue at the mirrored
  CIELAB tone, 120 − L*, as Material pairs text roles 40 ↔ 80), then a borderless table headed Name,
  Light theme and Dark theme, one row per palette color (a sample "Aa", its name, its light and dark
  value as color fields, a remove button), an amber line
  under a color that reads below 4.5:1 on the page in either theme, a red one under a refused name,
  then "Add color" and "Restore default colors", and "Write colors as HTML, for Obsidian". Then the
  panel width, how to resize it and a reset.
- **Browser:** where web links in notes open, System browser (default) or Built-in browser, with a
  hint that Ctrl+click, Shift+click or middle click opens the other one and that a click while
  editing places the cursor. Then the search provider (DuckDuckGo by default; Custom reveals a URL
  field and Save, and an invalid URL shows a hint and searches in DuckDuckGo). Then Allowed sites with Remove, a hint on the
  subdomain scope and, when empty, how to add one with the shield. Then site permissions in the same
  rows: the site and, muted below, "Location · Allowed", with Remove; the hint says answers cover
  subdomains and removing asks again, and the empty list says a bar above the page asks.
- **Shortcuts:** the activation shortcut in a field-like box with Change. Recording: the box asks for
  a combination and shows held modifiers, the button becomes Cancel, current shortcuts stand aside, and
  the next non-modifier key ends it, shown as the layout gives it (A for AZERTY's Q key). Esc, Tab,
  leaving or hiding the panel, or 30 seconds cancel. A refused combination (no Ctrl, Alt or Win;
  Ctrl+Alt with a letter or digit, which is AltGr on layouts such as ABNT2; a key other than a letter,
  digit, F1–F24, arrow, Space or navigation key) or one taken by another app keeps the previous one and
  says why in the danger color. If the saved one fails at startup, the default is used and a
  dismissible notice under the top bar names both. Below, the same key list as the Ctrl+/ sheet.
- **Shortcut sheet:** Ctrl+/ anywhere in Notes opens a quiet, scrollable dialog with surface and line
  tokens, anchored at the top of the panel within the existing horizontal frame, with no shadow.
  Its height is limited to the panel, with internal scrolling and a `--color-scrim` backdrop. Focus
  stays inside; Esc, Ctrl+/ or close restores the previous focus, including the editor cursor. Opening focuses the search field and clears its previous query. The
  sheet and Preferences key list filter keys and translated descriptions as typed, ignoring case
  and accents. Sections without matches disappear; no matches shows a muted message.
- **Trash:** a muted paragraph says items the Recycle Bin cannot take stay 30 days inside the notes
  folder (encrypted in a vault) and synced with it. Rows newest first: the name and, muted below, its
  folder ("Notes folder" for the root) and relative deletion date (full date on hover), with Restore,
  which says "Restored as path." since a taken name gets a free one. "Empty trash" (danger) asks with
  the item count, confirmed by "Delete for good", the only permanent action and so the only question.
  Empty: "The trash is empty."; folder away: the trash appears when it is back. An entry that cannot
  be identified shows "Unrecognized item" without Restore. Restoring a note brings back the attachments
  that followed it; one whose name is now taken, or that cannot move, stays, and an error line counts
  and names them ("This attachment could not return…" or "These 2 attachments could not return…"). Such files
  show as one row named after the first of them, dated from that restore, and Restore brings them
  all. The
  trash never shows in the list.
- **Unused attachments**, under its own heading below the trash: each row has a filename, its
  folder and a lazy thumbnail for an image or a file icon for other types. Select individual files
  or all of them with checkboxes. Send to bin uses the same bin and fallback as Trash. The empty
  state reads "No unused attachments." Files appear when the notes folder is available. See the
  [candidate and reference rules](ARCHITECTURE.md#unused-attachments).
- **About:** the installed version, live update status and last successful check. Check now starts a
  check; development builds say updates are disabled. A verified download shows Restart to update and
  changes the tray tooltip to the restart action. Nothing moves the panel or focus.
- **Tray updates:** a ready download, or one whose install failed, shows the enabled "Update
  available — restart" action. Otherwise,
  the item shows disabled "Up to date: version X.Y.Z" after a successful check or in development
  builds, disabled "Checking for updates…" during a check or download, or enabled "Check for updates"
  before the first check or after a check or download failure. Clicking the latter starts a
  new check. Labels follow the app language.

## Tweak window

Development builds only: a small Tweak button at the bottom of the panel opens an ordinary resizable
window that can stay on another monitor while the panel behaves as in production. Every change applies
live to the panel, even hidden, in both color schemes. A look becomes the identity only when the user
applies its export, a set of unified diffs for the source files.

- **Layout:** options scroll beside an always-visible WCAG AA/AAA contrast table, stacked in narrow
  windows. Collapsible groups: typography, colors, layout, CSS transitions, slides, edge handle, tab
  shape, presets and export.
- **Numbers:** apply on input, with bounded steppers and Up/Down; Shift multiplies the step by ten.
- **Colors:** HSB by default, a swatch beside the CSS/hex field and alpha; untouched source spellings
  stay unchanged.
- **Fonts:** each font token has a filtering combobox: curated stacks, then installed families, each
  with a sans-serif or monospace fallback.
- **Slides:** duration and `cubic-bezier` curve for the panel and the handle, with presets (overshooting
  `back` curves included), four numbers and a draggable curve editor; a slide reads its motion when it
  starts.
- **Edge handle:** activation height (100–1000% of the tab), reveal radius (10–1000%) and rush speed
  (500–20000 logical pixels per second).
- **Tab shape:** depth (4–64), height (40–400) and curve height (at most half the height), applied at
  the next cursor poll; the wordmark length (10–300) is UI-only.
- **Presets:** named sets for A/B switching; rename, delete or overwrite, the last two with inline
  confirmation. Reset restores the source values. The window remembers its state across restarts.
- **Limit:** the page window uses a fixed bar offset in Rust, so another bar size needs a code change.
