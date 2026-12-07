<script lang="ts">
import { onMount, tick, untrack } from "svelte";
import "../../ui/suggestions.css";
import { cubicOut } from "svelte/easing";
import { dateTime, errorText, t } from "../../i18n";
import {
  type ActiveFolder,
  type CaptureChoice,
  clipboardWrite,
  floatingClosePath,
  floatingDragEnd,
  floatingDragStart,
  floatingEditCurrent,
  floatingEditing,
  floatingFinishEdits,
  floatingFocusNote,
  floatingList,
  floatingOpenNote,
  floatingPanelEdit,
  floatingPanelReleased,
  floatingReleaseEdits,
  type Leftover,
  type LinkDestination,
  type Listing,
  type Note,
  type NoteRequest,
  type NotesChanges,
  notesArchive,
  notesBackfillDates,
  notesChoose,
  notesCollapsedGroups,
  notesCreateFolder,
  notesCreateWithImage,
  notesDelete,
  notesDeleteFolder,
  notesFolder,
  notesFolders,
  notesFolderToken,
  notesLeftovers,
  notesLinkTexts,
  notesList,
  notesMissingDates,
  notesMove,
  notesMoveFolder,
  notesOpen,
  notesPasteImage,
  notesPasteTarget,
  notesReferrers,
  notesRename,
  notesRestore,
  notesReveal,
  notesRewrite,
  notesRewriteLinks,
  notesRewriteUnedited,
  notesSave,
  notesSearchOtherSpaces,
  notesSendPending,
  notesSetGroupCollapsed,
  notesTexts,
  notesTrashRestore,
  notesTrust,
  notesUnarchive,
  notesUndoDelete,
  type OpenNote,
  onFloatingEditing,
  onFloatingPaths,
  onFloatingReleasePanelEdit,
  onNotesChanged,
  onPanelDragCancel,
  onPanelHidden,
  onPanelSearch,
  onSpaceCacheGone,
  onWebCapture,
  openExternal,
  type PageArticle,
  type Pinned,
  panelActivate,
  panelClose,
  pinnedAdd,
  pinnedList,
  pinnedMove,
  pinnedRemove,
  pinnedRestore,
  pinnedSetCollapsed,
  type Referrer,
  type Removal,
  type SaveResult,
  spacesCached,
  spacesSwitch,
  webAddresses,
  webCapture,
  webCaptureShown,
  webOfferCapture,
  webOpen,
  webOverlay,
  webSearchUrl,
  webSelection,
  webSetVisible,
  webSuggestions,
} from "../../ipc";
import Button from "../../ui/Button.svelte";
import ClearSearchButton from "../../ui/ClearSearchButton.svelte";
import ConfirmDialog from "../../ui/ConfirmDialog.svelte";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import Menu from "../../ui/Menu.svelte";
import Notice from "../../ui/Notice.svelte";
import {
  clearsSearch,
  clearsSearchOutsideField,
  searchClearInEditable,
} from "../../ui/search-clear";
import TextField from "../../ui/TextField.svelte";
import { normalizePath, openFloating } from "../floating/detach";
import { imagePreview } from "../image-preview/preview";
import { preferredDestination } from "../preferences/link-destination-store";
import { escapeClearsSearch, loadEscapeClearsSearch } from "../preferences/search-clear-store";
import UnlockVault from "../preferences/UnlockVault.svelte";
import { loadVault } from "../preferences/vault-store";
import { taskPreferences } from "../tasks/preferences-store";
import {
  appendLine,
  type ListedTask,
  lineAt,
  localDay,
  TASKS_INBOX,
  type TaskOutcome,
  type TaskSource,
  taskLine,
} from "../tasks/source";
import {
  canComplete,
  completeTask,
  parseTasks,
  type TaskChanges,
  type TaskFormat,
  updateTask,
} from "../tasks/tasks";
import Permission from "../web/Permission.svelte";
import Reader from "../web/Reader.svelte";
import Shield from "../web/Shield.svelte";
import {
  barDefault,
  downOpensHistory,
  historyEntries,
  LatestQuery,
  type WebEntry,
  webEntries,
  webQuery,
} from "../web/suggestions";
import { archivePath, isArchived, isArchiveFolder, unarchivePath } from "./archive";
import type { AutosaveState } from "./autosave";
import { backfillNotice } from "./backfill";
import CardView from "./Card.svelte";
import { dragSlot } from "./drag";
import { createWork } from "./drain";
import {
  appended,
  bringsContent,
  checkImageSize,
  type Dropped,
  droppedContent,
  imagesBlock,
} from "./drop";
import Editor from "./Editor.svelte";
import type { EditorLink } from "./editor-links";
import { foldChoice } from "./fold-store";
import { folderAction, folderNotice, staleNotice } from "./folder-state";
import { seedDates } from "./frontmatter-dates";
import {
  type DateGroup,
  dateHeadings,
  type FolderGroup,
  folderBreadcrumb,
  folderOf,
  insideFolder,
} from "./grouping";
import Highlight from "./Highlight.svelte";
import { type InboundRewrite, inboundChanges, movedName, revertedInbound } from "./inbound";
import {
  linkAction,
  linkDestination,
  linkMenuKey,
  menuDestinations,
  systemLink,
} from "./link-actions";
import { type LinkMove, type LinkRewrite, movedLinks, notePath, revertedLinks } from "./links";
import {
  arrowScroll,
  buildList,
  type Card,
  deeper,
  defaultKey,
  enter,
  entryKey,
  escapeAction,
  folderLabels,
  holdsTitle,
  isMissing,
  isUntitled,
  jumpSection,
  keptNote,
  type Level,
  MADE_NAME,
  move,
  movedFolderPath,
  movedPath,
  nameRoom,
  navKeys,
  noteFileName,
  type Row,
  renamedPath,
  revealScroll,
  rows,
  shallower,
  TYPED_NAME,
  withinFolder,
} from "./list";
import {
  listingState,
  renamedKnown,
  settledRead,
  shownPinned,
  unreadKnown,
  withoutRemoved,
} from "./listing";
import MovePicker from "./MovePicker.svelte";
import { repairTags, retitle, taskMarkerOffset, toggleTask } from "./markdown";
import NoteMenu, { type NoteMenuAction } from "./NoteMenu.svelte";
import NoteOrder from "./NoteOrder.svelte";
import { orderHits } from "./order";
import { grouping, loadNoteOrder, noteOrder, recordFrontmatterDates } from "./order-store";
import {
  matchOtherSpaces,
  type OtherMatch,
  type OtherResults,
  openOtherMatch,
  otherKey,
} from "./other-spaces";
import { articleNote, pageNote } from "./page";
import { loadNotePreviewMode, notePreviewMode } from "./preview-mode-store";
import {
  activeFilters,
  applyCompletion,
  clearFilters,
  completionChoices,
  completionToken,
  creationContent,
  creationText,
  foldTag,
  hasActiveFilters,
  hasPresets,
  isPresets,
  noteSuggestionQuery,
  queryCompletion,
  setDateFilter,
  taggedCreation,
  toggleFilterToken,
} from "./query";
import { datePresets } from "./query-date";
import { revealTarget } from "./reading-folds";
import type { EditStart } from "./reading-position";
import { noteName } from "./render";
import SpaceSwitcher from "./SpaceSwitcher.svelte";
import {
  FolderIndex,
  folderTags,
  forgetEntries,
  indexSize,
  isPinnedList,
  renameEntries,
  type SearchIndex,
  search,
} from "./search";
import { loadNoteSearchSuggestions, noteSearchSuggestions } from "./search-suggestions-store";
import { SpaceCache } from "./space-cache";
import { opensSwitcher, spaceAtKey, switcherShown } from "./spaces";
import { loadSpaces, spaces } from "./spaces-store";

let {
  browser = false,
  pageUrl = "",
  canGoBack = false,
  canGoForward = false,
  readerDisabled = true,
  onback,
  onforward,
  onreader,
  inactive = false,
  article = $bindable(null),
  beforeChoose,
  afterChoose,
  onfolderchange,
  shortcutOpen,
}: {
  browser?: boolean;
  pageUrl?: string;
  canGoBack?: boolean;
  canGoForward?: boolean;
  readerDisabled?: boolean;
  onback: () => void;
  onforward: () => void;
  onreader: () => void;
  inactive?: boolean;
  /** The reader view's article, shown instead of the page while set. */
  article?: PageArticle | null;
  beforeChoose?: () => Promise<boolean>;
  afterChoose?: () => void;
  onfolderchange?: () => void | Promise<void>;
  shortcutOpen?: () => boolean;
} = $props();

let movePicker: MovePicker;

let folder = $state<ActiveFolder | null>(null);
/** The folder choices counted for the folder last read (`ActiveFolder`). */
let latestChoices = -1;
function chosen(): number {
  return latestChoices;
}
function setChoices(choices: number) {
  latestChoices = choices;
  // Fold state read for another folder must not reach this one.
  foldChoice(choices);
}
/** The panel's work under way, which a folder or space switch drains first (`changeFolder`). */
const work = createWork();
/** What an action begins on: the folder choices its commands pass, which Rust refuses once another
 * folder or space was chosen (the backstop of the drain, `work`). */
type Issued = { chosen: number };
function issue(): Issued {
  return { chosen: chosen() };
}
/** The folder can be read; otherwise the list holds no note, except an editor's unsaved text. */
const ready = $derived(folder?.state === "available");
/**
 * The listed notes, and the known ones in subfolders the last listing could not read: they are kept as
 * they were, never taken for deleted.
 */
let notes = $state<Note[]>([]);
/** The last listing as read: what it left out of a skipped folder is unread, not gone. */
let listing = $state.raw<Listing>({ notes: [], skipped: [] });
/**
 * The notice naming the skipped folders, or only its icon in the bar. Remembered until the app quits,
 * so a refresh never brings back what the user put away.
 */
let skippedOpen = $state(true);
/** Keeps keyboard focus on the control that replaces the one just pressed. */
async function showSkipped(open: boolean) {
  const focused = !!document.activeElement?.closest(".skipped, .skipped-toggle");
  skippedOpen = open;
  await tick();
  if (focused)
    document
      .querySelector<HTMLElement>(open ? ".skipped button" : ".skipped-toggle button")
      ?.focus();
}
let folders = $state<string[]>([]);
/** The folder shown was listed since the list was last forgotten, so an empty list means no notes. */
let listed = $state(false);
let error = $state("");
let editing = $state(false);
/** The side preview of thumbnails and any closed markdown note in the list. */
const preview = imagePreview(selectedClosedCard);
// It belongs to reading the list: editing, Browser and Preferences dismiss it.
$effect(() => {
  if (editing || browser || inactive) preview.dismiss();
});
$effect(() => {
  preview.setNoteMode($notePreviewMode ?? "hover");
});
$effect(() => {
  preview.setDragging(draggingNote !== null || dragged !== null);
});
let query = $state("");
let noteSearchTyped = $state(false);
let completionCaret = $state<number | null>(null);
let completionDismissed = $state(false);
let completionSelection = $state(0);
function updateCompletion(event: Event) {
  const input = event.target;
  if (!(input instanceof HTMLInputElement)) return;
  completionCaret = input.selectionStart === input.selectionEnd ? input.selectionStart : null;
  completionSelection = 0;
  completionDismissed = false;
}
function dateLabel(value: string): string {
  switch (value) {
    case "today":
      return t("notes.dateToday");
    case "7d":
      return t("notes.date7d");
    case "month":
      return t("notes.dateMonth");
    default:
      return t("notes.dateLastMonth");
  }
}
async function acceptCompletion(tag: string) {
  if (!completionContext) return;
  const result = applyCompletion(query, completionContext, tag);
  query = result.text;
  completionDismissed = true;
  selection = "";
  await tick();
  bar()?.focus();
  bar()?.setSelectionRange(result.caret, result.caret);
}
let address = $state("");
let addressEditing = $state(false);
let showingHistory = $state(false);
let history = $state<string[]>([]);
let remote = $state<string[]>([]);
let suggestionsElement = $state<HTMLElement>();
let permissionElement = $state<HTMLElement>();
let webErrorElement = $state<HTMLElement>();
const latest = new LatestQuery();
$effect(() => {
  void browser;
  showingHistory = false;
});
$effect(() => {
  if (inactive || browser) noteSearchTyped = false;
});
const inputQuery = $derived(browser ? address : query);
const intent = $derived(webQuery(inputQuery, browser));
const noteWebQuery = $derived(
  intent === null && noteSearchTyped && !inactive && !editing
    ? noteSuggestionQuery(query, $noteSearchSuggestions === true)
    : null,
);
// In Notes, `#tag` and `date:` filters are not web text: only free text is offered to the web.
const webItems = $derived(
  webEntries(
    noteWebQuery ?? (browser || intent !== null ? inputQuery : creationText(query)),
    browser,
    history,
    remote,
    noteWebQuery !== null,
  ),
);
$effect(() => {
  if (browser && !addressEditing) address = pageUrl;
});
$effect(() => {
  const text = intent ?? noteWebQuery;
  // Restart the note debounce even when an edit only changes the filter tokens.
  if (intent === null && text !== null) void query;
  const revision = latest.next();
  remote = [];
  if (inactive) return;
  if (showingHistory || text === null || text.length < 2 || (browser && !addressEditing)) return;
  const timer = setTimeout(
    () => {
      void webSuggestions(text)
        .then((items) => {
          if (latest.accepts(revision)) remote = items;
        })
        .catch(() => {});
    },
    intent === null ? 300 : 180,
  );
  return () => {
    clearTimeout(timer);
    latest.next();
  };
});
$effect(() => {
  void pageUrl;
  void browser;
  void webAddresses()
    .then((items) => {
      history = items;
    })
    .catch(() => {});
});
$effect(() => {
  // Both float from the top of the page: the cutout is the taller one.
  // The error line sits at the top of the page too, so a failure there is never under it.
  const elements = browser
    ? [addressEditing ? suggestionsElement : undefined, permissionElement, webErrorElement].filter(
        (element): element is HTMLElement => !!element,
      )
    : [];
  if (!elements.length) {
    void webOverlay(0);
    return;
  }
  const observer = new ResizeObserver(() => {
    const heights = elements.map((element) => element.getBoundingClientRect().height);
    void webOverlay(Math.ceil(Math.max(...heights)));
  });
  for (const element of elements) observer.observe(element);
  return () => {
    observer.disconnect();
    void webOverlay(0);
  };
});
async function activateWeb(entry: WebEntry) {
  showingHistory = false;
  if (entry.kind === "intent") {
    query = `? ${entry.text}`;
    selection = "";
    bar()?.focus();
    return;
  }
  try {
    if (await openPage(entry.url ?? (await webSearchUrl(entry.text)))) {
      addressEditing = false;
      selection = "";
    }
  } catch (e) {
    error = errorText(e);
  }
}
function webLabel(entry: WebEntry): string {
  return t(entry.kind === "open" ? "web.openAddress" : "web.search", { text: entry.text });
}
let leftovers = $state<Leftover[]>([]);
let pinned = $state<Pinned>({ version: "", items: [], restorable: false });
/** Path of the one expanded card, or "". Kept until collapsed or another card expands. */
let expanded = $state("");
/** A link can reveal a card hidden by the current search or a collapsed group. */
let followed = $state<{ path: string; query: string }>();
const linkedCard = $derived(
  followed?.path === expanded && followed.query === query ? expanded : "",
);
/** Chosen with the arrows or the mouse; "" means the default for the query. */
let selection = $state("");
/** Raw text of the notes shown as preview or expanded. */
let contents = $state<Record<string, OpenNote>>({});

// One card edits at a time, in place: the editor replaces the expanded card's content.
/** The note being edited; while editing it is also the expanded card. */
let selected = $state("");
/** Version of the edited note, to tell a real change from a reread of the same bytes. */
let version = "";
let opened = $state<OpenNote | null>(null);
let saveStatus = $state<AutosaveState>("saved");
let editor = $state<Editor>();
let leaving: Promise<boolean> | null = null;
/** A claim or release must finish before a later one can replace it. */
let panelClaim = Promise.resolve(true);
function claimPanelEdit(path: string | null) {
  panelClaim = panelClaim.catch(() => false).then(() => floatingPanelEdit(path));
  return panelClaim;
}
async function releasePanelEdit() {
  try {
    await claimPanelEdit(null);
  } catch (e) {
    error = errorText(e);
  }
}
async function reclaimPanelEdit(path: string): Promise<boolean> {
  try {
    const claimed = await claimPanelEdit(path);
    if (!editing || selected !== path) return false;
    if (!claimed) error = t("floating.transferFailed");
    return claimed;
  } catch (e) {
    if (editing && selected === path) error = errorText(e);
    return false;
  }
}
/** The note the editor last left, under the name it left with: leaving may rename it. */
let leftPath = "";
/** Refuse exit during content operations; the user can retry after they finish. */
export async function prepareExit(): Promise<boolean> {
  if (
    choosing ||
    datesBusy ||
    savingPage ||
    capturing ||
    creating ||
    opening ||
    movingPath ||
    movingFolder ||
    deletingPath ||
    deletingFolder
  ) {
    error = t("notes.exitBusy");
    return false;
  }
  return leaveEditor();
}
export function leaveEditor(): Promise<boolean> {
  if (leaving) return leaving;
  if (!editing) {
    if (opening) opening.cancelled = true;
    return Promise.resolve(true);
  }
  leaving = (async () => {
    // An editor that never mounted, as when Browser came back while the note was read, holds no
    // edits: leaving must not depend on it.
    if (!editor) {
      leftPath = selected;
      selected = "";
      editing = false;
      await releasePanelEdit();
      return true;
    }
    // A title being typed is renamed first, while the editor still holds the note.
    const field = document.activeElement;
    if (field instanceof HTMLInputElement && field.closest(".card.editing .rename")) field.blur();
    await renamingTask;
    // An untitled note takes its name from what it shows, while the editor still holds it.
    const named = editor && isUntitled(selected) ? noteName(editor.text()) : null;
    if (named) await rename(named.title, named.frontmatter ? "frontmatter" : "content");
    const note = await editor?.finish(repairTags);
    if (!note) return false;
    contents[selected] = note;
    leftPath = selected;
    selected = "";
    opened = note;
    version = note.version;
    editing = false;
    await releasePanelEdit();
    return true;
  })().finally(() => {
    leaving = null;
  });
  return leaving;
}
/** Keep a cancelled open in flight until it has released the claim. */
let opening: { path: string; cancelled: boolean } | null = null;
let releaseRequests = 0;
/** Where the next editor starts, from a double click on the reading view. */
let editStartAt = $state<EditStart>();
/** `since`: the `generation` the request was made on, if before; a newer one drops it. */
async function edit(path: string, start?: EditStart, since = generation) {
  // A note going to the Recycle Bin must not take edits that neither it nor Undo would keep.
  if (
    editing ||
    opening ||
    leaving ||
    releaseRequests ||
    choosing ||
    since !== generation ||
    path === deletingPath ||
    path === movingPath ||
    inDeletingFolder(path) ||
    inMovingFolder(path)
  )
    return;
  const pending = { path, cancelled: false };
  opening = pending;
  const stale = () => pending.cancelled || choosing || since !== generation;
  let kept = false;
  try {
    error = "";
    if (!(await claimPanelEdit(path))) {
      if (!stale()) error = t("floating.transferFailed");
      return;
    }
    if (stale()) return;
    const note = await notesOpen(path);
    // A folder change or rename since the read: the note may belong to another folder now, or
    // saving under the old path would bring the renamed file back.
    if (stale()) return;
    contents[path] = note;
    opened = note;
    version = note.version;
    selected = path;
    expanded = path;
    editStartAt = start;
    editing = true;
    kept = true;
    noteSearchTyped = false;
  } catch (e) {
    if (!stale()) error = errorText(e);
  } finally {
    if (!kept) await releasePanelEdit();
    opening = null;
  }
}
/**
 * Leaving by keyboard (Esc or Ctrl+E): the card stays expanded and the list takes focus, so the
 * next Esc reaches the list rules instead of closing the panel.
 */
async function leaveByKeyboard() {
  if (!(await leaveEditor())) return;
  await tick();
  const focused = document.activeElement;
  if (focused && focused !== document.body) return;
  list?.focus({ preventScroll: true });
}
/**
 * A mouse click leaves focus on an untabbable button inside the list. The list keys then move the
 * selection, but the button would keep focus and turn on its keyboard focus ring, so the list takes
 * focus back. Handlers that moved focus elsewhere (the editor) are left alone.
 */
function returnFocus(event: MouseEvent) {
  const focused = document.activeElement;
  if (event.detail === 0 || !(focused instanceof HTMLButtonElement) || focused.tabIndex >= 0)
    return;
  if (list?.contains(focused)) list.focus({ preventScroll: true });
}
const saveText = $derived(
  saveStatus === "saved"
    ? t("editor.saved")
    : saveStatus === "saving" || saveStatus === "pending"
      ? t("editor.saving")
      : "",
);

/**
 * Bumped by every action that replaces what is shown: choosing a folder or renaming the open note. A
 * read that started before the bump answers for an old folder or note and is dropped.
 */
let generation = 0;

// Search: the index follows the listing, one sync at a time, and starts over with each folder.
const folderIndex = new FolderIndex(notesTexts);
let indexVersion = $state(0);
const completionContext = $derived(
  !browser && !inactive && intent === null && !completionDismissed && completionCaret !== null
    ? queryCompletion(query, completionCaret)
    : null,
);
const completionItems = $derived.by(() => {
  void indexVersion;
  const prefix = completionContext?.prefix.toLowerCase() ?? "";
  const values =
    ready && completionContext
      ? completionContext.kind === "date"
        ? datePresets.filter((preset) => preset.startsWith(prefix))
        : completionContext.kind === "is"
          ? isPresets.filter((preset) => preset.startsWith(prefix))
          : completionContext.kind === "has"
            ? hasPresets.filter((preset) => preset.startsWith(prefix))
            : folderTags(folderIndex.index, completionContext.prefix)
      : [];
  return completionContext ? completionChoices(query, completionContext, values) : [];
});

let filterMenu = $state<Menu>();
let filterTrigger = $state<HTMLButtonElement>();
let filterMenuOpen = $state(false);
let closeFilterOnClick = false;
const filters = $derived(activeFilters(query));
const filtersActive = $derived(hasActiveFilters(query));
const filterTags = $derived.by(() => {
  void indexVersion;
  return ready ? folderTags(folderIndex.index, "").slice(0, 30) : [];
});

function applyFilter(next: string) {
  query = next;
  selection = "";
  completionDismissed = true;
  preview.dismiss();
  void leaveEditor();
}

function openFilterMenu(last = false) {
  if (!filterTrigger || !filterMenu) return;
  const box = filterTrigger.getBoundingClientRect();
  filterMenu.show({ last, at: { x: box.left, y: box.bottom }, from: filterTrigger });
}

function selectedClosedCard(): HTMLElement | null {
  if (!list || !document.hasFocus() || editing || browser || inactive || !active) return null;
  const focused = document.activeElement;
  if (focused !== list && focused !== bar()) return null;
  return list.querySelector<HTMLElement>(
    `.card.line[data-note][data-path="${CSS.escape(active)}"]`,
  );
}

function syncNotePreview() {
  void tick().then(() => {
    preview.selectNote(selectedClosedCard());
  });
}

async function sync(list: Note[], retained: Note[] = []): Promise<void> {
  await folderIndex.sync(list, retained);
  indexVersion++;
}

/** Renames and deletes applied to the known notes; a listing read across one is read again. */
let knownChanges = 0;

/**
 * Forgets a note or folder the app deleted. A skipped folder would otherwise keep it, since deleting
 * works where listing does not.
 */
function forgetRemoved(path: string) {
  knownChanges++;
  notes = withoutRemoved(notes, path);
  void folderIndex.edit((index) => forgetEntries(index, path)).then(() => indexVersion++);
}

const results = $derived.by(() => {
  void indexVersion;
  return search(
    folderIndex.index,
    query,
    new Date(groupingDay),
    completionItems.length ? completionContext : null,
  );
});
/** The query whose archived matches the footer showed; another query hides them again. */
let archivedShownFor = $state<string | null>(null);
const pinnedNotes = $derived(
  new Set(pinned.items.filter((item) => item.kind === "note").map((item) => item.target)),
);
/** Archived matches the footer offers: pinned ones always show, in Pinned. */
const archivedHidden = $derived(
  archivedShownFor === query ? [] : results.archived.filter((hit) => !pinnedNotes.has(hit.path)),
);
const shownHits = $derived.by(() => {
  const hidden = new Set(archivedHidden.map((hit) => hit.path));
  return [...results.hits, ...results.archived.filter((hit) => !hidden.has(hit.path))];
});
const archivedFooter = $derived(
  ready && intent === null && query.trim() !== "" && archivedHidden.length > 0,
);
const archivedLabel = (count: number) =>
  t(count === 1 ? "list.archivedOne" : "list.archived", { count });
function showArchived() {
  archivedShownFor = query;
  selection = archivedHidden[0]?.path ?? selection;
}

/** Cross-space search (decision 0017): offered under a search once another space exists. */
const otherFooter = $derived(
  !browser && ready && intent === null && query.trim() !== "" && switcherShown($spaces),
);
/** The query being searched in the other spaces, while their notes are read. */
let otherSearching = $state<string | null>(null);
/** Matches of the last cross-space search; stale, and dropped, once the query changes. */
let otherResults = $state.raw<OtherResults | null>(null);
$effect(() => {
  if (otherResults && otherResults.query !== query) otherResults = null;
});
const otherMatches = $derived(otherResults?.groups.flatMap((group) => group.matches) ?? []);
const otherKeys = $derived(
  !otherFooter ? [] : otherResults ? otherMatches.map(otherKey) : ["other-spaces"],
);
const reasonText = {
  unavailable: "otherSpaces.unavailable",
  missing: "otherSpaces.missing",
  unrecognized: "otherSpaces.unrecognized",
} as const;
const skippedText = (results: OtherResults) =>
  t("otherSpaces.skipped", {
    spaces: results.skipped
      .map((space) => t(reasonText[space.reason], { name: space.spaceName }))
      .join(", "),
  });
async function searchOtherSpaces() {
  return work.run(async () => {
    const searched = query;
    const since = generation;
    const issued = issue();
    // A hide drops the matches (0009); an answer arriving after must not bring them back.
    const session = panelSession;
    if (otherSearching === searched) return;
    otherSearching = searched;
    try {
      error = "";
      // The answer holds every note of the other spaces: matched here, then let go.
      const found = await matchOtherSpaces(
        await notesSearchOtherSpaces(),
        searched,
        new Date(groupingDay),
      );
      if (since !== generation || searched !== query) return;
      if (session !== panelSession) return;
      otherResults = found;
      selection = found.groups[0] ? otherKey(found.groups[0].matches[0]) : selection;
    } catch (e) {
      error = errorText(e);
    } finally {
      if (otherSearching === searched) otherSearching = null;
    }
  });
}
/** Switches to the match's space through the guarded switch, then opens the note there. */
function openOther(match: OtherMatch) {
  return openOtherMatch(
    match,
    async (id) => {
      await switchSpace(id);
      return $spaces.active === id && ready;
    },
    async (path) => {
      const card = noteCard(path);
      if (!card) {
        warning = t("link.noteMissing");
        return;
      }
      followed = { path: card.hit.path, query };
      await setLevel(card, "expanded");
      await tick();
      if (expanded === card.hit.path) {
        list?.focus({ preventScroll: true });
        reveal(card.hit.path);
      }
    },
  );
}
const kept = $derived.by(() => {
  void indexVersion;
  return keptNote({
    expanded,
    hits: shownHits,
    notes,
    hasContent: !!contents[expanded],
    editing: editing && expanded === selected,
    ready,
    index: folderIndex.index,
  });
});
const pinnedItems = $derived(shownPinned(pinned.items, listing.skipped, notes));
const model = $derived.by(() => {
  const built = buildList({
    hits: orderHits(shownHits, notes, $noteOrder, query),
    exactTitle: results.exactTitle,
    query,
    pinned: pinnedItems,
    expanded,
    kept,
    editing,
    following: !!linkedCard,
    now: new Date(groupingDay),
    completing: completionItems.length ? completionContext : null,
  });
  return built;
});
let relativeNow = $state(Date.now());
const groupingDay = $derived(new Date(relativeNow).setHours(0, 0, 0, 0));
const headings = $derived(
  dateHeadings(
    model.notes.map((card) => card.hit),
    notes,
    $noteOrder,
    $grouping === "date",
    query,
    new Date(groupingDay),
  ),
);
/** Folder groups already name the folder; elsewhere each card shows it before its title. */
const showFolder = $derived($grouping !== "folder" || query.trim() !== "");
const previewModel = $derived.by(() => {
  const source = dragged?.target;
  if (!source || !dragOver || pinned.version !== dragged?.base) return model;
  const entries = [...model.pinned];
  const from = entries.findIndex((entry) => entryKey(entry) === source);
  const to = entries.findIndex((entry) => entryKey(entry) === dragOver);
  if (from < 0 || to < 0) return model;
  entries.splice(to, 0, ...entries.splice(from, 1));
  return { ...model, pinned: entries };
});
function groupLabel(group: DateGroup | FolderGroup): string {
  if ("folder" in group) return group.folder;
  return group.kind === "calendarMonth"
    ? new Intl.DateTimeFormat(undefined, { month: "long" }).format(group.date)
    : group.kind === "year"
      ? String(new Date(group.date).getFullYear())
      : t(`group.${group.kind}`);
}
let collapsedGroups = $state<Set<string>>(new Set());
let togglingGroup = false;
let collapseRevision = 0;
async function toggleGroup(key: string, collapsed = !collapsedGroups.has(key)) {
  return work.run(async () => {
    if (togglingGroup) return;
    togglingGroup = true;
    const current = generation;
    const issued = issue();
    try {
      if (!(await leaveEditor()) || current !== generation) return;
      const stored = await notesSetGroupCollapsed(issued.chosen, key, collapsed);
      if (current !== generation) return;
      collapseRevision++;
      collapsedGroups = new Set(stored);
      selection = key;
      list?.focus({ preventScroll: true });
      if (!collapsed) await revealGroup(key);
    } catch (e) {
      error = errorText(e);
    } finally {
      togglingGroup = false;
    }
  });
}
/**
 * Scrolls a group just expanded so its notes show, as far as the list allows without hiding the
 * group's own label: a group taller than the list shows from its label down.
 */
async function revealGroup(key: string) {
  await tick();
  const at = listRows.findIndex((row) => "group" in row && row.group.key === key);
  const header = listRows[at];
  if (!header || !("group" in header)) return;
  const folder = "folder" in header.group ? header.group.folder : null;
  // Its rows run to the next section or group, except folders nested in it, which it shows too.
  let last: Row = header;
  for (const row of listRows.slice(at + 1)) {
    if ("heading" in row) break;
    if (
      "group" in row &&
      !(folder && "folder" in row.group && insideFolder(row.group.folder, folder))
    )
      break;
    last = row;
  }
  const entry = (rowKey: string) =>
    list?.querySelector<HTMLElement>(`.list-entry[data-row="${CSS.escape(rowKey)}"]`);
  entry(last.key)?.scrollIntoView({ block: "nearest" });
  entry(listRows[at].key)?.scrollIntoView({ block: "nearest" });
}
const listRows = $derived(
  rows(
    previewModel,
    editing ? selected : "",
    headings,
    $grouping === "folder" && !query.trim() ? folders : undefined,
    collapsedGroups,
    linkedCard,
  ),
);
const noteKeys = $derived(browser || intent !== null || !ready ? [] : navKeys(model, listRows));
const shownWebItems = $derived(
  showingHistory ? historyEntries(history) : browser && !addressEditing ? [] : webItems,
);
const keys = $derived([
  ...noteKeys,
  ...(archivedFooter && !browser ? ["archived"] : []),
  ...otherKeys,
  ...shownWebItems.map((item) => item.key),
]);
const active = $derived(
  keys.includes(selection)
    ? selection
    : barDefault(inputQuery, browser, ready ? defaultKey(model, query) : "", shownWebItems),
);

/**
 * What Ctrl+Enter would create. A filter query never offers the list's Create row (Enter on an empty
 * filter must not make a note), but with tags it still offers creating a note carrying them.
 */
const creation = $derived.by((): { text: string; label: string } | null => {
  if (browser || !ready || intent !== null) return null;
  if (model.create !== null)
    return { text: model.create, label: t("list.create", { text: model.create }) };
  const tagged = taggedCreation(query);
  if (!tagged) return null;
  const { text } = tagged;
  const shown = tagged.tags.map((tag) => completionToken("tag", tag)).join(" ");
  return {
    text,
    label: text
      ? t("list.createTitledTagged", { text, tags: shown })
      : t("list.createTagged", { tags: shown }),
  };
});
/** The Create item closes the completion list, one past its last value. */
const completionCount = $derived(
  completionItems.length + (creation && completionItems.length ? 1 : 0),
);
const createOffered = $derived(
  creation !== null &&
    (completionItems.length > 0 || active === "create" || !keys.includes(selection)),
);
const createSelected = $derived(
  completionItems.length ? completionSelection === completionItems.length : active === "create",
);

const selectedGroup = $derived(listRows.find((row) => "group" in row && row.group.key === active));

/** What a screen reader hears when the selection changes. */
const announced = $derived.by(() => {
  const webEntry = shownWebItems.find((entry) => entry.key === active);
  if (webEntry) return webLabel(webEntry);
  if (active === "create" && model.create !== null) return t("list.create", { text: model.create });
  const groupRow = listRows.find((row) => "group" in row && row.group.key === active);
  if (groupRow && "group" in groupRow)
    return `${groupLabel(groupRow.group)}: ${groupRow.collapsed ? t("group.expand", { count: groupRow.hidden ?? 0 }) : t("group.collapse")}`;
  if (active === "archived") return archivedLabel(archivedHidden.length);
  if (active === "other-spaces") return t("otherSpaces.search");
  const other = otherMatches.find((match) => otherKey(match) === active);
  if (other) return `${other.title}, ${other.spaceName}`;
  const entry = [...model.pinned, ...model.notes].find((e) => entryKey(e) === active);
  if (!entry) return "";
  return isMissing(entry) ? `${entry.title}, ${t("card.missing")}` : entry.hit.title;
});

function cardFor(path: string): Card | undefined {
  for (const entry of [...model.pinned, ...model.notes])
    if (!isMissing(entry) && entry.hit.path === path) return entry;
}

// Preview and expanded cards need their text.
const wanted = $derived([
  ...pinnedItems
    .filter((i) => i.kind === "note" && !i.missing && !i.collapsed)
    .map((i) => i.target),
  ...(expanded ? [expanded] : []),
]);
const loading = new Set<string>();
/**
 * Old names of renamed notes, and deleted notes. The pinned list may still name one until it reloads,
 * and reading it would show a not-found error; once nothing wants it, it is forgotten.
 */
const renamedAway = new Set<string>();
async function load(path: string, quiet = false) {
  const current = generation;
  loading.add(path);
  try {
    const note = await notesOpen(path);
    if (current === generation) contents[path] = note;
  } catch (e) {
    if (current === generation && !quiet) error = errorText(e);
  } finally {
    loading.delete(path);
  }
}

const savingTasks = new Set<string>();
function toggleReadingTask(path: string, source: string, base: string, offset: number) {
  if (
    !ready ||
    switching ||
    expanded !== path ||
    editingInFloat(path) ||
    (editing && selected === path) ||
    savingTasks.has(path)
  )
    return;
  const note = contents[path];
  if (note?.text !== source || note.version !== base) return;
  // Completing follows the Tasks tab's rule: a done date, and a recurring task's next occurrence.
  // Tasks it does not gather, such as those in a quote, only flip their marker; a repeat rule it
  // cannot read is left alone, so the next occurrence is never silently lost.
  const marker = taskMarkerOffset(source, offset);
  if (marker === null) return;
  const line = lineAt(source, marker);
  const task = parseTasks(source).find((candidate) => candidate.line === line);
  if (task && !canComplete(task)) {
    warning = t("tasks.unsupported");
    return;
  }
  const format = $taskPreferences?.format ?? "emoji";
  const text = task ? completeTask(source, line, localDay(), format) : toggleTask(source, offset);
  if (text === null) return;
  const issued = issue();
  const current = generation;
  savingTasks.add(path);
  void work.run(async () => {
    try {
      const saved = await notesRewrite(issued.chosen, path, text, base);
      if (current !== generation) return;
      if (saved.status === "saved") {
        if (contents[path]?.version === base)
          contents[path] = { ...note, text, version: saved.version };
      } else {
        warning = t("postIt.conflict");
        await load(path, true);
      }
    } catch (e) {
      if (current === generation) error = errorText(e);
    } finally {
      savingTasks.delete(path);
    }
  });
}
function loadWanted() {
  // Without its folder nothing is read; the edited note lives in its editor.
  if (!ready) return;
  for (const path of renamedAway) if (!wanted.includes(path)) renamedAway.delete(path);
  for (const path of wanted)
    if (!(path in contents) && !loading.has(path) && !renamedAway.has(path)) void load(path);
}
$effect(() => {
  void wanted;
  untrack(loadWanted);
});

async function reloadContents(current: number) {
  // A note kept from a folder that could not be read keeps its last content.
  const listed = new Set(listing.notes.map((note) => note.path));
  const keep = new Set([...wanted, selected]);
  for (const path of Object.keys(contents)) if (!keep.has(path)) delete contents[path];
  await Promise.all(
    Object.keys(contents)
      .filter((path) => path !== selected && listed.has(path))
      .map(async (path) => {
        try {
          const note = await notesOpen(path);
          if (current === generation && note.version !== contents[path]?.version)
            contents[path] = note;
        } catch {
          // Keeps the last content; the listing says if the note is gone.
        }
      }),
  );
}

/**
 * Drops every note's text, name and tag from memory: the list, previews, index, pinned items, and
 * what menus, selection and drags still point at.
 */
function forget() {
  forgotten++;
  collapsedGroups = new Set();
  notes = [];
  listing = { notes: [], skipped: [] };
  folders = [];
  listed = false;
  removed = null;
  leftovers = [];
  contents = {};
  pinned = { version: "", items: [], restorable: false };
  folderIndex.reset();
  indexVersion++;
  cardMenu?.close();
  folderMenu?.close();
  closeLinkMenu();
  closeImageMenu();
  menuCard = null;
  menuFolder = "";
  selection = "";
  dragged = null;
  dragOver = "";
  renamedAway.clear();
}

/** What a space showed when it was left, so switching back shows it at once (M25). */
type Kept = {
  index: SearchIndex;
  notes: Note[];
  listing: Listing;
  folders: string[];
  collapsed: Set<string>;
  pinned: Pinned;
  contents: Record<string, OpenNote>;
};
/** Characters kept in memory for the spaces left, at most; the least recently left go first. */
const KEPT_LIMIT = 32_000_000;
const spacesKept = new SpaceCache<Kept>(KEPT_LIMIT);
/** Rust looks at each kept space's folder and tells when one goes (`onSpaceCacheGone`). */
function publishKept() {
  void spacesCached(spacesKept.keys()).catch(() => {});
}
/**
 * Keeps what the folder shown holds before a switch leaves it, bound to its space and marker id.
 * Called right before the settings change: every sync or edit of the index that ended read this
 * folder, and what one still running reads later lands only in the live index (`snapshot`).
 */
function keepShown() {
  if (folder?.state !== "available" || !folder.folderId || !listed || editing) return;
  const index = folderIndex.snapshot();
  const texts = $state.snapshot(contents);
  spacesKept.put(
    { space: folder.space, folderId: folder.folderId },
    {
      index,
      notes: $state.snapshot(notes),
      listing,
      folders: [...folders],
      collapsed: new Set(collapsedGroups),
      pinned: $state.snapshot(pinned),
      contents: texts,
    },
    indexSize(index) + Object.values(texts).reduce((sum, note) => sum + note.text.length, 0),
  );
  publishKept();
}
/** What the space of `value` kept, if its folder is available with the same marker id; otherwise
 * anything it kept goes. */
function takeKept(value: ActiveFolder | null): Kept | null {
  if (!value) return null;
  const before = spacesKept.keys().length;
  let found: Kept | null = null;
  if (value.state === "available" && value.folderId)
    found = spacesKept.take({ space: value.space, folderId: value.folderId });
  else spacesKept.drop(value.space);
  if (spacesKept.keys().length !== before) publishKept();
  return found;
}

async function refresh(value: ActiveFolder | null) {
  // An answer read before a later choice, as the first read arriving after a switch, is dropped.
  if (value && staleNotice(value.choices, latestChoices)) return;
  if (value) setChoices(value.choices);
  const current = ++generation;
  // Matched against the spaces other than the one before.
  otherResults = null;
  if (editing) return;
  folder = value;
  forget();
  // A space left earlier shows what it held at once; the reads below bring it up to date,
  // rereading only the notes whose modified time changed.
  // Only whether it was: a read that hangs below must not hold the texts after they are dropped.
  let restored: Kept | null = takeKept(value);
  const wasKept = !!restored;
  if (restored) {
    folderIndex.reset(restored.index);
    indexVersion++;
    notes = restored.notes;
    listing = restored.listing;
    folders = restored.folders;
    collapsedGroups = restored.collapsed;
    pinned = restored.pinned;
    contents = restored.contents;
    listed = true;
    restored = null;
  }
  selected = "";
  opened = null;
  expanded = "";
  selection = "";
  if (value?.state !== "available") return;
  try {
    await relist(() => current !== generation);
    if (current !== generation) return;
    const state = await pinnedList();
    if (current !== generation) return;
    pinned = state;
    if (wasKept) await reloadContents(current);
    if (current !== generation) return;
    const found = await notesLeftovers();
    if (current === generation) leftovers = found;
  } catch (e) {
    // The failure of a read a later one replaced, as of the folder before a switch, says nothing.
    if (current === generation) throw e;
  }
}

/**
 * Ignore a snapshot if the active folder changed while it was being read. Folder enumeration is
 * secondary: a failure must not hide readable notes.
 */
async function relist(stale = () => false) {
  const revision = collapseRevision;
  const [found, directories, collapsed] = await settledRead(
    () =>
      Promise.all([
        notesList(),
        notesFolders().catch(() => []),
        notesCollapsedGroups().catch((e) => {
          if (!stale()) error = errorText(e);
          return [];
        }),
      ]),
    () => knownChanges,
  );
  if (stale()) return;
  const retained = unreadKnown(notes, found);
  if (revision === collapseRevision) collapsedGroups = new Set(collapsed);
  listing = found;
  notes = [...found.notes, ...retained];
  // Shown at once, before the cards, which wait for the index to read the notes' text.
  folders = folderLabels(
    notes,
    directories.filter((directory) => !isArchiveFolder(directory.path)),
  );
  listed = true;
  await sync(found.notes, retained);
}

async function restore(path: string) {
  return work.run(async () => {
    const issued = issue();
    try {
      error = "";
      if (!(await leaveEditor())) return;
      const note = await notesRestore(issued.chosen, path);
      leftovers = await notesLeftovers();
      await relist();
      expanded = note;
      selection = note;
    } catch (e) {
      error = errorText(e);
    }
  });
}

/** While the folder picker is open no editor can open: its note would belong to the old folder. */
let choosing = $state(false);
/** The folder at the configured path is the user's after all, such as one marked before an upgrade. */
async function trust() {
  if (choosing) return;
  choosing = true;
  // A choice, as switching: what runs ends first.
  switching = true;
  try {
    error = "";
    // A drag still held ends here, cancelled: its drop would land in the folder after.
    void finishPointerDrag(false);
    await work.drain();
    // As choosing: the folder's identity may change, so post-its editing save first.
    if (!(await floatingFinishEdits(false))) {
      error = t("floating.unsaved");
      return;
    }
    await refresh(await notesTrust($spaces.active ?? ""));
    await onfolderchange?.();
  } catch (e) {
    error = errorText(e);
  } finally {
    switching = false;
    choosing = false;
    void floatingReleaseEdits(false).catch(() => {});
  }
}
/**
 * Runs `run`, such as the Scratchpad's trust of the primary space, as a choice: nothing new starts in
 * the list and what runs ends first. `undefined` when a choice is already under way.
 */
export async function exclusive<T>(run: () => Promise<T>): Promise<T | undefined> {
  if (choosing) return undefined;
  choosing = true;
  switching = true;
  try {
    void finishPointerDrag(false);
    await work.drain();
    return await run();
  } finally {
    switching = false;
    choosing = false;
  }
}
/** The editor's "Use this folder", for the text it waits to save. */
async function trustForEditor(): Promise<boolean> {
  await work.drain();
  const trusted = await notesTrust($spaces.active ?? "");
  if (trusted) setChoices(trusted.choices);
  return reclaimPanelEdit(selected);
}
export function choose() {
  return changeFolder(notesChoose);
}
/** Switches to the space `id` as choosing its folder would: editors save and leave first. */
export async function switchSpace(id: string) {
  // Not before the folder shown was first read, which a late answer would otherwise replace.
  if (id === $spaces.active || !folderRead) return;
  const problem = await changeFolder(() => spacesSwitch(id), true);
  if (!problem) await loadVault().catch(() => {});
  return problem;
}
let switcher = $state<SpaceSwitcher>();
/** The first read of the folder shown ended, so a later answer cannot replace a switch's. */
let folderRead = false;
/**
 * From the settings change until the new folder is listed: the list showed the folder before, whose
 * paths an action would resolve in the new one, such as deleting a note of the same name there.
 */
let switching = $state(false);
/** `keep`: a space switch, which keeps what the folder shown holds for switching back. */
async function changeFolder(change: () => Promise<ActiveFolder | null>, keep = false) {
  // A pending save or capture writes into the folder it started in.
  if (choosing || savingPage || capturing || creating) return;
  choosing = true;
  // Nothing new starts, and what runs ends first: no answer about the folder before can arrive
  // after the switch (decision 0017).
  switching = true;
  let locked = false;
  let held = false;
  let refreshed: Promise<void> | null = null;
  try {
    error = "";
    // A drag still held ends here, cancelled: its drop would land in the folder after.
    void finishPointerDrag(false);
    await work.drain();
    if (!(await leaveEditor())) return;
    // Post-its editing save first, and none begins until the choice ends: their notes belong to
    // the folder before. Released below, also when the picker is cancelled.
    held = true;
    if (!(await floatingFinishEdits(false))) {
      error = t("floating.unsaved");
      return error;
    }
    if (beforeChoose) {
      if (!(await beforeChoose())) return;
      locked = true;
    }
    if (keep) keepShown();
    // Reads still on their way are dropped.
    generation++;
    let accepted = true;
    const value = await change().catch(async (e) => {
      accepted = false;
      error = errorText(e);
      return notesFolder();
    });
    // The new folder's list starts now; the switch does not wait for its reading or indexing,
    // and whatever Rust accepted, the spaces are read again.
    refreshed = refresh(value).catch((e) => {
      error = errorText(e);
    });
    await loadSpaces().catch(() => {});
    if (!accepted) return error;
    await onfolderchange?.();
  } catch (e) {
    error = errorText(e);
    return error;
  } finally {
    switching = false;
    if (locked) afterChoose?.();
    if (held) void floatingReleaseEdits(false).catch(() => {});
    choosing = false;
  }
  // Callers that open a note there, such as a cross-space match, wait for the list.
  await refreshed;
}

export function isEditing(): boolean {
  return editing;
}
export function isNoteDialogOpen(): boolean {
  return (movePicker?.isOpen() ?? false) || (datesConfirm?.isOpen() ?? false);
}
export async function reloadFolderState() {
  await refresh(await notesFolder());
}
export async function openUrl(url: string) {
  await openPage(url);
}
/** Saves `content` from Scratchpad as a new note without overwriting any existing note. */
export async function promoteNote(
  content: string,
): Promise<{ path: string } | { error: string } | { blocked: true }> {
  return work.run(async () => {
    if (creating || capturing || choosing || savingPage) return { error: t("notes.exitBusy") };
    if (!ready) {
      return {
        error: t(
          folder && folder.state !== "available" ? folderNotice(folder.state) : "notes.chooseHint",
        ),
      };
    }
    creating = true;
    const issued = issue();
    try {
      error = "";
      if (!(await leaveEditor())) return { blocked: true };
      const title = noteName(content)?.title ?? "";
      const max = nameRoom(MADE_NAME, folder?.path ?? "");
      const name = await createNamed(
        title,
        (candidate) =>
          notesSave(issued.chosen, candidate, seedDates(content, $recordFrontmatterDates), ""),
        max,
      );
      if (!name) return { error: error || errorText({ code: "saveFailed", detail: title }) };
      await relist();
      return { path: name };
    } catch (e) {
      const message = errorText(e);
      error = message;
      return { error: message };
    } finally {
      creating = false;
    }
  });
}
export async function openPromoted(path: string) {
  await openInEditor(path);
  reveal(path);
}

/**
 * The notes the Tasks tab gathers from: the index's read texts, without archived notes and the
 * pinned list, or null while the folder cannot be read. Reads `indexVersion`, so a derivation
 * calling it follows every sync.
 */
export function taskSources(): TaskSource[] | null {
  void indexVersion;
  if (!ready) return null;
  const sources: TaskSource[] = [];
  for (const entry of folderIndex.index.values())
    if (!entry.unread && !isArchived(entry.path) && !isPinnedList(entry.path))
      sources.push({ path: entry.path, title: entry.title, text: entry.body, tags: entry.tags });
  return sources;
}

/**
 * Rewrites one note through `change`, applied to its text as read now, only over the version read
 * and never while it is edited here or in a post-it. `missing` creates it when it does not exist.
 * The index follows through the folder's watch.
 */
function rewriteNote(
  path: string,
  change: (text: string) => string | null,
  missing?: () => string,
): Promise<TaskOutcome> {
  return work.run(async () => {
    if (!ready || switching) return "busy";
    if (editingInFloat(path)) return "editing";
    if (editing && normalizePath(selected) === normalizePath(path)) return "editing";
    if (savingTasks.has(path)) return "busy";
    const issued = issue();
    savingTasks.add(path);
    try {
      const listed = notes.some((note) => normalizePath(note.path) === normalizePath(path));
      // Creating never replaces a file: one made meanwhile conflicts, and is then rewritten.
      if (missing && !listed) {
        const created = await notesSave(issued.chosen, path, missing(), "");
        if (created.status === "saved") {
          await relist();
          return "saved";
        }
      }
      const note = await notesOpen(path);
      const text = change(note.text);
      if (text === null) return "conflict";
      // Rust checks and holds the edit lease through the write: an editor may start meanwhile.
      const saved = await notesRewriteUnedited(issued.chosen, path, text, note.version);
      return saved.status === "saved" ? "saved" : "conflict";
    } catch (e) {
      if ((e as { code?: string }).code === "noteEditing") return "editing";
      throw e;
    } finally {
      savingTasks.delete(path);
    }
  });
}

/** Completes or reopens a listed task, only while its note still reads as it was listed. */
export function toggleListedTask(task: ListedTask, today: string, format: TaskFormat) {
  if (!canComplete(task)) return Promise.resolve<TaskOutcome>("unsupported");
  return rewriteNote(task.path, (text) => {
    const line = taskLine(text, task);
    return line === null ? null : completeTask(text, line, today, format);
  });
}

/** Changes a listed task's text and fields, only while its note still reads as it was listed. */
export function updateListedTask(task: ListedTask, changes: TaskChanges, format: TaskFormat) {
  return rewriteNote(task.path, (text) => {
    const line = taskLine(text, task);
    return line === null ? null : updateTask(text, line, changes, format);
  });
}

/** Appends `line` to the tasks inbox, creating it when absent. */
export function appendTask(line: string) {
  return rewriteNote(
    TASKS_INBOX,
    (text) => appendLine(text, line),
    () => `${line}\n`,
  );
}

/**
 * Saves a new note named after `text`, cut at a word within `max` characters, through `save`, trying
 * the next name while one is taken; the name saved, or null with `error` set.
 */
let creating = $state(false);
async function createNamed(
  text: string,
  save: (name: string) => Promise<SaveResult>,
  max: number,
): Promise<string | null> {
  await loadNoteOrder();
  const taken = notes.map((note) => note.path);
  // Another app may have taken the name since the listing: the save then conflicts, and the next name is tried.
  for (let attempt = 0; attempt < 50; attempt++) {
    const name = noteFileName(text, taken, max);
    if ((await save(name)).status === "saved") return name;
    taken.push(name);
  }
  error = errorText({ code: "saveFailed", detail: text });
  return null;
}

/**
 * Shows the note at `name` expanded in the editor, leaving the page and the reader view; `since`
 * as for `edit`.
 */
async function openInEditor(name: string, since = generation) {
  // A web search typed in Notes shows no cards, so the editor would never mount.
  if (webQuery(query, false) !== null) query = "";
  expanded = name;
  selection = name;
  // Leaving the reader view first, so hiding the page returns to Notes.
  article = null;
  await webSetVisible(false);
  await edit(name, undefined, since);
}

/**
 * Creates the note for the typed text and opens it expanded for editing. A title the file name cannot
 * hold whole also goes into the frontmatter. `page`: a page's note, whose content already holds its
 * title, gets the shorter name of a title the app made.
 */
async function create(text: string, content = "", page = false) {
  return work.run(async () => {
    if (creating) return;
    creating = true;
    const issued = issue();
    try {
      error = "";
      if (!(await leaveEditor())) return;
      if (!content && !browser) content = creationContent(query);
      const max = nameRoom(page ? MADE_NAME : TYPED_NAME, folder?.path ?? "");
      const title = text.replace(/\s+/g, " ").trim();
      if (!page && title && !holdsTitle(noteFileName(text, [], max), title))
        content = retitle(content, title, true) ?? content;
      const name = await createNamed(
        text,
        (name) => notesSave(issued.chosen, name, seedDates(content, $recordFrontmatterDates), ""),
        max,
      );
      if (!name) return;
      await relist();
      await openInEditor(name);
    } catch (e) {
      error = errorText(e);
    } finally {
      creating = false;
    }
  });
}

let savingPage = $state(false);
let pageUnavailable = $state(false);
$effect(() => {
  void pageUrl;
  void browser;
  pageUnavailable = false;
});
async function savePage() {
  if (savingPage || capturing || choosing) return;
  savingPage = true;
  try {
    error = "";
    // In the reader view, the whole article it shows.
    if (article) {
      const note = articleNote(article);
      await create(note.name, note.text, true);
      return;
    }
    const page = await webSelection();
    pageUnavailable = page === null;
    if (!page) return;
    const note = pageNote(page);
    await create(note.name, note.text, true);
  } catch (e) {
    error = errorText(e);
  } finally {
    savingPage = false;
  }
}

let capturing = $state(false);
/**
 * A capture can start: the page's context menu offers its items by this, and the capture itself
 * asks it again, since the menu reads a copy kept in Rust that can lag behind.
 */
const canCapture = $derived(
  browser &&
    !inactive &&
    ready &&
    !!pageUrl &&
    !pageUnavailable &&
    !savingPage &&
    !capturing &&
    !choosing &&
    !creating &&
    !article,
);
$effect(() => {
  void webOfferCapture(canCapture).catch(() => {});
});
/**
 * A screenshot of `page`, the page the menu opened on, into a new note titled and sourced from it,
 * always created, in the notes folder the capture started in. It opens in the editor only if the
 * panel still shows that page in Browser, without the reader view, Preferences or having left it
 * since, and the editor can be left; otherwise a notice names it.
 */
async function capturePage({ full, page }: CaptureChoice) {
  if (!canCapture) return;
  capturing = true;
  try {
    error = "";
    warning = "";
    const shot = await webCapture(full, page);
    const note = pageNote({ url: shot.url, title: shot.title, selection: "" });
    // Saved whatever the panel shows now; a create meanwhile is serialized by Rust.
    const name = await createNamed(
      note.name,
      (name) =>
        notesCreateWithImage(
          shot.folder,
          shot.folderId,
          name,
          seedDates(note.text, $recordFrontmatterDates),
          shot.image,
        ),
      nameRoom(MADE_NAME, shot.folder),
    );
    if (!name) return;
    await relist();
    let opened = false;
    const browsing = () => browser && !inactive && !article;
    // Checked again after the last await, right before switching.
    if (
      browsing() &&
      (await leaveEditor()) &&
      (await webCaptureShown(page, shot.shown).catch(() => false)) &&
      browsing()
    ) {
      await openInEditor(name);
      opened = editing && selected === name;
    }
    const notices = [
      ...(opened ? [] : [t("capture.saved", { title: note.name })]),
      ...(shot.clipped ? [t("capture.clipped")] : []),
    ];
    warning = notices.join(" ");
  } catch (e) {
    error = errorText(e);
  } finally {
    capturing = false;
  }
}

/** Moves a card to `level`; for a pinned card, line against open is also remembered. */
async function setLevel(card: Card, level: Level) {
  return work.run(async () => {
    const issued = issue();
    if (card.url) return;
    let path = card.hit.path;
    try {
      error = "";
      // Closing the edited card or expanding another leaves editing first: it saves, or refuses on a
      // conflict or error and then nothing changes.
      if (editing && (path !== selected || level !== "expanded")) {
        const edited = path === selected;
        if (!(await leaveEditor())) return;
        if (edited) path = leftPath;
      }
      if (level === "line" || path !== followed?.path) followed = undefined;
      selection = path;
      if (level === "expanded") expanded = path;
      else if (expanded === path) expanded = "";
      if (level !== "line") reveal(path);
      if (!card.pinned) return;
      const item = pinned.items.find((i) => i.target === path);
      const collapsed = level === "line";
      if (item && item.collapsed !== collapsed) {
        const stored = await pinnedSetCollapsed(issued.chosen, path, collapsed);
        pinned = stored;
      }
    } catch (e) {
      error = errorText(e);
    }
  });
}

function toggle(card: Card) {
  if (suppressClick) return;
  if (card.url) {
    void openPage(card.url).catch((e) => {
      error = errorText(e);
    });
    return;
  }
  const level = card.level === "line" ? deeper(card) : "line";
  if (level) void setLevel(card, level);
}

/** Opened cards scroll into view, quickly, while their content renders and grows. */
let stopReveal: (() => void) | null = null;
function reveal(path: string) {
  stopReveal?.();
  const view = list;
  const card = view?.querySelector<HTMLElement>(`.card[data-path="${CSS.escape(path)}"]`);
  if (!view || !card) return;
  const scroll = () => {
    // Positions without the move animation, which shifts the entry while it plays.
    const entry = card.closest(".list-entry");
    const shift = entry ? new DOMMatrix(getComputedStyle(entry).transform).m42 : 0;
    const rect = card.getBoundingClientRect();
    const delta = revealScroll(
      { top: rect.top - shift, bottom: rect.bottom - shift },
      view.getBoundingClientRect(),
    );
    if (delta) scrollListTo(view, view.scrollTop + delta);
  };
  const observer = new ResizeObserver(scroll);
  observer.observe(card);
  const timer = window.setTimeout(stop, 600);
  function stop() {
    observer.disconnect();
    window.clearTimeout(timer);
    stopReveal = null;
  }
  stopReveal = stop;
}
let scrollFrame = 0;
function stopScrolling() {
  stopReveal?.();
  cancelAnimationFrame(scrollFrame);
}
function scrollListTo(view: HTMLElement, top: number) {
  cancelAnimationFrame(scrollFrame);
  const start = view.scrollTop;
  const duration = 2 * animationDuration;
  if (!duration) {
    view.scrollTop = top;
    return;
  }
  const begin = performance.now();
  const step = (now: number) => {
    const progress = Math.min(1, (now - begin) / duration);
    view.scrollTop = start + (top - start) * cubicOut(progress);
    if (progress < 1) scrollFrame = requestAnimationFrame(step);
  };
  scrollFrame = requestAnimationFrame(step);
}

/**
 * Moves list entries to their new place by translation only. Svelte's `flip` also scales an entry
 * whose size changed, so an opening card grew from its middle; it grows from its top edge instead.
 */
function slide(_node: HTMLElement, { from, to }: { from: DOMRect; to: DOMRect }) {
  const dx = from.left - to.left;
  const dy = from.top - to.top;
  if (!dx && !dy) return { duration: 0 };
  return {
    duration: animationDuration,
    easing: cubicOut,
    css: (_t: number, u: number) => `transform: translate(${u * dx}px, ${u * dy}px)`,
  };
}

let pinning = false;
async function pinOrUnpin(card: Card) {
  return work.run(async () => {
    const issued = issue();
    if (pinning) return;
    pinning = true;
    selection = card.hit.path;
    try {
      error = "";
      const stored = card.pinned
        ? await pinnedRemove(issued.chosen, card.hit.path)
        : await pinnedAdd(issued.chosen, card.hit.path, card.hit.title);
      pinned = stored;
    } catch (e) {
      error = errorText(e);
    } finally {
      pinning = false;
    }
  });
}

/** The renames the title field started, in order; leaving the editor waits for them. */
let renamingTask: Promise<unknown> | null = null;
/**
 * The title field of the edited card was left with `title`. The file name comes from it, in the same
 * folder; a frontmatter title, which the card shows, changes with it as an edit of the text. The
 * editor stays open: it saves first and holds later saves until the move, so none brings the old name
 * back. A taken name is retried with the next free one. A rename whose pinned items could not follow
 * still stands. A rename asked while another runs waits for it and starts from its result.
 * `source` says where the title comes from: the title field writes a frontmatter title when the file
 * name cannot hold it (characters, or a taken name); one read from the frontmatter stays as it is;
 * one read from the text changes nothing but the file name.
 */
function rename(
  title: string,
  source: "field" | "frontmatter" | "content" = "field",
): Promise<boolean> {
  const issued = issue();
  const typed = title.replace(/\s+/g, " ").trim();
  const previous = renamingTask;
  const task = work.run(async () => {
    await previous;
    const still = sameFolder();
    // Link rewrites still running end first; the note is read from the editor only after, as the
    // watcher may have followed it to another name meanwhile.
    if (inboundPending) await inboundQueue;
    if (!typed) return true;
    const card = editing ? cardFor(selected) : undefined;
    const current = editor;
    if (!card || !current) return false;
    if (source === "field" && typed === card.hit.title) return true;
    const token = await inboundToken();
    if (editor !== current || !editing || cardFor(selected) !== card) return false;
    const from = card.hit.path;
    const old = card.hit.title;
    // A name the app made from the text is shorter than a title typed or written in the frontmatter.
    const room = nameRoom(
      source === "content" ? MADE_NAME : TYPED_NAME,
      folder?.path ?? "",
      folderOf(from),
    );
    let to = "";
    let done = false;
    try {
      error = "";
      done = await current.rename(
        (text) => {
          if (source === "frontmatter") return null;
          const planned = renamedPath(
            from,
            typed,
            notes.map((note) => note.path),
            room,
          );
          const held = planned.slice(planned.lastIndexOf("/") + 1, -3) === typed;
          return retitle(text, typed, source === "field" && !held);
        },
        async (version, retitled, rewrite) => {
          const taken = notes.map((note) => note.path);
          let titled = retitled;
          for (let attempt = 0; attempt < 50; attempt++) {
            const next = renamedPath(from, typed, taken, room);
            if (next === from) return;
            const stem = next.slice(next.lastIndexOf("/") + 1, -3);
            // A name found taken only now still keeps the typed title, saved after the move.
            if (source === "field" && !titled && stem !== typed)
              titled = rewrite((text) => retitle(text, typed, true));
            const shown = source === "frontmatter" || titled ? typed : stem;
            try {
              await notesRename(issued.chosen, from, next, version, [old, shown]);
              to = next;
              changed({ renames: [[from, to]] });
              return;
            } catch (e) {
              const code = (e as { code?: string }).code;
              if (code === "pinnedNotRenamed") {
                to = next;
                changed({ renames: [[from, to]] });
                error = errorText(e);
                return;
              }
              if (code !== "renameConflict") throw e;
            }
            taken.push(next);
          }
          throw { code: "saveFailed", detail: typed };
        },
      );
    } catch (e) {
      error = errorText(e);
      done = false;
    }
    // A rename offers no Undo: the links it rewrote in other notes are only reported.
    if (!to || !still()) return done;
    const inbound = rewriteInbound({ from, to }, samePath(to), still, token);
    void inbound.done.then(() => {
      const said = inboundText(inbound);
      if (!said || !still()) return;
      warning = said;
      succeeded = inboundAmber(inbound) ? "" : said;
    });
    return true;
  });
  renamingTask = task;
  void task.finally(() => {
    if (renamingTask === task) renamingTask = null;
  });
  return task;
}

/**
 * Ctrl+V of an image alone, with the search bar or the list focused, makes a new note of it; text
 * pastes as usual, and the editor and other fields keep their own paste.
 */
function pasteImage(event: ClipboardEvent) {
  if (inactive || browser || event.defaultPrevented) return;
  if (inField(event) && event.composedPath()[0] !== bar()) return;
  const data = event.clipboardData;
  if (!data || data.types.includes("text/plain")) return;
  const file = Array.from(data.items)
    .find((item) => item.kind === "file" && item.type.startsWith("image/"))
    ?.getAsFile();
  if (!file) return;
  event.preventDefault();
  void createFrom({ images: [file] }, false);
}
/**
 * A new note holding what was pasted or dropped, named after the window it came from (else "Pasted
 * image", or the text's first words), in the notes folder of that moment; it opens editing, its title
 * selected to be renamed. `dropped`: dragged in, so the panel, never activated by a drag, takes focus.
 */
async function createFrom(content: Dropped, dropped: boolean) {
  return work.run(async () => {
    if (creating || capturing || choosing || savingPage) return;
    creating = true;
    const issued = issue();
    try {
      error = "";
      warning = "";
      if (dropped) void panelActivate();
      if (!(await leaveEditor())) return;
      const target = await notesPasteTarget(dropped);
      const title =
        target.title ??
        ("text" in content ? noteName(content.text)?.title : undefined) ??
        t("paste.untitled");
      const max = nameRoom(MADE_NAME, target.folder);
      // A window title cut for the file name stays whole in the frontmatter.
      const header = holdsTitle(noteFileName(title, [], max), title)
        ? ""
        : (retitle("", title, true) ?? "");
      let name: string | null;
      if ("text" in content) {
        const text = `${header}${content.text.replace(/\n+$/, "")}\n`;
        name = await createNamed(
          title,
          (name) => notesSave(issued.chosen, name, seedDates(text, $recordFrontmatterDates), ""),
          max,
        );
      } else {
        // The first image goes in with the note, in one write; any others follow it.
        const [first, ...rest] = content.images;
        for (const image of content.images) checkImageSize(image);
        const bytes = new Uint8Array(await first.arrayBuffer());
        name = await createNamed(
          title,
          (name) =>
            notesCreateWithImage(
              target.folder,
              target.folderId,
              name,
              seedDates(header, $recordFrontmatterDates),
              bytes,
            ),
          max,
        );
        // The note exists by now: it opens even if the other images could not join it.
        if (name && rest.length)
          await appendTo(issued, name, { images: rest }).catch((e) => {
            error = errorText(e);
          });
      }
      if (!name) return;
      await relist();
      await openInEditor(name);
      await editTitle(name);
    } catch (e) {
      error = errorText(e);
    } finally {
      creating = false;
    }
  });
}

/**
 * Adds what was dropped to the end of the note at `path`, which is not being edited: images are
 * attached beside it first. The note is read once, before; if it changed, moved or was replaced
 * since, nothing is written to it and `dropChanged` says so, rather than adding to another file.
 */
async function appendTo(issued: Issued, path: string, content: Dropped) {
  if ("images" in content) for (const image of content.images) checkImageSize(image);
  const note = await notesOpen(path);
  const links: string[] = [];
  if ("images" in content)
    for (const image of content.images) {
      const bytes = new Uint8Array(await image.arrayBuffer());
      links.push(await notesPasteImage(issued.chosen, path, bytes));
    }
  const text = appended(note.text, "text" in content ? content.text : imagesBlock(links));
  // A post-it began editing it meanwhile: its next save would meet a conflict.
  if (editingInFloat(path)) throw { code: "dropChanged" };
  const saved = await notesRewrite(issued.chosen, path, text, note.version);
  if (saved.status !== "saved") throw { code: "dropChanged" };
  contents[path] = { ...note, text, version: saved.version };
}

/** A drag from another app over the panel: the "New note" card shows while it lasts. */
let dragIn = $state(false);
/** Where the drag would drop now: "new" for the "New note" card, else a note's path. */
let dropZone = $state<string | null>(null);
/** The note a drop is being added to, shown busy until it is. */
let appending = $state<string | null>(null);

/** Where a drag at `event` would drop, or null where nothing takes it. */
function dropTarget(event: DragEvent): string | null {
  const element = event.target instanceof Element ? event.target : null;
  if (element?.closest(".new-note-drop")) return "new";
  const card = element?.closest<HTMLElement>(".card[data-path]");
  const path = card?.dataset.path;
  // An editing note takes drops in its own editor, or its post-it's; a pinned web page is no note.
  if (!path || card.classList.contains("editing") || editingInFloat(path)) return null;
  return notes.some((note) => note.path === path) ? path : null;
}
function dragFromApp(event: DragEvent): boolean {
  // A pinned or note item dragged out of the panel is no content.
  return (
    !inactive &&
    !browser &&
    ready &&
    !dragged &&
    !draggingNote &&
    bringsContent(Array.from(event.dataTransfer?.types ?? []))
  );
}
function dragOverPanel(event: DragEvent) {
  if (!dragFromApp(event)) return;
  dragIn = true;
  dropZone = dropTarget(event);
  if (!dropZone || appending) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
}
function dragLeavePanel(event: DragEvent) {
  // Null only when the drag leaves the window, not when it moves between its elements.
  if (event.relatedTarget) return;
  dragIn = false;
  dropZone = null;
}
function dropOnPanel(event: DragEvent) {
  const zone = dragFromApp(event) && !appending ? dropTarget(event) : null;
  dragIn = false;
  dropZone = null;
  if (!zone) return;
  event.preventDefault();
  const content = droppedContent(event.dataTransfer);
  if (content === "unsupported") {
    error = t("drop.unsupported");
    return;
  }
  if (!content) return;
  if (zone === "new") {
    void createFrom(content, true);
    return;
  }
  appending = zone;
  error = "";
  const issued = issue();
  work
    .run(() => appendTo(issued, zone, content))
    .then(() => {
      selection = zone;
    })
    .catch((e) => {
      error = errorText(e);
    })
    .finally(() => {
      appending = null;
    });
}

/** F2: the title field of the note's editor, opening it if needed, with the title selected. */
async function editTitle(path: string) {
  if (blockFloatingChange(path)) return;
  if (!(editing && selected === path)) {
    if (!(await leaveEditor())) return;
    if (blockFloatingChange(path)) return;
    await edit(path);
  }
  if (!editing || selected !== path) return;
  await focusTitle();
}
async function focusTitle() {
  await tick();
  const input = list?.querySelector<HTMLInputElement>(".card.editing .rename input");
  input?.focus();
  input?.select();
}

const DRAG_START = 4;
let nextDragId = 0;
let reordering = false;
let dragged = $state<{ target: string; base: string } | null>(null);
let dragOver = $state("");
let draggingNote = $state<string | null>(null);
let dragOutside = $state(false);
let suppressClick = false;
let suppressContext = false;
let press: {
  id: number;
  pointerId: number;
  startX: number;
  startY: number;
  card?: Card;
  target: string;
  /** A heading's section, Alt+dragged out of the panel. */
  section?: string;
  captureEl: HTMLElement;
  active: boolean;
  floatStarted: boolean;
  startPromise: Promise<void> | null;
  /** The folder choices as the press began (`issue`). */
  chosen: number;
} | null = null;
let animationDuration = $state(0);
let dropping = false;
let dragLayout: { keys: string[]; heights: number[]; top: number; scroll: number } | null = null;
// Moving a row in the DOM drops the focus inside it, as when a renamed note takes its new place in
// the order: the edited card's focus, in its title field or editor, comes back after the move.
let movedFocus: HTMLElement | null = null;
$effect.pre(() => {
  void listRows;
  const focused = document.activeElement;
  movedFocus = focused instanceof HTMLElement && focused.closest(".card.editing") ? focused : null;
});
$effect(() => {
  void listRows;
  const focused = movedFocus;
  movedFocus = null;
  if (!focused?.isConnected || document.activeElement !== document.body) return;
  // The editor lives in a shadow root, whose host is what the document reports as focused.
  if (focused.classList.contains("surface")) editor?.focus();
  else focused.focus({ preventScroll: true });
});
function dragEnd() {
  if (dropping) return;
  dragLayout = null;
  dragged = null;
  dragOver = "";
}
onMount(() => {
  const media = matchMedia("(prefers-reduced-motion: reduce)");
  const update = () => {
    animationDuration = media.matches
      ? 0
      : Number.parseFloat(
          getComputedStyle(document.documentElement).getPropertyValue("--duration"),
        );
  };
  update();
  media.addEventListener("change", update);
  return () => media.removeEventListener("change", update);
});
async function reorder(target: string, to: string, base = pinned.version, issued = issue()) {
  return work.run(async () => {
    if (reordering || editing || target === to) return;
    reordering = true;
    try {
      error = "";
      const stored = await pinnedMove(issued.chosen, target, to, base);
      pinned = stored;
      selection = target;
    } catch (e) {
      error = errorText(e);
    } finally {
      reordering = false;
    }
  });
}
function beginPinReorder(target: string) {
  if (!list) return;
  const slots = [...list.querySelectorAll<HTMLElement>(".list-entry[data-pin]")];
  if (!slots.length) return;
  dragLayout = {
    keys: slots.map((slot) => slot.dataset.pin ?? ""),
    heights: slots.map((slot) => slot.getBoundingClientRect().height),
    top: slots[0].getBoundingClientRect().top,
    scroll: list.scrollTop,
  };
  dragged = { target, base: pinned.version };
  dragOver = target;
}
function isOutsideViewport(x: number, y: number): boolean {
  return x < 0 || x >= window.innerWidth || y < 0 || y >= window.innerHeight;
}
function startFloatDrag(path: string) {
  const current = press;
  if (!current) return;
  current.floatStarted = true;
  draggingNote = path;
  const section = current.section ?? null;
  current.startPromise = floatingDragStart(current.chosen, current.id, path, section).catch((e) => {
    error = errorText(e);
    if (press?.id === current.id) void finishPointerDrag(false);
  });
}
function movePointerDrag(event: PointerEvent) {
  if (!press || event.pointerId !== press.pointerId) return;
  if ((event.buttons & 1) === 0) {
    void finishPointerDrag(true, [Math.round(event.clientX), Math.round(event.clientY)]);
    return;
  }
  if (!press.active) {
    if (Math.hypot(event.clientX - press.startX, event.clientY - press.startY) < DRAG_START) {
      return;
    }
    press.active = true;
    suppressClick = true;
    try {
      press.captureEl.setPointerCapture(event.pointerId);
    } catch {}
    preview.dismiss();
    if ((press.card?.pinned || !press.card) && press.section === undefined) {
      beginPinReorder(press.target);
    }
    // A pinned card's header reorders, but its headings' sections float like any other.
    if (press.card && (!press.card.pinned || press.section !== undefined) && !press.card.url) {
      startFloatDrag(press.target);
    }
  }
  if (!press?.active) return;
  const outside = isOutsideViewport(event.clientX, event.clientY);
  dragOutside = outside;
  if (outside) {
    if (dragged) dragOver = dragged.target;
    if (press.card && !press.card.url && !press.floatStarted) {
      startFloatDrag(press.target);
    }
    return;
  }
  if (dragged && dragLayout && list) {
    const { keys, heights, top, scroll } = dragLayout;
    const y = event.clientY - top + list.scrollTop - scroll;
    if (y >= 0 && y <= heights.reduce((sum, height) => sum + height, 0)) {
      const next = keys[dragSlot(heights, keys.indexOf(dragged.target), keys.indexOf(dragOver), y)];
      if (next !== dragOver) dragOver = next;
    }
  }
}
function upPointerDrag(event: PointerEvent) {
  if (!press || event.pointerId !== press.pointerId) return;
  void finishPointerDrag(true, [Math.round(event.clientX), Math.round(event.clientY)]);
}
function cancelPointerDrag(event: PointerEvent) {
  if (!press || event.pointerId !== press.pointerId) return;
  void finishPointerDrag(false);
}
function keyPointerDrag(event: KeyboardEvent) {
  if (press?.active && event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    void finishPointerDrag(false);
  }
}
function downPointerDrag(event: PointerEvent) {
  if (press?.active && event.button === 2) {
    event.preventDefault();
    event.stopPropagation();
    suppressContext = true;
    setTimeout(() => {
      suppressContext = false;
    }, 0);
    void finishPointerDrag(false);
  }
}
function contextPointerDrag(event: MouseEvent) {
  if (press?.active || suppressContext) {
    event.preventDefault();
    event.stopPropagation();
  }
}
/** Only headers drag via pointer capture, keeping native note text selection and normal cursor. */
function beginPointerDrag(
  event: PointerEvent,
  target: string,
  captureEl: HTMLElement,
  card?: Card,
  section?: string,
) {
  if (event.button !== 0 || editing || !list || press) return;
  if ((card?.pinned || !card) && reordering) return;
  press = {
    id: ++nextDragId,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    card,
    target,
    section,
    captureEl,
    active: false,
    floatStarted: false,
    startPromise: null,
    chosen: chosen(),
  };
  window.addEventListener("pointermove", movePointerDrag);
  window.addEventListener("pointerup", upPointerDrag);
  window.addEventListener("pointercancel", cancelPointerDrag);
  window.addEventListener("keydown", keyPointerDrag, true);
  window.addEventListener("pointerdown", downPointerDrag, true);
  window.addEventListener("contextmenu", contextPointerDrag, true);
}
async function finishPointerDrag(commit: boolean, point?: [number, number]) {
  return work.run(async () => {
    const current = press;
    if (!current) return;
    press = null;
    window.removeEventListener("pointermove", movePointerDrag);
    window.removeEventListener("pointerup", upPointerDrag);
    window.removeEventListener("pointercancel", cancelPointerDrag);
    window.removeEventListener("keydown", keyPointerDrag, true);
    window.removeEventListener("pointerdown", downPointerDrag, true);
    window.removeEventListener("contextmenu", contextPointerDrag, true);
    if (current.active) {
      setTimeout(() => {
        suppressClick = false;
      }, 0);
    }
    try {
      if (current.captureEl.hasPointerCapture(current.pointerId)) {
        current.captureEl.releasePointerCapture(current.pointerId);
      }
    } catch {}
    const wasActive = current.active;
    const wasDragged = dragged;
    const wasOver = dragOver;
    const wasOutside = point ? isOutsideViewport(point[0], point[1]) : dragOutside;
    const floatStarted = current.floatStarted;
    const startPromise = current.startPromise;
    dragOutside = false;
    draggingNote = null;
    if (!wasActive) return;
    if (commit && wasOutside && current.card && !current.card.url && !floatStarted) {
      try {
        await floatingDragStart(
          current.chosen,
          current.id,
          current.target,
          current.section ?? null,
        );
      } catch (e) {
        error = errorText(e);
        if (wasDragged) dragEnd();
        return;
      }
      await floatingDragEnd(current.id, true, point ?? null).catch((e) => {
        error = errorText(e);
      });
    } else if (floatStarted) {
      if (startPromise) await startPromise;
      await floatingDragEnd(current.id, commit && wasOutside, point ?? null).catch((e) => {
        error = errorText(e);
      });
    }
    if (wasDragged) {
      if (commit && !wasOutside && wasOver && wasOver !== wasDragged.target) {
        dropping = true;
        await reorder(wasDragged.target, wasOver, wasDragged.base, { chosen: current.chosen });
        dropping = false;
      }
      dragEnd();
    }
  });
}
async function pinnedAction(action: (chosen: number) => Promise<Pinned>) {
  return work.run(async () => {
    const issued = issue();
    try {
      error = "";
      const stored = await action(issued.chosen);
      pinned = stored;
    } catch (e) {
      error = errorText(e);
    }
  });
}

/**
 * The last note or folder deleted, and how it comes back: `trash`, the entry in the trash inside the
 * notes folder, which outlives the panel session; `undo`, a note Rust keeps for Undo from the Recycle
 * Bin until the panel closes. Neither: the notice only says where it went.
 */
let removed = $state<{
  path: string;
  title: string;
  folder: boolean;
  trash: string | null;
  undo: boolean;
  /** Images only the note used, which follow it after the panel hides. */
  images: number;
  /**
   * Not deleted but moved, archived or unarchived from `back`, where Undo takes it, with the link
   * rewrites the move made, by each note's path after it. `identity`, which the move answered, tells
   * the item moved from another that takes its path later (`notesMove`, `notesMoveFolder`): Undo
   * moves only that one.
   */
  moved?: {
    back: string;
    kind: "move" | "archive" | "unarchive";
    links: Record<string, LinkRewrite>;
    identity: string | null;
    /** The links the move rewrote in other notes, which Undo takes back. */
    inbound?: Inbound;
  };
} | null>(null);
let deleting = false;
/** Why the app would not delete a note, or a capture saved without opening or clipped, until
 * dismissed, the next delete or the panel hides. */
let warning = $state("");
/** The note being deleted; it cannot open in the editor meanwhile. */
let deletingPath = "";
/** The card whose delete took long enough to say so (`showDeleting`). */
let deletingShown = $state("");
/** A delete that ends sooner shows nothing; one shown stays at least `DELETING_MIN`, not flashing. */
const DELETING_DELAY = 300;
const DELETING_MIN = 500;
/** Waits for `work`, the delete of the card at `path`, which says so if it takes a while. */
async function showDeleting<T>(path: string, work: Promise<T>): Promise<T> {
  let shownAt = 0;
  const timer = setTimeout(() => {
    deletingShown = path;
    shownAt = performance.now();
  }, DELETING_DELAY);
  try {
    return await work;
  } finally {
    clearTimeout(timer);
    const left = shownAt ? DELETING_MIN - (performance.now() - shownAt) : 0;
    if (left > 0) await new Promise((done) => setTimeout(done, left));
  }
}
/** Counts panel hides: a delete that ends after one offers no Undo, which Rust no longer keeps. */
let panelSession = 0;
/** Counts `forget`: another folder chosen, or the folder left. */
let forgotten = 0;
/**
 * Whether the panel session and the notes shown are still those of when it was called: a move that
 * ends after the panel hid or the folder changed shows no notice, whose Undo ended with them.
 */
function sameSession(): () => boolean {
  const session = panelSession;
  const shown = forgotten;
  return () => session === panelSession && shown === forgotten;
}
/** Whether the notes shown are still those of when it was called: no other folder chosen or left. */
function sameFolder(): () => boolean {
  const shown = forgotten;
  return () => shown === forgotten;
}

/**
 * The links a move rewrote in other notes (decision 0018), shown in its notice: `done` ends once every
 * note found was tried, then `finished`; each rewrite made is in `rewrites`, which Undo takes back,
 * each note left as it was counted in `skipped`, and `unchecked`, the notes and folders the scan could
 * not examine. `folder`: the token of the folder the move happened in, taken before it, which every
 * read and write of the rewrite and its Undo checks. Its texts go with the notice.
 */
type Inbound = {
  move: LinkMove;
  folder: string;
  done: Promise<void>;
  finished: boolean;
  rewrites: InboundRewrite[];
  skipped: number;
  unchecked: number;
};
const samePath = (to: string) => (path: string) => normalizePath(path) === normalizePath(to);
const plural = (count: number) => (count === 1 ? "one" : "other");
/** What the notice adds for `inbound`: the notes updated, then those skipped and not checked. */
function inboundText(inbound: Inbound): string {
  const updated = inbound.rewrites.length;
  const parts = [];
  if (updated) parts.push(t(`links.updated.${plural(updated)}`, { count: updated }));
  if (inbound.skipped)
    parts.push(t(`links.skipped.${plural(inbound.skipped)}`, { count: inbound.skipped }));
  if (inbound.unchecked)
    parts.push(t(`links.unchecked.${plural(inbound.unchecked)}`, { count: inbound.unchecked }));
  return parts.join(" ");
}
const inboundAmber = (inbound: Inbound) => inbound.skipped + inbound.unchecked > 0;
/**
 * Inbound rewrites and their Undo run one at a time, in the order of the moves: a later move's scan
 * sees what an earlier one wrote, and an Undo's revert what its move wrote. A failure no step
 * expected is shown.
 */
let inboundQueue: Promise<void> = Promise.resolve();
/** The rewrites and reverts queued or running. */
let inboundPending = 0;
function queueInbound(work: () => Promise<void>): Promise<void> {
  inboundPending++;
  inboundQueue = inboundQueue
    .then(work)
    .catch((e) => {
      error = errorText(e);
    })
    .finally(() => inboundPending--);
  return inboundQueue;
}
/**
 * Before a move changes paths: waits until no link rewrite runs, so none still to scan loses a note
 * this move takes, then answers the folder's token for the move's own; null when it cannot be taken,
 * and then the move's links in other notes are left as they are.
 */
async function inboundToken(): Promise<string | null> {
  if (inboundPending) await inboundQueue;
  try {
    return await notesFolderToken();
  } catch {
    return null;
  }
}
/**
 * Points the links other notes hold to the item of `move`, which just moved in the folder `folder`
 * names, at where it is now, after the move and without holding it up. Notes `moved` names, which the
 * move itself took, keep their own rewrite (`movedLinks`). Rust only preselects the notes that
 * mention its name; a text not rewritten is dropped at once. Nothing is read or written once `still`
 * says the folder changed, nor by Rust once the token no longer names it.
 */
function rewriteInbound(
  move: LinkMove,
  moved: (path: string) => boolean,
  still: () => boolean,
  folder: string | null,
): Inbound {
  const inbound: Inbound = $state({
    move,
    folder: folder ?? "",
    done: Promise.resolve(),
    finished: !folder,
    rewrites: [],
    skipped: 0,
    unchecked: 0,
  });
  if (!folder) return inbound;
  inbound.done = queueInbound(async () => {
    try {
      if (!still()) return;
      let found;
      try {
        found = await notesReferrers(folder, [movedName(move)]);
      } catch (e) {
        // Another folder chosen since is no failure: its links were never this move's.
        if (still() && (e as { code?: string }).code !== "folderChanged") error = errorText(e);
        return;
      }
      if (!still()) return;
      inbound.unchecked = found.skipped;
      const written = await writeInbound(folder, inboundChanges(found.notes, move, moved), still);
      inbound.rewrites = written.rewrites;
      inbound.skipped = written.skipped;
    } finally {
      inbound.finished = true;
    }
  });
  return inbound;
}
/**
 * Takes back the links `inbound` rewrote, once Undo put the item it moved at `back`, with the same
 * checks as the rewrite (`revertedInbound`), reading and writing only in the folder the rewrite wrote
 * to; the notes left as they were are reported. Queued after the rewrite, so each one is known.
 */
function revertInbound(inbound: Inbound, back: string, still: () => boolean): Promise<void> {
  return queueInbound(async () => {
    if (!inbound.rewrites.length || !still()) return;
    let read: Referrer[];
    try {
      read = await notesLinkTexts(
        inbound.folder,
        inbound.rewrites.map((rewrite) => rewrite.path),
      );
    } catch {
      read = [];
    }
    if (!still()) return;
    const texts = new Map(read.map((note) => [note.path, note]));
    let skipped = 0;
    const changes: InboundRewrite[] = [];
    for (const rewrite of inbound.rewrites) {
      const note = texts.get(rewrite.path);
      if (!note) {
        skipped++;
        continue;
      }
      const after = revertedInbound(note.text, rewrite, inbound.move, back);
      if (after !== note.text)
        changes.push({ path: rewrite.path, before: note.text, after, version: note.version });
    }
    skipped += (await writeInbound(inbound.folder, changes, still)).skipped;
    if (skipped && still()) {
      warning = t(`links.notRestored.${plural(skipped)}`, { count: skipped });
      succeeded = "";
    }
  });
}
/**
 * Writes `changes` in the folder of the token `folder` (`notesRewriteLinks`), answering the rewrites
 * written, those that replaced the version read, and how many notes were left as they were: edited
 * in the panel or a post-it, changed or gone since they were read, or failed. A note that already
 * held the new text counts as neither. A note shown in the list gets its new text while `still`.
 */
async function writeInbound(
  folder: string,
  changes: InboundRewrite[],
  still: () => boolean,
): Promise<{ rewrites: InboundRewrite[]; skipped: number }> {
  if (!changes.length) return { rewrites: [], skipped: 0 };
  let answers;
  try {
    answers = await notesRewriteLinks(
      folder,
      changes.map(({ path, after, version }) => ({ path, content: after, base: version })),
    );
  } catch {
    return { rewrites: [], skipped: changes.length };
  }
  const rewrites: InboundRewrite[] = [];
  let skipped = 0;
  let failure: unknown;
  changes.forEach((change, i) => {
    const answer = answers[i];
    if (answer?.outcome === "same") return;
    if (answer?.outcome !== "written" || !answer.version) {
      skipped++;
      failure ??= answer?.error;
      return;
    }
    rewrites.push(change);
    const shown = contents[change.path];
    if (shown && still())
      contents[change.path] = { ...shown, text: change.after, version: answer.version };
  });
  // A save that failed may have kept a version on disk: said as an editor's save says it, and
  // offered among the leftovers to restore.
  if (failure !== undefined && still()) {
    error = errorText(failure);
    try {
      const found = await notesLeftovers();
      if (still()) leftovers = found;
    } catch {}
  }
  return { rewrites, skipped };
}

/**
 * The delete notice leaves after 10 seconds in sight, as snackbars do. Time stops while the pointer
 * or focus is on it, so it can be read and used, and while the panel is hidden, so a delete just
 * before closing is still announced on the next open.
 */
const NOTICE_MS = 10_000;
let noticeTimer = 0;
let noticeLeft = NOTICE_MS;
let noticeSince = 0;
let noticeHovered = false;
let noticeFocused = false;
let noticeAway = false;
/** Preferences or the page covers the notes. */
let noticeCovered = false;
/** The move picker covers the notice, as a choice that may need its Undo is made. */
let noticeAsking = false;

function noticeRun() {
  noticePause();
  if (!removed || noticeHovered || noticeFocused || noticeAway || noticeCovered || noticeAsking)
    return;
  // Its time starts once it shows the counts of the links rewritten in other notes.
  if (untrack(() => removed?.moved?.inbound?.finished === false)) return;
  noticeSince = Date.now();
  noticeTimer = window.setTimeout(() => {
    removed = null;
  }, noticeLeft);
}

function noticePause() {
  if (!noticeTimer) return;
  window.clearTimeout(noticeTimer);
  noticeTimer = 0;
  noticeLeft -= Date.now() - noticeSince;
}

$effect(() => {
  if (!removed) return;
  noticeLeft = NOTICE_MS;
  noticeHovered = noticeFocused = false;
  noticeRun();
  return noticePause;
});

$effect(() => {
  if (!removed?.moved?.inbound?.finished) return;
  untrack(() => {
    noticeLeft = NOTICE_MS;
    noticeRun();
  });
});

$effect(() => {
  const covered = inactive || browser;
  if (covered === noticeCovered) return;
  noticeCovered = covered;
  untrack(() => (covered ? noticePause() : noticeRun()));
});

/** Waits for `question`, a dialog over the notice, with the notice's time stopped meanwhile. */
async function overNotice<T>(question: Promise<T>): Promise<T> {
  noticeAsking = true;
  noticePause();
  try {
    return await question;
  } finally {
    noticeAsking = false;
    noticeRun();
  }
}

/** Back in sight: the pointer moved or focus arrived while the panel was hidden. */
function noticeBack() {
  if (!noticeAway) return;
  noticeAway = false;
  noticeRun();
}
/** A delete's answer, also when only its pinned items could not follow; `problem` says so. */
async function removal(work: Promise<Removal>): Promise<Removal & { problem: string }> {
  try {
    return { ...(await work), problem: "" };
  } catch (e) {
    const failed = e as { code?: string } & Partial<Removal>;
    if (failed.code !== "pinnedNotRemoved") throw e;
    return {
      undo: failed.undo === true,
      trash: failed.trash ?? null,
      images: failed.images ?? 0,
      problem: errorText(e),
    };
  }
}
/**
 * What the notice says: where the item went, with the images that follow a note, or for a move the
 * links it rewrote in other notes.
 */
function removedText(item: NonNullable<typeof removed>): string {
  const params = { title: item.title, count: item.images };
  if (item.moved) {
    const into = folderOf(item.path);
    const said =
      item.moved.kind === "move"
        ? t(item.folder ? "moveFolder.done" : "move.done", {
            ...params,
            folder: into || t("move.root"),
          })
        : t(item.moved.kind === "archive" ? "archive.done" : "unarchive.done", params);
    const links = item.moved.inbound ? inboundText(item.moved.inbound) : "";
    return links ? `${said} ${links}` : said;
  }
  const many = item.images > 1;
  if (item.trash) {
    if (!item.images) return t("delete.trashed", params);
    return t(many ? "delete.trashedImages" : "delete.trashedImage", params);
  }
  if (item.folder) return t("deleteFolder.done", params);
  if (!item.images) return t("delete.done", params);
  return t(many ? "delete.doneImages" : "delete.doneImage", params);
}
/**
 * Deletes a note at once: to the Recycle Bin, or to the trash inside the notes folder where the
 * Recycle Bin cannot take it; the images only it references follow after the panel hides. The notice
 * offers Undo. Its editor is left first, the guarded way, so its text is saved before the delete and
 * nothing writes the note back afterwards; a conflict or error there stops the delete. The selection
 * moves to the next item, else the previous.
 */
async function deleteNote(card: Card) {
  return work.run(async () => {
    const issued = issue();
    // The folder may leave while the delete runs; its answer must not bring the title back.
    const still = sameFolder();
    if (deleting || card.url || blockFloatingChange(card.hit.path)) return;
    deleting = true;
    try {
      const title = card.hit.title;
      warning = "";
      error = "";
      let path = card.hit.path;
      if (editing && path === selected) {
        if (!(await leaveEditor())) return;
        path = leftPath;
      }
      if (blockFloatingChange(path)) return;
      deletingPath = path;
      // An editor open that started before is dropped when it answers.
      if (opening?.path === path) opening.cancelled = true;
      const session = panelSession;
      const at = keys.indexOf(path);
      const next = keys[at + 1] ?? keys[at - 1] ?? "";
      const { undo, trash, images, problem } = await removal(
        showDeleting(path, notesDelete(issued.chosen, path)),
      );
      if (!still()) return;
      // Deleted in the space before: nothing of it reaches the next one's list.
      removed = {
        path,
        title,
        folder: false,
        trash,
        undo: undo && session === panelSession,
        images,
      };
      renamedAway.add(path);
      forgetRemoved(path);
      delete contents[path];
      if (expanded === path) expanded = "";
      if (selection === path || active === path) selection = next;
      changed({ renames: [] });
      error = problem;
    } catch (e) {
      const failed = e as { code?: string; limitMb?: number };
      if (failed.code === "tooLarge") warning = t("delete.tooLarge", { limitMb: failed.limitMb });
      else error = errorText(e);
    } finally {
      deleting = false;
      deletingPath = "";
      deletingShown = "";
    }
  });
}
/**
 * Puts the deleted note or folder back where it was, with its pinned items, and any images that went
 * with it into the trash; it is a normal note or folder again. From the trash it takes a free name if
 * its own is taken.
 */
async function undoDelete() {
  return work.run(async () => {
    const issued = issue();
    const item = removed;
    if (!item) return;
    if (item.moved) return undoMove(item);
    error = "";
    let path = item.path;
    try {
      if (item.trash) path = await notesTrashRestore(issued.chosen, item.trash, true);
      else await notesUndoDelete(issued.chosen, item.path);
    } catch (e) {
      const failed = e as { code?: string; path?: string };
      error = errorText(e);
      if (failed.code === "undoUnavailable" || failed.code === "trashItemMissing") removed = null;
      // Only the pinned items or some images failed: the item is back. Otherwise, a taken name keeps
      // Undo to retry.
      if (failed.code === "imagesLeftInTrash") path = failed.path ?? path;
      else if (failed.code !== "pinnedNotRestored") return;
    }
    removed = null;
    const inside = `${item.path.toLowerCase()}/`;
    for (const name of renamedAway)
      if (name === item.path || (item.folder && name.toLowerCase().startsWith(inside)))
        renamedAway.delete(name);
    // Focus first: an empty selection on focus would pick the first item.
    list?.focus({ preventScroll: true });
    if (!item.folder) selection = path;
    changed({ renames: [] });
  });
}

let moving = false;
/** The note being moved, when not in the editor; it cannot open there meanwhile. */
let movingPath = "";
/**
 * Moves a note to the folder picked, creating the folder first when asked. The note keeps its file
 * name, or takes the next free one there, as a rename does. An edited note stays in its editor, which
 * follows it as for a rename: its text is saved first and later saves wait for the move, so none
 * recreates the old path. Its relative links then point at the same files from the new folder: in the
 * editor as an edit it saves, otherwise as a save that only applies to the moved text. Links other
 * notes hold to it follow afterwards (`rewriteInbound`).
 */
async function moveNote(card: Card) {
  return work.run(async () => {
    const issued = issue();
    // Its picker sits outside the inert list: none opens once a switch began.
    if (switching || moving || card.url || blockFloatingChange(card.hit.path)) return;
    moving = true;
    const from = card.hit.path;
    const current = sameSession();
    const still = sameFolder();
    try {
      const header = list?.querySelector(`.card[data-path="${CSS.escape(from)}"] header`);
      const all = (await notesFolders()).map((folder) => folder.path);
      // A switch that began meanwhile waits for this action: no dialog opens on it.
      if (choosing) return;
      const choice = await overNotice(
        movePicker.ask(card.hit.title, all, folderOf(from), header?.getBoundingClientRect(), list),
      );
      if (!choice || !notes.some((note) => note.path === from)) return;
      if (blockFloatingChange(from)) return;
      error = "";
      warning = "";
      if (choice.create) await notesCreateFolder(issued.chosen, choice.folder);
      // A rename under way enqueues its own rewrite, which must run before this move's paths change.
      await renamingTask;
      const token = await inboundToken();
      if (!still()) return;
      const moved = await relocateNote(
        issued,
        from,
        (taken) => movedPath(from, choice.folder, taken),
        (from, to, base) => notesMove(issued.chosen, from, to, base),
      );
      if (!moved || !still()) return;
      const inbound = rewriteInbound({ from, to: moved.to }, samePath(moved.to), still, token);
      if (!current()) return;
      removed = {
        path: moved.to,
        title: card.hit.title,
        folder: false,
        trash: null,
        undo: moved.identity !== null,
        images: 0,
        moved: { back: from, kind: "move", links: moved.links, identity: moved.identity, inbound },
      };
    } catch (e) {
      error = errorText(e);
    } finally {
      moving = false;
      movingPath = "";
    }
  });
}
/** How a move rewrites a note's links: `movedLinks`, or `revertedLinks` for its Undo. */
type Relinked = (
  text: string,
  from: string,
  to: string,
  folder?: { from: string; to: string },
) => string;
/**
 * Takes the note `from` to the path `pick` chooses among the notes' paths, through `run`, as Move
 * does: a taken name tries the next one `pick` gives, and an edited note stays in its editor while its
 * relative links follow, through `relink`. Answers the new path with the link rewrite made there, by
 * that path, and the identity `run` answered, for an Undo; null when the editor kept the note where
 * it was.
 */
async function relocateNote(
  issued: Issued,
  from: string,
  pick: (taken: string[]) => string,
  run: (from: string, to: string, base: string) => Promise<string | null>,
  relink: Relinked = movedLinks,
): Promise<{ to: string; links: Record<string, LinkRewrite>; identity: string | null } | null> {
  let identity: string | null = null;
  const go = async (version: string): Promise<string> => {
    const taken = notes.map((note) => note.path);
    for (let attempt = 0; attempt < 50; attempt++) {
      const to = pick(taken);
      try {
        identity = await run(from, to, version);
        changed({ renames: [[from, to]] });
        return to;
      } catch (e) {
        const code = (e as { code?: string }).code;
        // Only the pinned list stayed behind: the note moved, but without an Undo.
        if (code === "pinnedNotRenamed" || code === "pinnedNotRestored") {
          changed({ renames: [[from, to]] });
          error = errorText(e);
          return to;
        }
        if (code !== "renameConflict") throw e;
      }
      taken.push(to);
    }
    throw { code: "saveFailed", detail: from };
  };
  const links: Record<string, LinkRewrite> = {};
  await renamingTask;
  if (blockFloatingChange(from)) return null;
  if (editing && selected === from && editor) {
    const current = editor;
    let moved: string | null = null;
    let failed: unknown = null;
    // Registered as a rename: leaving the editor waits for the move and its link rewrite, so the
    // rewrite is saved before the editor closes.
    const task = (async () => {
      try {
        await current.rename(
          () => null,
          async (version, _retitled, rewrite) => {
            const to = await go(version);
            moved = to;
            const applied = rewrite((text) => {
              const next = relink(text, from, to);
              if (next === text) return null;
              links[to] = { before: text, after: next, path: from };
              return next;
            });
            if (!applied) delete links[to];
          },
        );
      } catch (e) {
        failed = e;
      }
    })();
    renamingTask = task;
    void task.finally(() => {
      if (renamingTask === task) renamingTask = null;
    });
    await task;
    // Thrown only to the caller, such as an Undo that ends its notice on `movedSince`: those waiting
    // for the rename task go on.
    if (failed) throw failed;
    return moved === null ? null : { to: moved, links, identity };
  }
  movingPath = from;
  // An editor open that started before is dropped when it answers.
  if (opening?.path === from) opening.cancelled = true;
  // The text moved is the one read here: Rust moves the note only while it holds this version.
  const note = await notesOpen(from);
  const to = await go(note.version);
  movingPath = to;
  const next = relink(note.text, from, to);
  if (next !== note.text) {
    // A conflict: the note changed since it was read, and that change is kept as it is.
    if ((await notesRewrite(issued.chosen, to, next, note.version)).status === "conflict")
      error = t("move.linksKept");
    else links[to] = { before: note.text, after: next, path: from };
  }
  return { to, links, identity };
}
/**
 * Archives a note into `_archived/`, keeping its folders, or brings an archived one back (decision
 * 0016), as Move takes it. Archiving also unpins it and closes its post-it. The notice offers Undo
 * until the panel hides, as for a delete; the selection moves on, since the note leaves the view.
 */
async function archiveNote(card: Card) {
  return work.run(async () => {
    const issued = issue();
    if (moving || card.url || blockFloatingChange(card.hit.path)) return;
    moving = true;
    const from = card.hit.path;
    const archiving = !isArchived(from);
    const current = sameSession();
    const still = sameFolder();
    try {
      error = "";
      warning = "";
      const at = keys.indexOf(from);
      const next = keys[at + 1] ?? keys[at - 1] ?? "";
      await renamingTask;
      const token = await inboundToken();
      if (!still()) return;
      const moved = await relocateNote(
        issued,
        from,
        (taken) => (archiving ? archivePath : unarchivePath)(from, taken),
        (from, to, base) =>
          (archiving ? notesArchive : notesUnarchive)(issued.chosen, from, to, base),
      );
      if (!moved) return;
      const { to, links, identity } = moved;
      if (archiving) {
        // A post-it may have followed the rename already, or not yet.
        closeFloating(from);
        closeFloating(to);
      }
      if (!still()) return;
      const inbound = rewriteInbound({ from, to }, samePath(to), still, token);
      if (!current()) return;
      const kind = archiving ? "archive" : "unarchive";
      removed = {
        path: to,
        title: card.hit.title,
        folder: false,
        trash: null,
        undo: identity !== null,
        images: 0,
        moved: { back: from, kind, links, identity, inbound },
      };
      if (selection === to && !(editing && selected === to)) selection = next;
    } catch (e) {
      error = errorText(e);
    } finally {
      moving = false;
      movingPath = "";
    }
  });
}
/**
 * Undo of a move, archive or unarchive, of a note or a folder: it goes back to the path it left, else
 * a free name there, creating that folder again if it was removed, with its pinned items, collapsed
 * state and floating windows, as a move takes them. Only the item moved goes, never another that took
 * its path since (`movedSince`, which ends the notice). Each note whose links the move rewrote, moved
 * or not, gets its exact text back while it still holds what the move wrote, otherwise its links
 * recomputed (`revertedLinks`, `revertInbound`), never over a change made since.
 * Undoing an unarchive is a plain move, so pinned items follow rather than being removed again.
 */
async function undoMove(item: NonNullable<typeof removed>) {
  return work.run(async () => {
    const issued = issue();
    const moved = item.moved;
    if (!moved || moving || deleting) return;
    if (!item.folder && blockFloatingChange(item.path)) return;
    moving = true;
    const still = sameFolder();
    const relink: Relinked = (text, from, to, folder) =>
      revertedLinks(text, moved.links[from], from, to, folder);
    try {
      error = "";
      warning = "";
      // Its rewrites end first, so each one is known and taken back, and no other is running.
      await moved.inbound?.done;
      await renamingTask;
      if (item.folder && editing && withinFolder(selected, item.path) && !(await leaveEditor()))
        return;
      if (inboundPending) await inboundQueue;
      if (!still()) return;
      let back: string;
      let at: string;
      if (item.folder) {
        const folder = await relocateFolder(
          issued,
          item.path,
          (taken) => movedFolderPath(moved.back, folderOf(moved.back), taken),
          relink,
          "",
          moved.identity,
        );
        if (!folder) return;
        at = folder.to;
        back = `folder:${at}`;
      } else {
        // Rust checks the identity on the note it holds for the rename: another that took the path
        // since stays put.
        const note = await relocateNote(
          issued,
          item.path,
          (taken) => movedPath(moved.back, folderOf(moved.back), taken),
          (from, to, base) =>
            (moved.kind === "archive" ? notesUnarchive : notesMove)(
              issued.chosen,
              from,
              to,
              base,
              moved.identity,
            ),
          relink,
        );
        if (!note) return;
        at = back = note.to;
      }
      removed = null;
      list?.focus({ preventScroll: true });
      selection = back;
      // Undo ends, and another move can start, only once its links in other notes are back.
      if (moved.inbound) await revertInbound(moved.inbound, at, still);
    } catch (e) {
      // A note gone from the listing since, such as deleted in Explorer, fails its read before Rust
      // can answer `movedSince`: that Undo can never succeed either. Other failures keep the notice.
      const gone =
        !item.folder &&
        !notes.some((note) => normalizePath(note.path) === normalizePath(item.path));
      error = gone ? errorText({ code: "movedSince" }) : errorText(e);
      if (gone || (e as { code?: string }).code === "movedSince") removed = null;
    } finally {
      moving = false;
      movingPath = "";
      movingFolder = "";
    }
  });
}

let datesConfirm: ConfirmDialog;
/** The `warning` text that reports a clean run, shown green; any other text is shown amber. */
let succeeded = $state("");
let datesBusy = $state(false);
async function addDates(path?: string, prefix?: string) {
  return work.run(async () => {
    if (datesBusy || choosing || switching) return;
    datesBusy = true;
    const current = generation;
    const issued = issue();
    try {
      error = "";
      if (!path) {
        const count = await notesMissingDates(issued.chosen, undefined, prefix);
        if (current !== generation) return;
        // Answered rather than ignored, so the click does not look broken.
        if (count === 0) {
          warning = succeeded = t("dates.missing", { count });
          return;
        }
        if (choosing) return;
        if (
          !(await datesConfirm.ask(t("dates.add"), t("dates.confirm", { count }), t("dates.add")))
        )
          return;
      }
      if (current !== generation || choosing) return;
      const report = await notesBackfillDates(issued.chosen, path, prefix);
      if (current === generation) {
        warning = backfillNotice(report);
        if (!report.skipped && !report.conflicted) succeeded = warning;
      }
    } catch (e) {
      if (current === generation) error = errorText(e);
    } finally {
      datesBusy = false;
    }
  });
}

let folderMenu: Menu;
let menuFolder = $state("");
let folderTarget: HTMLElement | null = null;
let deletingFolder = "";
const inDeletingFolder = (path: string) =>
  deletingFolder !== "" && path.toLowerCase().startsWith(`${deletingFolder.toLowerCase()}/`);
const folderHasFloatingEdit = (path: string) =>
  [...floatingEdits].some((note) => note.startsWith(`${normalizePath(path)}/`));
function openFolderMenu(
  event: MouseEvent | KeyboardEvent,
  path: string,
  target = event.currentTarget as HTMLElement,
) {
  if (
    event instanceof KeyboardEvent &&
    event.key !== "ContextMenu" &&
    !(event.key === "F10" && event.shiftKey)
  )
    return;
  event.preventDefault();
  event.stopPropagation();
  menuFolder = path;
  selection = `folder:${path}`;
  folderTarget = target;
  const rect = folderTarget.getBoundingClientRect();
  folderMenu.show({
    from: folderTarget,
    at:
      event instanceof MouseEvent
        ? { x: event.clientX, y: event.clientY }
        : { x: rect.left, y: rect.bottom },
  });
}
async function deleteFolder() {
  return work.run(async () => {
    const issued = issue();
    const still = sameFolder();
    if (deleting) return;
    deleting = true;
    deletingFolder = menuFolder;
    const path = menuFolder;
    try {
      error = "";
      warning = "";
      await renamingTask;
      if (editing && inDeletingFolder(selected) && !(await leaveEditor())) return;
      if (folderHasFloatingEdit(path)) {
        error = t("floating.editing");
        return;
      }
      if (opening && inDeletingFolder(opening.path)) opening.cancelled = true;
      // Only a folder with notes says where it went; an empty one is just gone.
      const hadNotes = notes.some((note) => inDeletingFolder(note.path));
      const { trash, problem } = await removal(notesDeleteFolder(issued.chosen, path));
      if (!still()) return;
      if (trash || hadNotes)
        removed = { path, title: path, folder: true, trash, undo: false, images: 0 };
      else if (removed && withinFolder(removed.path, path)) removed = null;
      for (const note of notes) {
        if (!inDeletingFolder(note.path)) continue;
        renamedAway.add(note.path);
        delete contents[note.path];
        if (expanded === note.path) expanded = "";
      }
      forgetRemoved(path);
      list?.focus({ preventScroll: true });
      changed({ renames: [] });
      error = problem;
    } catch (e) {
      error = errorText(e);
    } finally {
      deleting = false;
      deletingFolder = "";
    }
  });
}

/** The folder being moved; its notes cannot open in the editor meanwhile. */
let movingFolder = "";
/** The notice's Undo would bring a deleted note or folder back to `folder` or below it. */
const undoWithin = (folder: string) =>
  !!removed &&
  !removed.moved &&
  (removed.trash !== null || removed.undo) &&
  withinFolder(removed.path, folder);
const inMovingFolder = (path: string) => movingFolder !== "" && withinFolder(path, movingFolder);
/**
 * Moves a folder with everything in it into the folder picked, creating that folder first when asked.
 * It keeps its name, or takes the next free one there, as Move does a note (`relocateFolder`). The
 * notice offers Undo until the panel hides, as for a note.
 */
async function moveFolder(path: string) {
  return work.run(async () => {
    const issued = issue();
    if (switching || moving || deleting) return;
    moving = true;
    const current = sameSession();
    const still = sameFolder();
    try {
      error = "";
      warning = "";
      const all = (await notesFolders()).map((folder) => folder.path);
      const label = Array.from(list?.querySelectorAll<HTMLElement>("[data-folder]") ?? []).find(
        (element) => element.dataset.folder === path,
      );
      if (choosing) return;
      const choice = await overNotice(
        movePicker.ask(path, all, folderOf(path), label?.getBoundingClientRect(), list, path),
      );
      if (!choice) return;
      // Rust holds back the deletes of this panel session; a notice from the trash outlives it.
      if (undoWithin(path)) {
        error = t("error.folderUndoPending");
        return;
      }
      // Leaving an editor inside may name an untitled note, whose rewrite runs before the folder moves.
      await renamingTask;
      if (editing && withinFolder(selected, path) && !(await leaveEditor())) return;
      const token = await inboundToken();
      if (!still()) return;
      const moved = await relocateFolder(
        issued,
        path,
        (taken) => movedFolderPath(path, choice.folder, taken),
        movedLinks,
        choice.create ? choice.folder : "",
      );
      if (!moved || !still()) return;
      const to = moved.to;
      const inbound = rewriteInbound(
        { from: path, to, folder: true },
        (note) => withinFolder(note, to),
        still,
        token,
      );
      if (!current()) return;
      removed = {
        path: to,
        title: to.slice(to.lastIndexOf("/") + 1),
        folder: true,
        trash: null,
        undo: moved.identity !== null,
        images: 0,
        moved: { back: path, kind: "move", links: moved.links, identity: moved.identity, inbound },
      };
    } catch (e) {
      error = errorText(e);
    } finally {
      moving = false;
      movingFolder = "";
    }
  });
}
/**
 * Takes the folder `path` to the path `pick` chooses among the folders' paths, as Move folder does: a
 * taken name, or one where a pending Undo would put a deleted item back, tries the next one `pick`
 * gives. `create`: a folder to create first, the new parent. An editor on a note inside is left
 * first, the guarded way, and a post-it editing one stops the move; other post-its follow. Links
 * between notes inside still reach each other; each moved note's other relative links are rewritten
 * through `relink`, as a save that only applies to the moved text. Links in other notes are the
 * caller's (`rewriteInbound`). Answers the new path with the link rewrites made, by each note's new
 * path, and the folder's identity, for an Undo; null when it did not move. `undo`: the identity of
 * the move this takes back, as `notesMoveFolder` takes it. The caller clears `movingFolder`.
 */
async function relocateFolder(
  issued: Issued,
  path: string,
  pick: (taken: string[]) => string,
  relink: Relinked,
  create = "",
  undo: string | null = null,
): Promise<{ to: string; links: Record<string, LinkRewrite>; identity: string | null } | null> {
  await renamingTask;
  if (editing && withinFolder(selected, path) && !(await leaveEditor())) return null;
  if (folderHasFloatingEdit(path)) {
    error = t("floating.editing");
    return null;
  }
  movingFolder = path;
  if (opening && inMovingFolder(opening.path)) opening.cancelled = true;
  if (create) await notesCreateFolder(issued.chosen, create);
  const inside = notes.map((note) => note.path).filter((note) => withinFolder(note, path));
  const taken = (await notesFolders()).map((folder) => folder.path);
  let to = "";
  let identity: string | null = null;
  for (let attempt = 0; !to; attempt++) {
    if (attempt === 50) throw { code: "saveFailed", detail: path };
    const target = pick(taken);
    if (undoWithin(target)) {
      taken.push(target);
      continue;
    }
    try {
      identity = await notesMoveFolder(issued.chosen, path, target, undo);
      to = target;
    } catch (e) {
      const code = (e as { code?: string }).code;
      // Only the pinned list stayed behind: the folder moved.
      if (code === "pinnedNotRenamed") {
        to = target;
        error = errorText(e);
      } else if (code === "renameConflict") taken.push(target);
      else throw e;
    }
  }
  const depth = path.split("/").length;
  const renames = inside.map((from): [string, string] => [
    from,
    [to, ...from.split("/").slice(depth)].join("/"),
  ]);
  changed({ renames });
  if (selection === `folder:${path}`) selection = `folder:${to}`;
  const links: Record<string, LinkRewrite> = {};
  let kept = false;
  for (const [from, at] of renames) {
    try {
      const note = await notesOpen(at);
      const next = relink(note.text, from, at, { from: path, to });
      if (next === note.text) continue;
      // A conflict: the note changed since it was read, and that change is kept as it is.
      if ((await notesRewrite(issued.chosen, at, next, note.version)).status === "conflict")
        kept = true;
      else links[at] = { before: note.text, after: next, path: from, folder: path };
    } catch {
      kept = true;
    }
  }
  if (kept) error = t("moveFolder.linksKept");
  return { to, links, identity };
}

let cardMenu: Menu;
/** The card the right-click menu acts on. */
let menuCard = $state<Card | null>(null);
/** At `at`, from a right click, or under the card's header, from the keyboard. */
async function openMenu(card: Card, at?: { x: number; y: number }) {
  menuCard = card;
  selection = card.hit.path;
  await tick();
  const header = list?.querySelector(`.card[data-path="${CSS.escape(card.hit.path)}"] header`);
  const rect = header?.getBoundingClientRect();
  cardMenu.show({
    at: at ?? (rect ? { x: rect.left, y: rect.bottom } : undefined),
    // The edited card keeps its own focus: the editor or its title field.
    from: editing && card.hit.path === selected ? null : list,
  });
}
/**
 * A right click on a note card opens its menu. Text fields and the editor keep the native menu
 * for copy and paste, as does reading text that is selected.
 */
function contextMenu(event: MouseEvent) {
  if (event.defaultPrevented) return;
  const target = event.composedPath()[0];
  if (!(target instanceof Element)) return;
  const element = target.closest<HTMLElement>(".card[data-path]");
  const card = element && cardFor(element.dataset.path ?? "");
  if (!card || card.url || inField(event) || target.closest(".surface")) return;
  const selected = getSelection();
  if (selected && !selected.isCollapsed && element.contains(selected.anchorNode)) return;
  event.preventDefault();
  void openMenu(card, { x: event.clientX, y: event.clientY });
}

/** Removes a pinned item whose note is gone; the selection moves to the next item, else the previous. */
async function removeMissing(target: string) {
  const at = keys.indexOf(target);
  await pinnedAction((chosen) => pinnedRemove(chosen, target));
  if (selection === target) selection = keys[at] ?? keys[at - 1] ?? "";
}

/**
 * Rereads after a change on disk. The edited note is replaced only if its bytes changed, so a save of
 * the same text does not disturb it; a note that disappeared keeps its last content on screen.
 */
async function reload() {
  // A leave that read the note before the folder left must not put its text back afterwards.
  if (leaving) await leaving;
  const current = generation;
  const editRevision = editor?.snapshot();
  // A newer action made this read stale; reading again picks up the change for what is shown now.
  const stale = () => {
    if (current !== generation) again = true;
    return current !== generation;
  };
  const value = await notesFolder();
  if (stale()) return;
  if (value) setChoices(value.choices);
  switch (folderAction(folder?.state ?? null, value?.state ?? null, editing, !!editor?.dirty())) {
    case "keep":
      // Everything but the editor's text goes; reads in flight are dropped.
      generation++;
      folder = value;
      forget();
      editor?.folderLeft(value && value.state !== "available" ? value.state : "unavailable");
      return;
    case "close":
      editing = false;
      selected = "";
      opened = null;
      void releasePanelEdit();
      return refresh(value);
    case "open":
      return refresh(value);
    case "resume": {
      // Locking the vault cleared the claim in Rust. Recover it before retrying the draft.
      const draft = selected;
      const claimed = await reclaimPanelEdit(draft);
      if (stale()) return;
      // Refused: the draft waits under its notice, and the folder still shows unavailable, so
      // the next refresh claims it again. An editor that closed or moved on meanwhile leaves
      // nothing to wait for.
      if (!claimed && editing && selected === draft) return;
      folder = value;
      if (claimed) editor?.resume();
      notesLeftovers().then(
        (found) => {
          if (current === generation) leftovers = found;
        },
        () => {},
      );
    }
  }
  await relist(stale);
  if (stale()) return;
  const state = await pinnedList();
  if (stale()) return;
  pinned = state;
  await reloadContents(current);
  loadWanted();
  if (stale()) return;
  const path = selected;
  if (!path) return;
  const found = listingState(path, listing);
  // Its folder could not be read: the note may be there, so the editor stays as it is.
  if (found === "unread") return;
  if (found === "gone") {
    if (editing) editor?.missing();
    return;
  }
  const note = await notesOpen(path);
  if (stale()) return;
  if (note.version !== version) {
    if (editing && !editor?.reload(note, editRevision)) return;
    opened = note;
    version = note.version;
  }
}

let reloading: Promise<void> | null = null;
/** The latest reread loop and the generation it started on. */
let reloads = 0;
let reloadingAt = -1;
let again = false;

/** One reload at a time; changes during it cause one more. */
function changed(changes: NotesChanges) {
  if (changes.renames.length) {
    // A note kept from an unreadable folder follows the rename; a listing cannot tell it.
    knownChanges++;
    notes = renamedKnown(notes, changes.renames);
    void folderIndex
      .edit((index) => renameEntries(index, changes.renames))
      .then(() => indexVersion++);
  }
  for (const [from, to] of changes.renames) {
    if (opening?.path === from) opening.cancelled = true;
    renamedAway.add(from);
    renamedAway.delete(to);
    if (from in contents) {
      contents[to] = contents[from];
      delete contents[from];
    }
    if (expanded === from) expanded = to;
    if (selection === from) selection = to;
    if (selected !== from) continue;
    selected = to;
    editor?.moved(to);
    if (editing) void reclaimPanelEdit(to);
    generation++;
  }
  // A reread of the same generation picks this up; one of an older generation, as of the folder
  // before a switch whose read hangs, does not hold this one back, so a folder that leaves is
  // forgotten at once.
  if (reloading && reloadingAt === generation) {
    again = true;
    return;
  }
  const mine = ++reloads;
  reloadingAt = generation;
  reloading = (async () => {
    do {
      again = false;
      try {
        await reload();
      } catch (e) {
        if (mine !== reloads) return;
        if (editing) editor?.unavailable(e);
        else error = errorText(e);
      }
    } while (again && mine === reloads);
    if (mine === reloads) reloading = null;
  })();
}

/** Leave editing through its save guard before replacing the list. */
async function openPage(url: string) {
  if (!(await leaveEditor())) return false;
  await webOpen(url);
  return true;
}

function linkError(cause: unknown) {
  error = errorText(cause);
}

function openSystemLink(url: URL) {
  void openExternal(url.href).catch(linkError);
}

/** Opens a web or email link in the destination the gesture's `choice` names (`linkDestination`). */
async function openWebLink(url: URL, choice: "preferred" | "other") {
  if (linkDestination(url, choice, await preferredDestination()) === "system")
    await openExternal(url.href);
  else await openPage(url.href);
}

/** A link the note editor opened with Ctrl, Shift or a middle click. */
function editorLink(link: EditorLink, choice: "preferred" | "other") {
  if ("note" in link) void followNoteLink(selected, link.note).catch(linkError);
  else void openWebLink(link.url, choice).catch(linkError);
}

/** A click on a link in reading content; true if it was one. */
function linkClick(event: MouseEvent, note?: string): boolean {
  if (event.type === "auxclick" && event.button !== 1) return false;
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
  if (!link) return false;
  event.preventDefault();
  if (link.dataset.noteLink !== undefined) {
    if (note && linkAction(event, true) === "preferred")
      void followNoteLink(note, link.dataset.noteLink).catch(linkError);
    return true;
  }
  const href = link.getAttribute("href") ?? "";
  if (href.startsWith("#")) {
    if (event.type === "auxclick") return true;
    // The sanitizer only adds the prefix when it is not already present.
    const id = href.slice(1);
    const target = document.getElementById(id.startsWith("note-") ? id : `note-${id}`);
    if (target) revealTarget(target);
    target?.scrollIntoView();
  } else {
    const url = systemLink(href);
    const choice = note ? linkAction(event, true) : null;
    // The reader view is a page of the Browser: its links stay there unless Ctrl asks otherwise.
    if (url && !note) {
      if (event.ctrlKey || url.protocol === "mailto:") openSystemLink(url);
      else void openPage(url.href).catch(linkError);
    } else if (url && choice) void openWebLink(url, choice).catch(linkError);
  }
  return true;
}

let linkMenu: Menu;
let menuLink = $state.raw<
  { href: string; url: URL; destinations: LinkDestination[] } | { href: string; note: string }
>();

async function followNoteLink(source: string, href: string, epoch?: number) {
  const since = generation;
  if (!ready || choosing) return;
  const path = notePath(href, source);
  if (!path) return;
  if (!noteCard(path)) {
    warning = t("link.noteMissing");
    return;
  }
  if (!(await leaveEditor())) return;
  if (
    epoch !== undefined &&
    (!(await floatingEditCurrent(epoch)) || !floatingPaths.has(normalizePath(source)))
  )
    return;
  if (since !== generation || !ready || choosing) return;
  const card = noteCard(path);
  if (!card) {
    warning = t("link.noteMissing");
    return;
  }
  if (warning === t("link.noteMissing")) warning = "";
  followed = { path: card.hit.path, query };
  await setLevel(card, "expanded");
  await tick();
  if (since === generation && expanded === card.hit.path) {
    list?.focus({ preventScroll: true });
    reveal(card.hit.path);
  }
}

/** Counts link menu requests, so a closing or a newer request drops one still asking. */
let linkMenuRequest = 0;
function closeLinkMenu() {
  linkMenuRequest++;
  if (!menuLink) return;
  menuLink = undefined;
  linkMenu?.close();
}

async function openLinkMenu(
  event: MouseEvent | KeyboardEvent,
  href: string,
  from: HTMLElement,
  at?: { x: number; y: number },
  note?: string,
) {
  const url = systemLink(href);
  if (!note && !url) return;
  event.preventDefault();
  event.stopPropagation();
  const request = ++linkMenuRequest;
  let target: typeof menuLink;
  if (note) target = { href, note };
  else if (url) {
    try {
      target = { href, url, destinations: menuDestinations(url, await preferredDestination()) };
    } catch (e) {
      if (request === linkMenuRequest) linkError(e);
      return;
    }
  }
  if (request !== linkMenuRequest) return;
  if (!at) {
    const rect = from.getBoundingClientRect();
    at =
      event instanceof MouseEvent
        ? { x: event.clientX, y: event.clientY }
        : { x: rect.left, y: rect.bottom };
  }
  menuLink = target;
  await tick();
  if (menuLink === target && from.isConnected) linkMenu.show({ at, from });
}

let imageMenu: Menu;
/** The note image the image menu acts on. */
let menuImage = $state<HTMLElement | null>(null);
function closeImageMenu() {
  if (!menuImage) return;
  menuImage = null;
  imageMenu?.close();
}
async function openImageMenu(event: MouseEvent | KeyboardEvent, image: HTMLElement) {
  event.preventDefault();
  event.stopPropagation();
  // Opening the menu dismisses the side preview, which listens for it.
  const rect = image.getBoundingClientRect();
  const at =
    event instanceof MouseEvent
      ? { x: event.clientX, y: event.clientY }
      : { x: rect.left, y: rect.bottom };
  menuImage = image;
  await tick();
  // Focus returns to a focused thumbnail, else to the list.
  const from = image === document.activeElement ? image : list;
  if (menuImage === image && image.isConnected) imageMenu.show({ at, from });
}
function floatImage(image: HTMLElement) {
  if (!image.isConnected) return;
  error = "";
  void work
    .run(() => openFloating(image, chosen()))
    .catch((e) => {
      error = errorText(e);
    });
}
/** The images open floating windows show, normalized as Rust compares them. */
let floatingPaths = $state<ReadonlySet<string>>(new Set());
let floatingEdits = $state<ReadonlySet<string>>(new Set());
const editingInFloat = (path: string) => floatingEdits.has(normalizePath(path));
function blockFloatingChange(path: string) {
  if (!editingInFloat(path)) return false;
  error = t("floating.editing");
  return true;
}
const showFloating = (paths: string[]) => {
  floatingPaths = new Set(paths.map(normalizePath));
};
const isFloating = (image: HTMLElement) =>
  floatingPaths.has(normalizePath(image.dataset.image ?? ""));
/** Opens `image` as a floating window or, with `toggle`, closes the one that shows it. */
function toggleFloating(image: HTMLElement, toggle: boolean) {
  preview.dismiss();
  const path = image.dataset.image;
  if (toggle && path && isFloating(image)) {
    void work
      .run(() => floatingClosePath(chosen(), path))
      .catch((e) => {
        error = errorText(e);
      });
  } else floatImage(image);
}

const noteFloats = (card: Card) => floatingPaths.has(normalizePath(card.hit.path));
function closeFloating(path: string) {
  void work
    .run(() => floatingClosePath(chosen(), path))
    .catch((e) => {
      error = errorText(e);
    });
}
/** Opens the note as a post-it beside its card, or closes the one that shows it. */
function toggleNoteFloating(card: Card) {
  if (noteFloats(card)) return closeFloating(card.hit.path);
  openNoteFloating(card.hit.path, null);
}
/** Opens one section of the note as a post-it, or shows it in the note's open post-it. */
function floatSection(card: Card, key: string) {
  openNoteFloating(card.hit.path, key);
}
function openNoteFloating(path: string, section: string | null) {
  const header = list?.querySelector(`.card[data-path="${CSS.escape(path)}"] header`);
  const box = header?.getBoundingClientRect();
  const rect: [number, number, number, number] = box
    ? [Math.round(box.left), Math.round(box.top), Math.round(box.width), Math.round(box.height)]
    : [0, 0, 0, 0];
  error = "";
  void work
    .run(() => floatingOpenNote(chosen(), path, rect, section))
    .catch((e) => {
      error = errorText(e);
    });
}
function revealInExplorer(path: string, folder = false) {
  error = "";
  void work.run(() => notesReveal(chosen(), path, folder)).catch(linkError);
}
/** Runs a card menu item on `card`, from its menu or its post-it's. */
function cardAction(card: Card, action: NoteMenuAction) {
  switch (action) {
    case "rename":
      return void editTitle(card.hit.path);
    case "pin":
    case "unpin":
      return void pinOrUnpin(card);
    case "move":
      return void moveNote(card);
    case "archive":
      return void archiveNote(card);
    case "float":
      return toggleNoteFloating(card);
    case "addDates":
      return void addDates(card.hit.path);
    case "reveal":
      return revealInExplorer(card.hit.path);
    case "delete":
      return void deleteNote(card);
  }
}
/**
 * The card of the note at `path`, as Rust spells it, whether the list shows it or not (a search, a
 * collapsed group or the archive may hide it): a post-it acts on its note as on its card.
 */
function noteCard(path: string): Card | undefined {
  const key = normalizePath(path);
  const note = notes.find((entry) => normalizePath(entry.path) === key);
  if (!note) return;
  const shown = cardFor(note.path);
  if (shown) return shown;
  const entry = folderIndex.index.get(note.path);
  return {
    hit: {
      path: note.path,
      title: entry?.title ?? note.name,
      tags: entry?.tags ?? [],
      url: entry?.url,
      modified: entry?.modified ?? note.modified,
      snippet: null,
    },
    pinned: pinned.items.some((item) => item.kind === "note" && item.target === note.path),
    level: "line",
    gone: false,
  };
}
/**
 * A post-it asked to act on its note: to edit it ("Open in panel"), or an item of its card menu,
 * run as from the note's card. A request that reaches the panel after another folder was chosen,
 * or while one is, names a note of the folder before: the caller drops it. Pin and Unpin say which
 * one the post-it showed, so a panel that has not heard of a change yet does not undo it.
 * Menu items are checked again here, after the waits on the way: the folder must still be the
 * post-it's, and a post-it must still show `path`, so a note renamed meanwhile, or another note that
 * took its old name, is never acted on.
 */
export async function noteAction({ path, epoch, action, href }: NoteRequest) {
  if (action === "followLink" || action === "copyLink") {
    if (!href || !(await floatingEditCurrent(epoch)) || !floatingPaths.has(normalizePath(path)))
      return;
    if (action === "followLink") return followNoteLink(path, href, epoch);
    if (notePath(href, path)) await clipboardWrite(href);
    return;
  }
  if (action !== "edit") {
    if (!(await floatingEditCurrent(epoch))) return;
    if (!floatingPaths.has(normalizePath(path))) return;
  }
  if (action === "edit" || action === "rename")
    return editFromFloat(path, epoch, action === "rename");
  const card = noteCard(path);
  if (!card) return;
  if (action === "pin" || action === "unpin")
    return cardAction({ ...card, pinned: action === "unpin" }, action);
  cardAction(card, action);
}
/**
 * Shows the post-it's note expanded in the editor, leaving the page, the reader view and any other
 * note being edited; with `title`, in its title field, as F2 does. The folder is checked again after
 * leaving the editor, which may wait for the user, against the generation taken before asking: a
 * folder chosen after the answer bumps it, and `edit` drops the note.
 */
async function editFromFloat(path: string, epoch: number, title: boolean) {
  if (title && blockFloatingChange(path)) return;
  const current = () => editing && normalizePath(selected) === normalizePath(path);
  if (current() && !title) {
    editor?.focus();
    return;
  }
  if (!current()) {
    if (!(await leaveEditor())) return;
    if (title && blockFloatingChange(path)) return;
    const since = generation;
    if (!(await floatingEditCurrent(epoch))) return;
    await openInEditor(path, since);
    if (since === generation) reveal(path);
  }
  if (title && current()) await focusTitle();
}

let tools = $state<HTMLElement>();
let list = $state<HTMLElement>();
// Selection changes reveal their destination; remounting a card after editing must not scroll it.
$effect(() => {
  const key = active;
  untrack(() => {
    void tick().then(() => {
      const card = list?.querySelector<HTMLElement>(`.card[data-path="${CSS.escape(key)}"]`);
      card?.scrollIntoView({ block: "nearest" });
    });
  });
});
const bar = () => tools?.querySelector("input");
export function focusSearch() {
  void tick().then(() => {
    bar()?.focus({ preventScroll: true });
    bar()?.select();
  });
}

/** Clearing follows typing through the editor save guard. */
function clearQuery() {
  if (browser) {
    addressEditing = true;
    address = "";
  } else query = "";
  noteSearchTyped = false;
  completionCaret = null;
  completionDismissed = true;
  completionSelection = 0;
  showingHistory = false;
  selection = "";
  preview.dismiss();
  void leaveEditor();
  bar()?.focus({ preventScroll: true });
}

/** Typing searches: the edited card is left the guarded way and stays expanded, reading. */
function typed(event: Event) {
  updateCompletion(event);
  showingHistory = false;
  if (browser) addressEditing = true;
  selection = "";
  preview.dismiss();
  void leaveEditor();
}

/** About three lines of the list's text: one ↑ or ↓ step inside a long expanded card. */
function lineStep(element: HTMLElement): number {
  return 3 * (Number.parseFloat(getComputedStyle(element).lineHeight) || 20);
}

/** ↑ / ↓ scroll a long expanded card before leaving it; with Alt they always move the selection. */
function arrow(event: KeyboardEvent) {
  const down = event.key === "ArrowDown";
  const card = cardFor(active);
  if (!event.altKey && list && card?.level === "expanded") {
    const element = list.querySelector(`.card[data-path="${CSS.escape(card.hit.path)}"]`);
    if (element) {
      const delta = arrowScroll(
        element.getBoundingClientRect(),
        list.getBoundingClientRect(),
        down,
        lineStep(list),
      );
      if (delta) {
        list.scrollBy({ top: delta });
        return;
      }
    }
  }
  selection = move(keys, active, down ? 1 : -1);
  syncNotePreview();
}

/** An explicit close leaves editing first, the guarded way; on a conflict or error the panel stays. */
async function closePanel() {
  if (await leaveEditor()) await panelClose();
}

/**
 * Esc, in layers: leave editing; return to the bar; from the bar, close
 * the panel. A pinned panel stays shown and returns focus to the previous app.
 */
function escapeKey(inBar: boolean) {
  if (showingHistory) {
    showingHistory = false;
    addressEditing = false;
    selection = "";
    return;
  }
  if (browser && editing && !inBar) {
    void leaveByKeyboard();
    return;
  }
  const input = bar();
  if (browser) {
    if (addressEditing) {
      addressEditing = false;
      address = pageUrl;
      selection = "";
      input?.focus();
    } else void closePanel();
    return;
  }
  switch (escapeAction(editing, inBar)) {
    case "leaveEditor":
      void leaveByKeyboard();
      return;
    case "focusSearch":
      input?.focus({ preventScroll: true });
      input?.select();
      return;
    case "close":
      void closePanel();
  }
}

/** List keys, from the search bar (`inBar`) or from anywhere in the panel outside a text field. */
function listKey(event: KeyboardEvent, inBar: boolean) {
  if (!list && !shownWebItems.length && event.key !== "Escape") return;
  const modified = event.ctrlKey || event.shiftKey || event.metaKey;
  switch (event.key) {
    case "Escape":
      // Before the field's own Esc, which would leave it.
      event.preventDefault();
      event.stopPropagation();
      escapeKey(inBar);
      return;
    case "ArrowDown":
    case "ArrowUp":
      if (
        event.ctrlKey &&
        !event.altKey &&
        !event.shiftKey &&
        !event.metaKey &&
        !browser &&
        event.target === list
      ) {
        event.preventDefault();
        selection = jumpSection(listRows, active, event.key === "ArrowUp" ? -1 : 1);
        syncNotePreview();
        return;
      }
      if (
        event.altKey &&
        event.shiftKey &&
        !event.ctrlKey &&
        !event.metaKey &&
        !browser &&
        !editing
      ) {
        const entries = model.pinned.map(entryKey);
        const at = entries.indexOf(active);
        const to = entries[at + (event.key === "ArrowUp" ? -1 : 1)];
        if (at >= 0) {
          event.preventDefault();
          if (to) void reorder(active, to);
        }
        return;
      }
      if (modified) return;
      event.preventDefault();
      arrow(event);
      return;
    case "PageDown":
    case "PageUp":
      if (modified || event.altKey || !list) return;
      event.preventDefault();
      list.scrollBy({ top: (event.key === "PageDown" ? 0.9 : -0.9) * list.clientHeight });
      return;
    case "ArrowRight":
    case "ArrowLeft": {
      if (modified || event.altKey) return;
      // In the bar the arrows move the caret; they open and close only from its natural place, the end.
      if (inBar && !caretAtEnd(event)) return;
      if (selectedGroup && "group" in selectedGroup) {
        event.preventDefault();
        void toggleGroup(selectedGroup.group.key, event.key === "ArrowLeft");
        return;
      }
      const card = cardFor(active);
      const level = card && (event.key === "ArrowRight" ? deeper(card) : shallower(card));
      if (!card || !level) return;
      event.preventDefault();
      void setLevel(card, level);
      return;
    }
    case " ":
      if (inBar || modified || event.altKey || !selectedGroup || !("group" in selectedGroup))
        return;
      event.preventDefault();
      void toggleGroup(selectedGroup.group.key);
      return;
    case "Enter": {
      event.preventDefault();
      if (!modified && !event.altKey && selectedGroup && "group" in selectedGroup) {
        void toggleGroup(selectedGroup.group.key);
        return;
      }
      if (event.ctrlKey) {
        if (!browser && intent === null && ready && query.trim()) void create(creationText(query));
        return;
      }
      const webEntry = shownWebItems.find((entry) => entry.key === active);
      if (webEntry) {
        void activateWeb(webEntry);
        return;
      }
      if (active === "archived") {
        showArchived();
        return;
      }
      if (active === "other-spaces") {
        void searchOtherSpaces();
        return;
      }
      const other = otherMatches.find((match) => otherKey(match) === active);
      if (other) {
        void openOther(other);
        return;
      }
      const action = enter(model, active);
      if (action?.action === "create") void create(action.text);
      else if (action?.action === "remove") void removeMissing(action.target);
      else if (action?.action === "openPage") {
        void openPage(action.url).catch((e) => {
          error = errorText(e);
        });
      } else if (action) {
        const card = cardFor(action.path);
        if (card) void setLevel(card, "expanded");
      }
      return;
    }
    case "Delete": {
      // Ctrl+Delete deletes the next word in the bar, as in any text field.
      if (event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey && !inBar) {
        const card = cardFor(active);
        if (!card || card.url) return;
        event.preventDefault();
        if (!event.repeat) void deleteNote(card);
        return;
      }
      const action = enter(model, active);
      if (modified || event.altKey || action?.action !== "remove") return;
      if (inBar && !caretAtEnd(event)) return;
      event.preventDefault();
      void removeMissing(action.target);
      return;
    }
    case "ContextMenu":
    case "F10": {
      if (inBar || !linkMenuKey(event)) return;
      if (active.startsWith("folder:")) {
        const target = Array.from(list?.querySelectorAll<HTMLElement>("[data-folder]") ?? []).find(
          (element) => element.dataset.folder === active.slice(7),
        );
        if (target) openFolderMenu(event, active.slice(7), target);
        return;
      }
      const card = cardFor(active);
      if (!card || card.url) return;
      event.preventDefault();
      void openMenu(card);
      return;
    }
  }
  // Type to search: the key lands in the bar once it has the focus. Space stays with buttons.
  const printable = event.key.length === 1 && event.key !== " ";
  if (!inBar && printable && !event.ctrlKey && !event.altKey && !event.metaKey) bar()?.focus();
}

/** The key's field has its caret at the end with nothing selected, where the key edits nothing. */
function caretAtEnd(event: KeyboardEvent): boolean {
  const input = event.target;
  return (
    !(input instanceof HTMLInputElement) ||
    (input.selectionStart === input.selectionEnd && input.selectionEnd === input.value.length)
  );
}

/** The search bar's keys. Runs in capture, before the field's own Esc. */
function barKey(event: KeyboardEvent) {
  if (!(event.target instanceof HTMLInputElement) || event.isComposing) return;
  if (
    completionItems.length &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    !event.shiftKey
  ) {
    if (["ArrowDown", "ArrowUp", "Enter", "Tab", "Escape"].includes(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") completionDismissed = true;
      else if ((event.key === "Enter" || event.key === "Tab") && createSelected && creation)
        void create(creation.text);
      else if (event.key === "Enter" || event.key === "Tab")
        void acceptCompletion(completionItems[completionSelection] ?? completionItems[0]);
      else
        completionSelection =
          (completionSelection + (event.key === "ArrowDown" ? 1 : -1) + completionCount) %
          completionCount;
      return;
    }
  }
  if (
    event.key === "ArrowDown" &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.shiftKey &&
    !event.metaKey &&
    downOpensHistory(browser, shownWebItems.length)
  ) {
    // Without history, ↓ keeps moving through the notes.
    const first = historyEntries(history)[0];
    if (first) {
      event.preventDefault();
      showingHistory = true;
      addressEditing = browser;
      selection = first.key;
      return;
    }
  }
  // The address always holds the page URL: Esc keeps reverting it or closing the panel.
  if (
    !document.querySelector("dialog[open], [popover]:popover-open") &&
    clearsSearch(event, inputQuery, !browser && $escapeClearsSearch)
  ) {
    event.preventDefault();
    event.stopPropagation();
    clearQuery();
    return;
  }
  listKey(event, true);
}

/** The editor's find and replace fields, in its shadow root. */
const inNoteSearch = (event: KeyboardEvent) =>
  event
    .composedPath()
    .some((node) => node instanceof HTMLElement && node.classList.contains("note-search"));

/** A text field or the editor keeps its keys; the editor sits in a shadow root. */
function inField(event: Event): boolean {
  const target = event.composedPath()[0];
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input, textarea, select"))
  );
}

function shortcut(event: KeyboardEvent) {
  if (
    inactive ||
    switching ||
    shortcutOpen?.() ||
    isNoteDialogOpen() ||
    event.defaultPrevented ||
    event.isComposing
  )
    return;
  if (
    browser &&
    !tools?.contains(event.target as Node) &&
    !(event.ctrlKey && event.key.toLowerCase() === "f")
  ) {
    if (event.key === "Escape") {
      event.preventDefault();
      void panelClose();
    }
    return;
  }
  const input = bar();
  const inBar = input !== undefined && input !== null && event.target === input;
  if (
    clearsSearchOutsideField(event, {
      browser,
      overlayOpen: !!document.querySelector("dialog[open], [popover]:popover-open"),
      editable: searchClearInEditable(event),
    })
  ) {
    event.preventDefault();
    event.stopPropagation();
    clearQuery();
    return;
  }
  const field = !inBar && inField(event);
  const ctrl = event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
  const key = event.key.toLowerCase();
  if (event.target instanceof HTMLMediaElement && key !== "tab" && key !== "escape") return;
  // Cycle panel areas and expanded note controls without leaving the WebView.
  if (
    key === "tab" &&
    (!field ||
      (event.target instanceof HTMLElement &&
        event.target.closest(".note-order, .card.expanded .body input:enabled"))) &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    list &&
    input
  ) {
    // Recovery actions (leftovers, a deleted pinned list) sit between the bar and the cards.
    const stops = [
      input,
      ...(tools?.querySelectorAll<HTMLElement>("button") ?? []),
      ...document.querySelectorAll<HTMLElement>(
        ".notice button, .leftover button, .restore button",
      ),
      ...(!browser
        ? [
            list,
            ...list.querySelectorAll<HTMLElement>(
              ".note-order > button, .card.expanded .body :is(a[href], .image-thumb, input:enabled, summary, .pdf-card, audio, video)",
            ),
          ]
        : []),
      ...document.querySelectorAll<HTMLElement>("main > header button"),
      ...document.querySelectorAll<HTMLElement>("main > .resize"),
    ];
    const target = event.target as HTMLElement;
    const reachable = stops.filter((stop) => stop.getClientRects().length);
    const own = reachable.indexOf(target);
    const at = own >= 0 ? own : list.contains(target) ? reachable.indexOf(list) : -1;
    if (at >= 0) {
      event.preventDefault();
      reachable[(at + (event.shiftKey ? reachable.length - 1 : 1)) % reachable.length].focus();
      return;
    }
  }
  // In the editor, Ctrl+D selects the next occurrence instead.
  if (!browser && ctrl && key === "d" && !field) {
    const card = cardFor(active);
    if (!card) return;
    event.preventDefault();
    // Held down, the key repeats: one press is one toggle.
    if (!event.repeat) void pinOrUnpin(card);
    return;
  }
  // In the editor, Ctrl+M stays CodeMirror's.
  if (!browser && ctrl && key === "m" && !field) {
    if (active.startsWith("folder:")) {
      event.preventDefault();
      if (!event.repeat) void moveFolder(active.slice(7));
      return;
    }
    const card = cardFor(active);
    if (!card || card.url) return;
    event.preventDefault();
    if (!event.repeat) void moveNote(card);
    return;
  }
  if (!browser && opensSwitcher(event) && switcherShown($spaces)) {
    event.preventDefault();
    switcher?.show();
    return;
  }
  // Not over a dialog: its answer would act on a note of the space before, resolved in the next.
  const space =
    browser || document.querySelector("dialog[open]") ? null : spaceAtKey(event, $spaces);
  if (space) {
    event.preventDefault();
    if (!event.repeat) void switchSpace(space);
    return;
  }
  if (!browser && ctrl && key === "e") {
    const path = editing ? selected : (cardFor(active)?.hit.path ?? expanded);
    if (!path || cardFor(path)?.url) return;
    event.preventDefault();
    if (editing) void leaveByKeyboard();
    else void edit(path);
    return;
  }
  const plain = !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
  const inEditor =
    editing &&
    event
      .composedPath()
      .some((node) => node instanceof HTMLElement && node.classList.contains("cm-content"));
  if (!browser && plain && key === "f2" && (!field || inEditor)) {
    const path = inEditor ? selected : cardFor(active)?.hit.path;
    if (!path || cardFor(path)?.url) return;
    event.preventDefault();
    void editTitle(path);
    return;
  }
  // Ctrl+F in the editor finds in the note; from that search, it comes here.
  if (ctrl && key === "f" && (!field || inNoteSearch(event))) {
    event.preventDefault();
    input?.focus();
    input?.select();
    return;
  }
  // Let focused reading controls handle Enter.
  if (
    event.key === "Enter" &&
    event.target instanceof HTMLElement &&
    event.target.matches("a[href], .image-thumb")
  )
    return;
  // The bar's keys ran in capture.
  if (!inBar && !field) listKey(event, false);
}

onMount(() => {
  void loadEscapeClearsSearch().catch(() => {});
  void loadNoteSearchSuggestions().catch(() => {});
  void loadNotePreviewMode().catch(() => {});
  // Refresh after midnight and after a suspended machine resumes, without remounting cards.
  const clock = window.setInterval(() => {
    relativeNow = Date.now();
  }, 30_000);
  // A watcher still flushing after a switch speaks of the folder before.
  const unlisten = onNotesChanged((changes) => {
    if (!staleNotice(changes.chosen, chosen())) changed(changes);
  });
  // A kept space that left, or whose settings changed, is forgotten at once (decision 0009).
  const keptGone = onSpaceCacheGone((gone) => spacesKept.drop(gone.space, gone.folderId));
  const stopPreview = preview.attach();
  const dragCancel = onPanelDragCancel((id) => {
    if (press?.id === id) void finishPointerDrag(false);
  });
  void floatingList()
    .then(showFloating)
    .catch(() => {});
  const floatingChanged = onFloatingPaths(showFloating);
  const showEditing = (paths: string[]) => {
    floatingEdits = new Set(paths.map(normalizePath));
  };
  void floatingEditing()
    .then(showEditing)
    .catch(() => {});
  const floatingEditingChanged = onFloatingEditing(showEditing);
  // A post-it asks to edit the note edited here: the edit moves there once this editor saved.
  const releaseAsked = onFloatingReleasePanelEdit(async ({ request, path }) => {
    releaseRequests++;
    const target = normalizePath(path);
    if (opening && normalizePath(opening.path) === target) opening.cancelled = true;
    try {
      const matches = editing && normalizePath(selected) === target;
      const left = !matches || (await leaveEditor().catch(() => false));
      await floatingPanelReleased(request, path, left);
    } catch (e) {
      error = errorText(e);
    } finally {
      releaseRequests--;
    }
  });
  panelClaim = releaseAsked.then(() => floatingPanelEdit(null));
  void panelClaim.catch((e) => {
    error = errorText(e);
  });
  // Chosen in the page's native context menu.
  const captureChosen = onWebCapture((choice) => void capturePage(choice));
  // Hiding leaves editing through its save guard, keeping search, expansion and list position.
  const hidden = onPanelHidden((ended) => {
    preview.closed();
    // Other spaces' matches go with the panel: one of them may lock unwatched meanwhile (0009).
    otherResults = null;
    void finishPointerDrag(false);
    // A drag cancelled over the panel may never say it left.
    dragIn = false;
    dropZone = null;
    noteSearchTyped = false;
    filterMenu?.close();
    closeLinkMenu();
    closeImageMenu();
    // The panel forgot a note deleted to the Recycle Bin; one in the trash can still come back.
    if (!removed?.trash) removed = null;
    noticeAway = true;
    noticePause();
    warning = "";
    panelSession++;
    stopScrolling();
    // The deleted notes' images go only once the note left open is saved, which may just have
    // gained a link to one; a conflict keeps them for a later hide, an error where they are.
    void leaveEditor().then((left) => {
      if (left) notesSendPending(ended).catch(() => {});
    });
    // A folder that could not be read may send no event when it can be again, such as when a lock
    // ends: the next opening shows a fresh listing.
    if (listing.skipped.length) changed({ renames: [] });
    // WebView2 keeps its inner focus after Windows moves the foreground away: without this, a
    // hover-opened panel would show a focused bar and caret while it has no focus.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  });
  // The shortcut goes to the search bar with its text selected, so typing replaces it; pressed with
  // the bar already focused, it closes the panel.
  const search = onPanelSearch((toggle) => {
    if (inactive) return;
    const input = bar();
    if (toggle && (!input || document.activeElement === input)) {
      void closePanel();
      return;
    }
    input?.focus({ preventScroll: true });
    input?.select();
  });
  notesFolder().then(
    (value) => {
      // Known before the listing, which may hang on a share: a switch replaces it (`generation`).
      folderRead = true;
      // `refresh` fails only while its read is still the latest.
      refresh(value).catch((e) => {
        error = errorText(e);
      });
    },
    (e) => {
      // Failed, a switch is still a fresh read; failed after one, it says nothing.
      folderRead = true;
      if (latestChoices < 0) error = errorText(e);
    },
  );
  void loadSpaces().catch(() => {});
  return () => {
    window.clearInterval(clock);
    void finishPointerDrag(false);
    stopPreview();
    void dragCancel.then((stop) => stop());
    void unlisten.then((stop) => stop());
    void keptGone.then((stop) => stop());
    void hidden.then((stop) => stop());
    void search.then((stop) => stop());
    void captureChosen.then((stop) => stop());
    void floatingChanged.then((stop) => stop());
    void floatingEditingChanged.then((stop) => stop());
    void releaseAsked.then((stop) => stop());
  };
});
</script>

{#snippet webSuggestion(entry: WebEntry, inList: boolean, current: boolean)}
  <button class="suggestion" class:in-list={inList} class:selected={active === entry.key} tabindex="-1" aria-current={current && active === entry.key || undefined} onclick={() => activateWeb(entry)}
    {@attach (element) => { if (active === entry.key) element.scrollIntoView({ block: "nearest" }); }} aria-label={webLabel(entry)}><Icon name={entry.key.startsWith("web:history:") ? "restore" : entry.kind === "open" ? "globe" : "search"} /><span>{entry.text}</span></button>
{/snippet}

<svelte:document onpaste={pasteImage} />
<svelte:window ondragenter={dragOverPanel} ondragover={dragOverPanel} ondragleave={dragLeavePanel} ondrop={dropOnPanel} onkeydown={shortcut} onpointermove={noticeBack} onfocus={noticeBack} onblur={() => { addressEditing = false; showingHistory = false; stopScrolling(); preview.selectNote(null); }} />

<MovePicker bind:this={movePicker} />
<ConfirmDialog bind:this={datesConfirm} />
<Menu bind:this={folderMenu} label={t("deleteFolder.menu")} ontoggle={(open) => { if (!open) menuFolder = ""; }}>
  {@const prefix = menuFolder}
  <button role="menuitem" tabindex="-1" disabled={datesBusy} onclick={() => addDates(undefined, prefix)}>{t("dates.add")}</button>
  {@const blocked = folderHasFloatingEdit(menuFolder)}
  <button role="menuitem" tabindex="-1" disabled={blocked} title={blocked ? t("floating.editing") : undefined} onclick={() => moveFolder(prefix)}>{t("moveFolder.menu")}<kbd>Ctrl+M</kbd></button>
  <hr />
  <button role="menuitem" tabindex="-1" onclick={() => revealInExplorer(prefix, true)}>{t("menu.reveal")}</button>
  <hr />
  <button role="menuitem" tabindex="-1" disabled={blocked} title={blocked ? t("floating.editing") : undefined} onclick={deleteFolder}>{t("deleteFolder.menu")}</button>
</Menu>
<!-- Closing forgets the card: it holds the note's title, tags and snippet. -->
<Menu bind:this={linkMenu} label={t("link.menu")} ontoggle={(open) => { if (!open) menuLink = undefined; }}>
  {#if menuLink}
    {@const target = menuLink}
    {#if "note" in target}
      <button role="menuitem" tabindex="-1" onclick={() => void followNoteLink(target.note, target.href).catch(linkError)}>{t("link.openNote")}</button>
    {:else}
      {@const url = target.url}
      {#each target.destinations as destination (destination)}
        {#if destination === "system"}
          <button role="menuitem" tabindex="-1" onclick={() => openSystemLink(url)}>{t("link.openBrowser")}</button>
        {:else}
          <button role="menuitem" tabindex="-1" onclick={() => void openPage(url.href).catch(linkError)}>{t("link.openHere")}</button>
        {/if}
      {/each}
    {/if}
    <button role="menuitem" tabindex="-1" onclick={() => void clipboardWrite(target.href).catch(linkError)}>{t("link.copy")}</button>
  {/if}
</Menu>

<Menu bind:this={imageMenu} label={t("image.menu")} ontoggle={(open) => { if (!open) menuImage = null; }}>
  {#if menuImage}
    {@const image = menuImage}
    <button role="menuitem" tabindex="-1" onclick={() => toggleFloating(image, true)}>{t(isFloating(image) ? "float.unfloat" : "float.open")}</button>
  {/if}
</Menu>

<Menu bind:this={cardMenu} label={t("menu.label")} ontoggle={(open) => { if (!open) menuCard = null; }}>
  {#if menuCard}
    {@const card = menuCard}
    <NoteMenu
      pinned={card.pinned}
      archived={isArchived(card.hit.path)}
      floating={noteFloats(card)}
      missingDates={!!folderIndex.index.get(card.hit.path)?.missingDates}
      blocked={editingInFloat(card.hit.path)}
      {datesBusy}
      onaction={(action) => cardAction(card, action)}
    />
    {#if noteFloats(card) && !editingInFloat(card.hit.path)}
      <button role="menuitem" tabindex="-1" onclick={() => {
        void work.run(() => floatingFocusNote(chosen(), card.hit.path)).catch(linkError);
      }}>{t("float.focus")}</button>
    {/if}
  {/if}
</Menu>

<Menu bind:this={filterMenu} id="search-filter-menu" label={t("filter.label")} ontoggle={(open) => { filterMenuOpen = open; }}>
  <div role="group" aria-label={t("filter.type")}>
    <p class="filter-heading" aria-hidden="true">{t("filter.type")}</p>
    <button role="menuitemcheckbox" aria-checked={filters.link} tabindex="-1" onclick={() => applyFilter(toggleFilterToken(query, "is", "link"))}>
      <span class="check" aria-hidden="true">{filters.link ? "✓" : ""}</span>{t("filter.links")}
    </button>
    <button role="menuitemcheckbox" aria-checked={filters.gallery} tabindex="-1" onclick={() => applyFilter(toggleFilterToken(query, "has", "gallery"))}>
      <span class="check" aria-hidden="true">{filters.gallery ? "✓" : ""}</span>{t("filter.galleries")}
    </button>
    <button role="menuitemcheckbox" aria-checked={filters.archived} tabindex="-1" onclick={() => applyFilter(toggleFilterToken(query, "is", "archived"))}>
      <span class="check" aria-hidden="true">{filters.archived ? "✓" : ""}</span>{t("filter.archived")}
    </button>
  </div>
  <hr />
  <div role="group" aria-label={t("filter.date")}>
    <p class="filter-heading" aria-hidden="true">{t("filter.date")}</p>
    {#each datePresets as preset (preset)}
      {@const checked = filters.dates.includes(preset)}
      <button role="menuitemradio" aria-checked={checked} tabindex="-1" onclick={() => applyFilter(setDateFilter(query, preset))}>
        <span class="check" aria-hidden="true">{checked ? "✓" : ""}</span>{dateLabel(preset)}
      </button>
    {/each}
  </div>
  {#if filterTags.length}
    <hr />
    <div role="group" aria-label={t("filter.tags")}>
      <p class="filter-heading" aria-hidden="true">{t("filter.tags")}</p>
      {#each filterTags as tag (tag)}
        {@const checked = filters.tagKeys.has(foldTag(tag))}
        <button role="menuitemcheckbox" aria-checked={checked} tabindex="-1" onclick={() => applyFilter(toggleFilterToken(query, "tag", tag))}>
          <span class="check" aria-hidden="true">{checked ? "✓" : ""}</span>{tag}
        </button>
      {/each}
    </div>
  {/if}
  {#if filtersActive}
    <hr />
    <button role="menuitem" tabindex="-1" onclick={() => applyFilter(clearFilters(query))}>
      <span class="check" aria-hidden="true"></span>{t("filter.clear")}
    </button>
  {/if}
</Menu>

{#snippet noteEditor()}
  {#if opened}
    <Editor
      bind:this={editor}
      path={selected}
      note={opened}
      start={editStartAt}
      onstatus={(state) => {
        saveStatus = state;
      }}
      onleave={() => void leaveByKeyboard()}
      ontrust={trustForEditor}
      {chosen}
      onlink={editorLink}
      onlinkmenu={(event, link, from, at) =>
        "note" in link
          ? openLinkMenu(event, link.note, from, at, selected)
          : openLinkMenu(event, link.url.href, from, at)}
      tags={() => [...folderIndex.index.values()].flatMap((entry) => entry.tags)}
      linkChoices={() => notes.map(({ path, name }) => ({ path, title: folderIndex.index.get(path)?.title ?? name }))}
      ondiscard={() => {
        const path = selected;
        selected = "";
        editing = false;
        void releasePanelEdit();
        // Without its folder, the note is not read again, and the list forgets it.
        if (ready) void load(path);
        else void refresh(folder);
      }}
    />
  {/if}
{/snippet}

<section hidden={inactive} inert={switching} aria-label={t("notes.label")}>
    <div class="tools suggestion-anchor" bind:this={tools} onkeydowncapture={barKey} oninput={typed} role="presentation">
      {#if browser}<Shield url={pageUrl} onerror={(message) => { error = message; }} />{:else}<SpaceSwitcher bind:this={switcher} onswitch={(id) => void switchSpace(id)} />{/if}
      <div class="search-field" class:has-filter={!browser && ready} class:has-reader={browser}>
        <TextField
          value={inputQuery}
          oninput={(event) => {
            if (browser) address = event.currentTarget.value;
            else {
              query = event.currentTarget.value;
              // Opting in later does not send text typed while the option was off.
              noteSearchTyped = $noteSearchSuggestions === true;
            }
          }}
          onkeyup={(event) => { if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) updateCompletion(event); }}
          onselect={updateCompletion}
          onclick={updateCompletion}
          onfocus={updateCompletion}
          onblur={(event) => { completionCaret = null; if (event.relatedTarget !== list) preview.selectNote(null); }}
          aria-controls={completionItems.length ? "query-completion" : undefined}
          aria-expanded={browser ? undefined : completionItems.length > 0}
          aria-autocomplete={browser ? undefined : "list"}
          role={browser ? undefined : "combobox"}
          aria-activedescendant={completionItems.length ? (createSelected ? "query-create" : "query-" + completionContext?.kind + "-" + completionSelection) : undefined}
          aria-label={t(browser ? "web.address" : "notes.search")}
          placeholder={t("notes.searchPlaceholder")}
        />
        <ClearSearchButton visible={inputQuery.length > 0} onclick={clearQuery} />
        {#if browser}
          <div class="reader-toggle">
            <IconButton quiet icon="text" label={t("web.reader")} pressed={article !== null} accent={article !== null} disabled={readerDisabled} onclick={onreader} />
          </div>
        {/if}
        {#if !browser && ready}
          <button
            type="button"
            bind:this={filterTrigger}
            class="filter-button"
            class:active={filtersActive}
            aria-label={t("filter.label")}
            title={t("filter.label")}
            aria-haspopup="menu"
            aria-expanded={filterMenuOpen}
            aria-controls="search-filter-menu"
            onpointerdown={() => { closeFilterOnClick = filterMenuOpen; }}
            onclick={() => {
              if (closeFilterOnClick) {
                closeFilterOnClick = false;
                return;
              }
              if (filterMenuOpen) filterMenu?.close();
              else openFilterMenu();
            }}
            onkeydown={(event) => {
              if (!["Enter", " ", "ArrowDown", "ArrowUp"].includes(event.key)) return;
              event.preventDefault();
              event.stopPropagation();
              openFilterMenu(event.key === "ArrowUp");
            }}
          >
            <Icon name="filter" />
          </button>
        {/if}
      </div>
      {#if dragIn}
        <div class="new-note-drop" class:active={dropZone === "new"}><Icon name="plus" />{t("drop.newNote")}</div>
      {/if}
      {#if browser}
        <div class="browser-history">
          <IconButton quiet icon="arrowLeft" label={t("web.back")} disabled={!canGoBack} onclick={onback} />
          <IconButton quiet icon="arrowRight" label={t("web.forward")} disabled={!canGoForward} onclick={onforward} />
        </div>
      {/if}
      <IconButton quiet icon="plus" label={t(browser ? "web.saveNote" : "notes.create")} disabled={!ready || (browser && (!pageUrl || pageUnavailable || savingPage || capturing))} onclick={() => browser ? savePage() : create(creationText(query))} />
      <!-- In the bar, the put-away notice takes no height of its own and never moves the list. -->
      {#if !browser && ready && listing.skipped.length > 0 && !skippedOpen}
        <span class="skipped-toggle"><IconButton quiet icon="alert" label={t("skipped.show")} onclick={() => showSkipped(true)} /></span>
      {/if}
    <!-- Create is offered while the query's default is chosen, and always after completion values;
      navigating the list puts it away so it never hides the selected row. -->
    {#if completionItems.length || createOffered}
      {@const kind = completionContext?.kind ?? "tag"}
      <div
        class="suggestion-surface suggestion-popover"
        id="query-completion"
        role={completionItems.length ? "listbox" : undefined}
        aria-label={completionItems.length ? t(
          kind === "date"
            ? "notes.dateCompletion"
            : kind === "tag"
              ? "notes.tagCompletion"
              : "filter.completion",
        ) : undefined}
      >
        {#each completionItems as value, index (kind + ":" + value)}
          <button id={"query-" + kind + "-" + index} role="option" aria-selected={completionSelection === index} class="suggestion" class:selected={completionSelection === index} tabindex="-1" onpointerdown={(event) => event.preventDefault()} onclick={() => acceptCompletion(value)}
            {@attach (element) => { if (completionSelection === index) element.scrollIntoView({ block: "nearest" }); }}>
            {#if kind === "date"}
              <span>{dateLabel(value)}</span>
            {:else if kind === "is" || kind === "has"}
              <span>{completionToken(kind, value)}</span>
              <small class="hint">{t(kind === "is" ? "filter.links" : "filter.galleries")}</small>
            {:else}
              <span>{completionToken("tag", value)}</span>
            {/if}
          </button>
        {/each}
        {#if creation && createOffered}
          {@const made = creation}
          <button id="query-create" role={completionItems.length ? "option" : undefined} aria-selected={completionItems.length ? createSelected : undefined} aria-current={!completionItems.length && createSelected ? true : undefined} class="suggestion create" class:selected={createSelected} tabindex="-1" onpointerdown={(event) => event.preventDefault()} onclick={() => create(made.text)}
            {@attach (element) => { if (completionItems.length && createSelected) element.scrollIntoView({ block: "nearest" }); }}>
            <span class="create-label">{made.label}</span>
            <small class="hint create-key" aria-hidden="true">Ctrl+<Icon name="cornerDownLeft" /></small>
          </button>
        {/if}
      </div>
    {/if}
    {#if browser && addressEditing && shownWebItems.length}
      <div class="suggestion-surface suggestion-popover" bind:this={suggestionsElement}>
        {#each shownWebItems as entry (entry.key)}
          {@render webSuggestion(entry, false, true)}
        {/each}
      </div>
    {/if}
    </div>
  <Permission shown={browser} bind:element={permissionElement} onerror={(message) => { error = message; }} />
  <p class="announce" aria-live="polite">{announced}</p>
  {#if browser && error}<p class="error" role="alert" bind:this={webErrorElement}>{error}</p>{/if}
  {#if browser && !pageUrl}<div class="empty"><p>{t("web.empty")}</p></div>{/if}
  {#if browser && article}<Reader {article} onlink={linkClick} />{/if}
  <div class="content" hidden={browser}>
  {#if ready || editing}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if removed}
      {@const item = removed}
      {#key item}
        <!-- Hovering only pauses the notice timer: no interaction of its own. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="notice-hold" onpointerenter={() => { noticeHovered = true; noticePause(); }} onpointerleave={() => { noticeHovered = false; noticeRun(); }} onfocusin={() => { noticeFocused = true; noticePause(); }} onfocusout={(event) => { if (event.currentTarget.contains(event.relatedTarget as Node | null)) return; noticeFocused = false; noticeRun(); }}>
        <Notice icon={item.moved?.kind === "move" ? "folder" : item.moved ? "archive" : "trash"} attention={item.trash !== null || item.undo}>
          {removedText(item)}
          {#snippet actions()}
            {#if item.trash || item.undo}<Button variant="neutral" onclick={undoDelete}>{t("editor.undo")}</Button>{/if}
            <IconButton quiet icon="x" label={t("search.close")} onclick={() => { removed = null; }} />
          {/snippet}
        </Notice>
        </div>
      {/key}
    {/if}
    {#if warning}
      {@const success = warning === succeeded}
      <Notice icon={success ? "check" : "alert"} {success}>
        {warning}
        {#snippet actions()}<IconButton quiet icon="x" label={t("search.close")} onclick={() => { warning = ""; }} />{/snippet}
      </Notice>
    {/if}
    {#if ready && listing.skipped.length > 0 && skippedOpen}
      <div class="skipped">
        <Notice icon="alert">
          {t("skipped.notice")}
          {#each listing.skipped as path (path)}<span class="skipped-path">{path}</span>{/each}
          {#snippet actions()}<IconButton quiet icon="x" label={t("skipped.hide")} onclick={() => showSkipped(false)} />{/snippet}
        </Notice>
      </div>
    {/if}
    {#if leftovers.length > 0}
      <section class="leftovers" aria-label={t("leftovers.label")}>
        <p class="message">{t("leftovers.notice")}</p>
        {#each leftovers as leftover (leftover.path)}
          <div class="leftover" title={leftover.path}>
            <span>{leftover.note}</span>
            {#if leftover.modified}<small>{dateTime(leftover.modified)}</small>{/if}
            <IconButton
              icon="restore"
              label={t("leftovers.restore", { note: leftover.note })}
              onclick={() => restore(leftover.path)}
            />
          </div>
        {/each}
      </section>
    {/if}
    <!-- Plain structure: cards hold buttons, links and the editor, so they cannot be listbox options.
      The selected item carries aria-current and the live region announces it. -->

    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions: the list is one Tab stop driven by the list keys; its click only returns focus. -->
    <div class="list" id="note-list" role="region" aria-label={t("notes.label")}
      tabindex="0" bind:this={list} onclick={returnFocus} oncontextmenu={contextMenu} onwheel={() => { stopScrolling(); preview.dismiss(); }} onpointerdown={stopScrolling}
      onscroll={preview.dismiss} onpointerover={preview.pointerover} onpointerleave={preview.leave} onfocusin={preview.focusin} onfocusout={preview.focusout} onkeydown={preview.keydown}
      onfocus={(event) => { if (event.target === list && !active) selection = keys[0] ?? ""; syncNotePreview(); }}
      onblur={(event) => { if (event.target === list && event.relatedTarget !== bar() && !(event.relatedTarget instanceof Node && list?.contains(event.relatedTarget))) preview.selectNote(null); }}>
      {#if pinned.restorable}
        <div class="restore">
          <p class="message">{t("pinned.deleted")}</p>
          <Button onclick={() => pinnedAction(pinnedRestore)}>{t("pinned.restore")}</Button>
        </div>
      {/if}
      <!-- One block for both sections, so a card that changes section moves instead of being rebuilt. -->
      {#each (intent === null ? listRows : []) as row (row.key)}
        <div class="list-entry" data-row={row.key} data-pin={"entry" in row && previewModel.pinned.includes(row.entry) ? entryKey(row.entry) : undefined} class:drag-active={dragged !== null && !dragOutside && "entry" in row && entryKey(row.entry) === dragged.target} animate:slide>
        {#if "heading" in row}
          <div class="section-heading"><h2>{t(row.heading === "pinned" ? "list.pinned" : "list.notes")}</h2>{#if row.heading === "notes"}<NoteOrder />{/if}</div>
        {:else if "group" in row}
          {@const group = row.group}
          {@const breadcrumb = "folder" in group ? folderBreadcrumb(group.folder) : null}
          <h2 class:folder-heading={"folder" in group && !group.folder.includes("/")}>
            <button tabindex="-1" data-folder={"folder" in group ? group.folder : undefined}
              aria-current={active === group.key || undefined} aria-expanded={!row.collapsed}
              aria-label={`${groupLabel(group)}: ${row.collapsed ? t("group.expand", { count: row.hidden ?? 0 }) : t("group.collapse")}`}
              class="folder-label" class:selected={active === group.key} class:collapsed={row.collapsed}
              {@attach (element) => { if (active === group.key) element.scrollIntoView({ block: "nearest" }); }}
              onclick={() => { void toggleGroup(group.key); }}
              oncontextmenu={(event) => { if ("folder" in group) openFolderMenu(event, group.folder); }}
              onkeydown={(event) => { if ("folder" in group) openFolderMenu(event, group.folder); }}>
              {#if breadcrumb}<span class="folder-icon"><Icon name={row.collapsed ? "folder" : "folderOpen"} /></span><span class="breadcrumb-parent">{breadcrumb.parent}</span><span class="breadcrumb-leaf">{breadcrumb.leaf}</span>
              {:else}{groupLabel(group)}{/if}
              {#if row.collapsed}<span class="hidden-count">{row.hidden}</span>{/if}
            </button>
          </h2>
        {:else if isMissing(row.entry)}
          {@const entry = row.entry}
          {@const current = active === entry.target}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions: pointer reorder alongside Alt+Shift+Arrow shortcuts. -->
          <div
            class="missing"
            class:selected={current}
            role="group"
            aria-label={entry.title}
            aria-current={current || undefined}
            onpointerdown={(event) => {
              if (!(event.target as Element).closest("button")) {
                beginPointerDrag(event, entry.target, event.currentTarget);
              }
            }}
            {@attach (element) => {
              if (current) element.scrollIntoView({ block: "nearest" });
            }}
          >
            <span class="title" title={entry.target}>{entry.title}</span>
            <small>{t("card.missing")}</small>
            <IconButton
              tabindex={-1}
              quiet
              icon="x"
              label={t("card.remove")}
              onclick={() => removeMissing(entry.target)}
            />
          </div>
        {:else}
          {@const card = row.entry}
          {@const edited = editing && card.hit.path === selected}
          <CardView
            {card}
            now={relativeNow}
            folder={showFolder || card.pinned}
            text={contents[card.hit.path]?.text}
            version={contents[card.hit.path]?.version}
            selected={active === card.hit.path}
            onheader={() => toggle(card)}
            onrename={(title) => rename(title)}
            ontitledone={() => editor?.focus()}
            onexpand={() => setLevel(card, "expanded")}
            onpreview={() => setLevel(card, "preview")}
            onpin={() => pinOrUnpin(card)}
            onedit={(start) => (edited ? leaveEditor() : edit(card.hit.path, start))}
            ontask={(source, base, offset) => toggleReadingTask(card.hit.path, source, base, offset)}
            onlink={(event) => linkClick(event, card.hit.path)}
            onlinkmenu={(event, href, from) => {
              const internal = from.dataset.noteLink;
              return openLinkMenu(event, internal ?? href, from, undefined, internal === undefined ? undefined : card.hit.path);
            }}
            onimagemenu={openImageMenu}
            onimagefloat={toggleFloating}
            onfloat={() => toggleNoteFloating(card)}
            onunfloat={() => closeFloating(card.hit.path)}
            onheaddown={(event, element) => beginPointerDrag(event, card.hit.path, element, card)}
            onsectionfloat={(key) => floatSection(card, key)}
            onsectiondown={(event, key, element) => beginPointerDrag(event, card.hit.path, element, card, key)}
            floating={floatingPaths}
            onpage={(url) => { void openPage(url).catch((e) => { error = errorText(e); }); }}
            editing={edited}
            editingInFloat={editingInFloat(card.hit.path)}
            status={edited ? saveText : ""}
            editor={edited ? noteEditor : undefined}
            deleting={deletingShown === card.hit.path}
            droptarget={dropZone === card.hit.path}
          />
        {/if}
        </div>
      {/each}
      {#if archivedFooter}
        <button tabindex="-1" aria-current={active === "archived" || undefined} class="archived" class:selected={active === "archived"} {@attach (element) => { if (active === "archived") element.scrollIntoView({ block: "nearest" }); }} onclick={showArchived}>
          {archivedLabel(archivedHidden.length)}
        </button>
      {/if}
      {#if otherFooter}
        {#if otherResults}
          {#each otherResults.groups as group (group.spaceId)}
            <div class="section-heading"><h2>{group.spaceName}</h2></div>
            {#each group.matches as match (otherKey(match))}
              {@const key = otherKey(match)}
              {@const parent = match.path.includes("/") ? match.path.slice(0, match.path.lastIndexOf("/") + 1) : ""}
              <button class="suggestion in-list other-match" class:selected={active === key} tabindex="-1" aria-current={active === key || undefined} title={t("otherSpaces.open", { name: match.spaceName })} onclick={() => openOther(match)} {@attach (element) => { if (active === key) element.scrollIntoView({ block: "nearest" }); }}>
                <span class="other-title">{#if parent}<span class="other-folder">{parent}</span>{/if}{match.title}</span>
                {#if match.snippet}<Highlight snippet={match.snippet} />{/if}
              </button>
            {/each}
          {/each}
          {#if !otherResults.groups.length}<p class="message">{t("otherSpaces.none")}</p>{/if}
          {#if otherResults.skipped.length}<p class="message">{skippedText(otherResults)}</p>{/if}
        {:else}
          <button tabindex="-1" aria-current={active === "other-spaces" || undefined} class="archived" class:selected={active === "other-spaces"} disabled={otherSearching === query} {@attach (element) => { if (active === "other-spaces") element.scrollIntoView({ block: "nearest" }); }} onclick={searchOtherSpaces}>
            {otherSearching === query ? t("otherSpaces.searching") : t("otherSpaces.search")}
          </button>
        {/if}
      {/if}
      {#if shownWebItems.length}<div class="section-heading"><h2>{t("list.web")}</h2></div>{/if}
      {#each shownWebItems as entry (entry.key)}
        {@render webSuggestion(entry, true, true)}
      {/each}
      {#if ready && listed && !model.pinned.length && !notes.some((note) => !isPinnedList(note.path) && !isArchived(note.path)) && !query.trim()}<p class="message">{t("notes.emptyFolder")}</p>{/if}
    </div>
  {:else}
    {#each shownWebItems as entry (entry.key)}
      {@render webSuggestion(entry, false, false)}
    {/each}
    <div class="empty">
      <p>{folder && folder.state !== "available" ? t(folderNotice(folder.state)) : t("notes.chooseHint")}</p>
      {#if folder}<p class="path">{folder.path}</p>{/if}
      {#if folder}<UnlockVault />{/if}
      {#if folder?.state === "unrecognized"}<Button variant="neutral" onclick={trust}>{t("notes.trust")}</Button>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <Button variant="neutral" onclick={choose}>{t("notes.choose")}</Button>
    </div>
  {/if}
  </div>
</section>

<style>
  .folder-label {
    display: flex;
    width: 100%;
    align-items: center;
    border: 0;
    border-radius: var(--radius-sm);
    padding: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: inherit;
    cursor: default;
    transition: color var(--duration);
  }
  .folder-heading { margin-top: var(--space-3); }
  .breadcrumb-parent { color: var(--color-muted); white-space: pre-wrap; }
  .breadcrumb-leaf { color: var(--color-fg); }
  .folder-label.selected :is(.breadcrumb-parent, .breadcrumb-leaf) { color: inherit; }
  .hidden-count { margin-left: auto; padding-left: var(--space-2); color: var(--color-muted); }
  .folder-label:not(.collapsed)::before { content: "\25bc"; }
  .folder-icon {
    display: flex;
    margin-right: var(--space-1);
    color: var(--color-muted);
    --size-icon: var(--font-size-sm);
  }
  .folder-label.selected .folder-icon { color: inherit; }
  .folder-label.collapsed::before { width: var(--space-3); opacity: 1; }
  .folder-label::before {
    content: "\25b6";
    width: 0;
    opacity: 0;
    overflow: hidden;
    font-size: calc(var(--font-size-sm) * 0.65);
    transition: width var(--duration) ease-out, opacity var(--duration) ease-out;
  }
  .folder-label:hover,
  .folder-label:focus-visible { color: var(--color-fg); }
  .folder-label.selected { color: var(--color-accent); }
  .folder-label:hover::before,
  .folder-label:focus-visible::before,
  .folder-label.selected::before { width: var(--space-3); opacity: 1; }
  @media (prefers-reduced-motion: reduce) {
    .folder-label, .folder-label::before { transition: none; }
  }

  .content {
    display: contents;
  }

  .content[hidden] {
    display: none;
  }
  section[hidden] { display: none; }
  section {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .list {
    flex: 1;
    padding-bottom: var(--space-2);
    overflow-y: auto;
  }

  .notice-hold { display: contents; }
  .list:focus-visible {
    outline: none;
  }

  .section-heading { display: flex; align-items: baseline; gap: var(--space-2); padding-right: var(--panel-inset-right); }
  .list-entry { display: flow-root; }
  .section-heading h2 { color: var(--color-fg); font-weight: 600; text-transform: uppercase; letter-spacing: calc(-3 * var(--tracking-tight)); }
  .drag-active :global(.card), .drag-active .missing { border-color: var(--color-accent); }
  h2 {
    margin: 0;
    padding: var(--space-2) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    font-weight: 400;
  }

  .create {
    width: 100%;
    color: var(--color-accent);
    font-weight: 600;
  }

  .create-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .create-key {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: calc(var(--space-1) / 2);
    font-weight: 400;
    --size-icon: var(--font-size-sm);
  }

  .archived {
    display: block;
    box-sizing: border-box;
    width: calc(100% - var(--panel-inset-left) - var(--panel-inset-right));
    min-height: var(--size-control);
    margin: var(--space-1) var(--panel-inset-right) var(--space-2) var(--panel-inset-left);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
    text-align: left;
    cursor: pointer;
  }

  .archived:hover {
    color: var(--color-fg);
  }

  .archived.selected {
    background: var(--color-selected);
    color: var(--color-accent);
  }

  .suggestion {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: var(--size-control);
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    border: 0;
    background: var(--color-surface);
    color: var(--color-fg);
    font: inherit;
    font-size: var(--font-size-sm);
    text-align: left;
  }
  :global(.suggestion-popover) .suggestion {
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: transparent;
  }
  .suggestion.selected { background: var(--color-selected); }
  /* Web actions after the notes read as one more list section, with note row geometry. */
  .suggestion.in-list {
    width: calc(100% - var(--panel-inset-left) - var(--panel-inset-right));
    margin: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
    padding: var(--space-1) var(--space-2);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
  }
  .suggestion.in-list:hover { background: var(--color-surface); }
  .suggestion.in-list.selected { border-color: var(--color-accent); background: var(--color-selected); }
  .suggestion span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .other-match { flex-direction: column; align-items: stretch; gap: 0; }
  .other-match > span, .other-match :global(.snippet) { display: block; }
  .other-match :global(.snippet) { color: var(--color-muted); }
  .other-title { font-weight: 600; }
  .other-folder { color: var(--color-muted); font-weight: 400; }
  .suggestion .hint { margin-left: auto; color: var(--color-muted); font-size: var(--font-size-sm); }

  .missing {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin: 0 var(--panel-inset-right) var(--space-2) var(--panel-inset-left);
    /* The title starts where card titles do: header padding plus title padding. */
    padding: var(--space-1) var(--space-1) var(--space-1) var(--space-3);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    font-size: var(--font-size-sm);
  }

  .missing .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--color-muted);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .missing small {
    flex: none;
    color: var(--color-muted);
  }

  /* Like a selected line. */
  .missing.selected {
    border-color: var(--color-accent);
    background: var(--color-selected);
  }

  .missing.selected .title {
    color: var(--color-accent);
  }

  /* Heard, not seen. */
  .announce {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .restore {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    justify-content: space-between;
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
  }

  .tools {
    position: relative;
    display: flex;
    flex: none;
    gap: var(--space-2);
    box-sizing: border-box;
    height: var(--size-bar);
    align-items: center;
    padding: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
  }

  .search-field {
    position: relative;
    display: flex;
    flex: 1;
    min-width: 0;
    align-items: center;
  }

  .search-field :global(input) {
    padding-right: calc(var(--size-control) + var(--space-1));
  }

  .search-field.has-filter :global(.clear),
  .search-field.has-reader :global(.clear) {
    right: var(--size-control);
  }

  .search-field.has-filter :global(input),
  .search-field.has-reader :global(input) {
    padding-right: calc(var(--size-control) * 2 + var(--space-1));
  }

  .reader-toggle {
    position: absolute;
    right: var(--space-1);
    display: flex;
    --size-icon: var(--font-size-sm);
  }

  .reader-toggle :global(button) {
    width: calc(var(--size-control) - var(--space-1));
    height: calc(var(--size-control) - var(--space-1));
  }

  .browser-history {
    display: flex;
    gap: 0;
  }

  .filter-button {
    position: absolute;
    right: 1px;
    display: grid;
    place-items: center;
    width: calc(var(--size-control) - 2px);
    height: calc(var(--size-control) - 2px);
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-muted);
    transition: color var(--duration);
  }

  .filter-button:hover {
    color: var(--color-fg);
  }

  .filter-button.active {
    color: var(--color-accent);
  }

  .filter-heading {
    margin: 0;
    font-weight: 600;
  }

  @media (prefers-reduced-motion: reduce) {
    .filter-button {
      transition: none;
    }
  }

  /* Over the search bar and "+" while something is dragged in from another app. */
  .new-note-drop {
    position: absolute;
    inset: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    z-index: 1;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    justify-content: center;
    border: 1px dashed var(--color-accent);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-accent);
    font-weight: 600;
  }

  .new-note-drop.active {
    border-style: solid;
    background: var(--color-selected);
  }

  .skipped-toggle {
    display: contents;
  }

  .skipped-path {
    display: block;
    color: var(--color-muted);
  }

  .leftovers {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-1);
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--color-line);
  }

  .leftover {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
    font-size: var(--font-size-sm);
  }

  .leftover span {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .leftover small {
    flex: none;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  .message,
  .error {
    margin: 0;
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }

  .restore .message {
    padding: 0;
  }

  .message {
    color: var(--color-muted);
  }

  .error {
    color: var(--color-danger);
  }

  .empty {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    align-items: flex-start;
    padding: var(--space-4) var(--panel-inset-right) var(--space-4) var(--panel-inset-left);
  }

  .empty p {
    margin: 0;
    padding: 0;
  }

  .path {
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }
</style>
