<script lang="ts">
// A post-it: one note shown read-only in a floating window, placed by Rust, which keeps it on top
// without ever activating it. It has no capability: it hears what to show through its IPC
// channel, reads its note through its own command whenever Rust says the note may have changed,
// and reaches only its own commands. The note sits on a sheet inset by a transparent gutter, where
// its hover shadow shows and the resize strips sit. Its controls show on hover, or while Alt held
// over a click-through window reveals them; the sheet fades, never the controls. Its text selects
// as in a page, and Alt+drag anywhere moves the window. A double click, or the pencil, edits the
// note in place (`edit-state.ts` decides, this file runs the effects); "Open in panel" edits it
// there. Local images share the panel's floating-image actions; elsewhere a right click opens
// the note's card menu, whose items the panel runs, as for the card.
import { onMount, tick } from "svelte";
import { applyNoteText } from "../../fonts";
import { errorText, setLocale, t } from "../../i18n";
import {
  type FloatUpdate,
  floatBeginEdit,
  floatClipboardWrite,
  floatClose,
  floatDrag,
  floatEndEdit,
  floatFinished,
  floatFit,
  floatFocusTask,
  floatFolds,
  floatForgetSection,
  floatLinkDestination,
  floatNote,
  floatNoteAction,
  floatNoteImage,
  floatOpenExternal,
  floatOpenPage,
  floatPasteImage,
  floatPinned,
  floatReady,
  floatReveal,
  floatSaveNote,
  floatSaveTask,
  floatSetCollapsed,
  floatSetFolds,
  floatSetOpacity,
  floatSetTextScale,
  type LinkDestination,
} from "../../ipc";
import { applyColorScheme } from "../../theme.svelte";
import Button from "../../ui/Button.svelte";
import Menu from "../../ui/Menu.svelte";
import Notice from "../../ui/Notice.svelte";
import { isArchived } from "../notes/archive";
import { type Autosave, type AutosaveState, createAutosave } from "../notes/autosave";
import { type Counts, countNote } from "../notes/count";
import type { EditorLink } from "../notes/editor-links";
import { focusOn, openTo, reveal, toggle } from "../notes/folds";
import { DateSession } from "../notes/frontmatter-dates";
import { holdPlace } from "../notes/hold-place";
import {
  linkAction,
  linkDestination,
  linkMenuKey,
  menuDestinations,
  systemLink,
} from "../notes/link-actions";
import type MarkdownEditor from "../notes/MarkdownEditor.svelte";
import { repairTags, taskMarkerOffset } from "../notes/markdown";
import NoteMenu, { type NoteMenuAction } from "../notes/NoteMenu.svelte";
import NoteStats from "../notes/NoteStats.svelte";
import {
  currentHeading,
  foldClick,
  foldedBlockStart,
  headingOf,
  markFolds,
} from "../notes/reading-folds";
import { type EditStart, editStart } from "../notes/reading-position";
import { renderNote, replaceReading } from "../notes/render";
import SectionRail from "../notes/SectionRail.svelte";
import { missesDates } from "../notes/search";
import { liveKeys, normalize, type Section, sections } from "../notes/sections";
import "../notes/content.css";
import {
  badgeImage,
  decorate,
  imageTarget,
  markFloating,
  normalizePath,
  openFloating,
} from "./detach";
import { type EditEvent, type EditState, type Effect, reading, step } from "./edit-state";
import FloatEdges from "./FloatEdges.svelte";
import { latestSender, stepOpacity } from "./opacity";
import type { FloatSession } from "./session";
import TitleBar from "./TitleBar.svelte";
import { fromEditor, stepTextScale, zoomKey } from "./text-scale";

let { session }: { session: FloatSession } = $props();

let windowRoot: HTMLElement;
let sheet: HTMLElement;
let body: HTMLElement;
let scroller: HTMLElement;
let locale = $state("en");
let path = $state<string | null>(null);
/** The section the post-it shows, as its fold key; null for the whole note. */
let section = $state<string | null>(null);
/** The section's heading went missing: the post-it fell back to the whole note. */
let sectionNotice = $state("");
/** The next read scrolls to the section: it is new, or editing ended. */
let toSection = true;
let opacity = $state(1);
let textScale = $state(1);
let clickThrough = $state(false);
let revealed = $state(false);
let collapsed = $state(false);
let hovered = $state(false);
let opacityOpen = $state(false);
/** The note is gone, as after a rename the post-it did not see: only that shows, until it returns. */
let gone = $state(false);
let floatingPaths = $state<ReadonlySet<string>>(new Set());
let imageError = $state("");
let edit = $state<EditState>(reading);
/** The shown note's sections, folded keys and the auto-collapse preference, read with the note. */
let noteSections = $state<Section[]>([]);
let folds = $state<ReadonlySet<string>>(new Set());
let accordion = false;
/** The section the reader is in, and whether the note overflows: the rail shows then. */
let currentSection = $state<string>();
let overflows = $state(false);
let stats = $state<Counts | null>(null);
/** The editor shows: being edited, saving on the way out, in a conflict or parked (hidden). */
const editing = $derived(edit.mode !== "read" && edit.mode !== "entering");
// While editing the window is active: its controls and save state stay in sight.
const controls = $derived(revealed || (hovered && !clickThrough) || editing);
const labels = $derived.by(() => {
  void locale;
  return {
    window: t("postIt.label"),
    gone: t("postIt.gone"),
    busy: t("postIt.busy"),
    conflict: t("postIt.conflict"),
    reload: t("postIt.reload"),
    keepMine: t("postIt.keepMine"),
    parked: t("postIt.parked"),
    discard: t("postIt.discard"),
    linkMenu: t("link.menu"),
    openNote: t("link.openNote"),
    openBrowser: t("link.openBrowser"),
    openPanel: t("link.openPanel"),
    copyLink: t("link.copy"),
    copy: t("postIt.copy"),
  };
});
const noteName = $derived(path?.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "") ?? "");
const name = $derived.by(() => {
  const title = section && noteSections.find((s) => s.key === section)?.title;
  return title ? `${noteName} › ${title}` : noteName;
});

/** The answer and the channel may arrive in either order: only a newer version counts. */
let latest = -1;
/** Note text's font and size last applied, as JSON. */
let noteStyle = "";
let revision = -1;
let escapeRevision = 0;
let parked = false;
// Requests already seen when the window loaded belong to an editor it no longer has.
let finishSeen = 0;
let closeSeen = 0;
function apply(update: FloatUpdate) {
  if (update.version <= latest) return;
  latest = update.version;
  const paths = update.floatingPaths.map(normalizePath);
  // Every update carries the set: only a changed one marks the images again.
  if (paths.length !== floatingPaths.size || paths.some((path) => !floatingPaths.has(path)))
    floatingPaths = new Set(paths);
  applyColorScheme(update.theme);
  const style = JSON.stringify(update.noteText);
  if (style !== noteStyle) {
    noteStyle = style;
    applyNoteText(update.noteText);
    // The text rewraps: it may overflow now, or no longer, which the rail follows.
    requestAnimationFrame(() => {
      if (scroller) measureRail();
    });
  }
  const moved = update.path !== path;
  path = update.path;
  if (update.section !== section) {
    section = update.section;
    if (section) sectionNotice = "";
    toSection = true;
    // Read again: the section's folds replace the note's, or the other way round.
    shown = null;
    if (edit.mode === "read" && !moved && update.revision === revision) void read();
  }
  if (moved) editorCore?.setNotePath(update.path);
  // While the user is still changing them, the controls keep the latest values they chose.
  if (!opacitySending.busy()) opacity = update.opacity;
  if (!scaleSending.busy()) textScale = update.textScale;
  if (
    update.escapeRevision !== escapeRevision ||
    update.clickThrough !== clickThrough ||
    (clickThrough && !update.revealed) ||
    (update.collapsed && !collapsed)
  ) {
    opacityOpen = false;
  }
  // Esc reaches a reading post-it only through Rust: it closes the menu too.
  if (update.escapeRevision !== escapeRevision) closeMenu();
  escapeRevision = update.escapeRevision;
  // A window that starts or stops letting clicks through waits for the pointer to come back.
  if (update.clickThrough !== clickThrough) hovered = false;
  clickThrough = update.clickThrough;
  revealed = update.revealed;
  // A section shown while collapsed scrolls to it once the text shows.
  if (collapsed && !update.collapsed) requestAnimationFrame(scrollToSection);
  collapsed = update.collapsed;
  if (update.parked !== parked) {
    parked = update.parked;
    dispatch(parked ? { type: "parked", dirty: dirty() } : { type: "unparked" });
  }
  if (update.revision !== revision || moved) {
    revision = update.revision;
    dispatch({ type: "disk", dirty: dirty() });
  }
  if (update.finish !== finishSeen) {
    finishSeen = update.finish;
    dispatch({ type: "finish", request: update.finish });
  }
  if (update.closeRequested !== closeSeen) {
    closeSeen = update.closeRequested;
    dispatch({ type: "leave", after: "close" });
  }
}

// The inline editor, loaded on the first edit.
let Editor = $state<typeof MarkdownEditor | null>(null);
let editorCore = $state<MarkdownEditor>();
let editorBox = $state<HTMLElement>();
/** The text the editor opened with; `null` while no editor exists. */
let opened = $state<string | null>(null);
/** Where the editor starts, from a double click on the reading view; asked, then opened with. */
let asked: EditStart | undefined;
let start = $state<EditStart>();
let raw = "";
let dateSession = new DateSession(raw, new Date(0));
let recordDates = true;
let typed = false;
/** The note's version the saves are based on. */
let version = "";
let lease = 0;
/** "Keep mine" on a note that is gone writes it again. */
let recreate = false;
let saving: Autosave | null = null;
let status = $state<AutosaveState>("saved");
let saveError = $state("");
/** The last paste or drop's failed images, kept past the save of those that landed. */
let attachError = $state("");
/** Bumps on each edit, so a read from disk that started before one is dropped. */
let edits = 0;
let busy = $state(false);
let busyTimer: ReturnType<typeof setTimeout> | undefined;
const statusText = $derived.by(() => {
  void locale;
  if (edit.mode !== "editing" && edit.mode !== "leaving") return "";
  if (status === "saved") return t("editor.saved");
  return status === "saving" || status === "pending" ? t("editor.saving") : "";
});

/** Text the note does not hold yet: an edit not saved, or images still being written. */
function dirty(): boolean {
  return (saving?.unsaved() ?? null) !== null || editorCore?.pasting() !== undefined;
}

function dispatch(event: EditEvent) {
  const next = step(edit, event);
  edit = next.state;
  for (const effect of next.effects) run(effect);
  // Retargeted while not reading, as during a refused edit: the reading view catches up.
  if (edit.mode === "read" && shown === null && path && !gone) void read();
}

/** Rust's calls, in the order decided: "Open in panel" waits for the edit to end. */
let calls: Promise<unknown> = Promise.resolve();
function call(send: () => Promise<unknown>) {
  calls = calls.then(send).catch(() => {});
}

function run(effect: Effect) {
  switch (effect.type) {
    case "begin":
      void begin();
      break;
    case "refused":
      busy = true;
      clearTimeout(busyTimer);
      busyTimer = setTimeout(() => {
        busy = false;
      }, 3000);
      break;
    case "flush":
      void flush();
      break;
    case "unmount":
      // Back to reading at the section, however editing ended.
      toSection = true;
      unmount();
      break;
    case "end":
      call(() => floatEndEdit(effect.handOff ?? false));
      break;
    case "answer":
      call(() => floatFinished(effect.request, effect.saved));
      break;
    case "close":
      call(floatClose);
      break;
    case "panel":
      call(() => floatNoteAction("edit"));
      break;
    case "render":
      void read();
      break;
    case "reload":
      void reload(effect.force);
      break;
    case "keep":
      void keepMine();
      break;
    case "check":
      void check();
      break;
    case "resume":
      void resume();
      break;
  }
}

async function begin() {
  const at = asked;
  asked = undefined;
  let granted: Awaited<ReturnType<typeof floatBeginEdit>>;
  try {
    Editor ??= (await import("../notes/MarkdownEditor.svelte")).default;
    granted = await floatBeginEdit();
  } catch {
    granted = null;
  }
  if (!granted) {
    dispatch({ type: "refused" });
    return;
  }
  busy = false;
  // The folder went while Rust granted it: the note's text never reaches the editor.
  if (parked) {
    dispatch({ type: "granted", parked: true });
    return;
  }
  lease = granted.lease;
  recordDates = granted.record_frontmatter_dates;
  recreate = false;
  raw = granted.text;
  dateSession = new DateSession(raw, new Date(granted.created));
  typed = false;
  start = at ?? sectionStart(granted.text);
  opened = granted.text;
  setupAutosave(granted.version);
  dispatch({ type: "granted", parked: false });
}

/** The editor of a section's post-it opens at its heading, where the reading view shows it. */
function sectionStart(text: string): EditStart | undefined {
  const target = section && sections(normalize(text)).find((s) => s.key === section);
  if (!target) return undefined;
  const heading = headingOf(body, target.key);
  const top = heading?.getBoundingClientRect().top ?? scroller.getBoundingClientRect().top;
  return { text, from: target.from, word: "", top };
}

function setupAutosave(base: string) {
  saving?.stop();
  version = base;
  status = "saved";
  saveError = "";
  saving = createAutosave({
    version: base,
    save: async (content, from) => {
      // Rust refuses it too: the folder is gone.
      if (edit.mode === "parked") throw new Error("parked");
      const result = await floatSaveNote(content, from, lease, recreate);
      if (result.status === "saved") {
        version = result.version;
        recreate = false;
      }
      return result;
    },
    onState: (next, cause) => {
      status = next;
      saveError = cause && edit.mode !== "parked" ? errorText(cause) : "";
      if (next === "conflict") dispatch({ type: "conflict" });
    },
  });
}

/** Anything dropped outside the editor, files, links or text, goes nowhere: the window takes drops
 * only for the editor (`main_window::Drops`), and a link dropped elsewhere would navigate. Inside
 * the editor, CodeMirror and its image handling decide. */
function refuseDrop(event: DragEvent) {
  if (event.defaultPrevented || !event.dataTransfer) return;
  const inEditor = event
    .composedPath()
    .some((node) => node instanceof Element && node.classList.contains("cm-editor"));
  if (inEditor) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "none";
}

async function flush() {
  // Images being written would land after the save, or move under a reload.
  await editorCore?.pasting();
  const current = saving;
  const leaving = edit.mode === "leaving";
  if (leaving) editorCore?.setReadOnly(true);
  let result = current ? await current.flush() : "saved";
  if (
    current &&
    current === saving &&
    leaving &&
    edit.mode === "leaving" &&
    result === "saved" &&
    typed
  ) {
    const next = dateSession.finish(raw, recordDates, new Date(), repairTags);
    if (next !== raw) {
      raw = next;
      editorCore?.reloadText(next);
      current.edit(next);
      result = await current.flush();
    }
  }
  if (leaving) editorCore?.setReadOnly(false);
  // A save the editor no longer runs, as one before a pause in a parked folder, reports nothing.
  if (current === saving) dispatch({ type: "flushed", result, leaving });
}

function unmount() {
  saving?.stop();
  saving = null;
  opened = null;
  status = "saved";
  saveError = "";
  attachError = "";
  shown = null;
  void read();
}

/**
 * The editor takes the note from disk: always after "Reload" in a conflict, otherwise only while
 * clean. Only if the editor is still the one asked for, in the same mode.
 */
async function reload(force: boolean) {
  await editorCore?.pasting();
  const at = edits;
  const current = saving;
  const mode = force ? "conflict" : "editing";
  let note: Awaited<ReturnType<typeof floatNote>>;
  try {
    note = await floatNote();
  } catch (e) {
    // The conflict stays, to choose again.
    if (force && current === saving && edit.mode === mode) saveError = errorText(e);
    return;
  }
  if (!editorCore || edit.mode !== mode || current !== saving) return;
  if (!force && (at !== edits || dirty())) return;
  if (!note) {
    // Nothing left to reload: the edit ends, and the post-it says the note went.
    if (force) {
      edit = reading;
      unmount();
      call(floatEndEdit);
    }
    return;
  }
  setupAutosave(note.version);
  editorCore.reloadText(note.text);
  if (force || note.text !== raw) {
    dateSession = new DateSession(note.text, new Date(note.created));
    typed = false;
  }
  raw = note.text;
  if (force) dispatch({ type: "resolved" });
}

/**
 * As the Scratchpad's "Keep my version": the editor's text saved over the note on disk now. The
 * conflict ends once that save lands; otherwise it stays, to choose again.
 */
async function keepMine() {
  const current = saving;
  const stale = () => current !== saving || edit.mode !== "conflict";
  let note: Awaited<ReturnType<typeof floatNote>>;
  try {
    note = await floatNote();
  } catch (e) {
    if (!stale()) saveError = errorText(e);
    return;
  }
  // Discarded, parked, or another choice already under way meanwhile.
  if (stale()) return;
  recreate = note === null;
  setupAutosave(note?.version ?? version);
  const keeping = saving;
  keeping?.edit(raw);
  const result = keeping ? await keeping.flush() : "saved";
  if (keeping === saving && edit.mode === "conflict" && result === "saved") {
    dispatch({ type: "resolved" });
  }
}

async function check() {
  try {
    const note = await floatNote();
    dispatch({ type: "checked", same: note?.version === version });
  } catch {
    // A window closing, or its folder leaving, meanwhile.
  }
}

/** Saves what is not on disk on the version the saves are based on, after a pause or a conflict. */
async function resume() {
  if (!dirty()) return;
  setupAutosave(version);
  saving?.edit(raw);
  await flush();
}

/**
 * Reads the note again; only the latest read counts, and the same text at the same path is not
 * drawn again (a moved note's relative images resolve anew).
 */
let reads = 0;
let signaledReady = false;
let shown: { text: string; version: string; path: string | null } | null = null;
let savingTask = false;
let taskNotice = $state("");
function markReady() {
  if (signaledReady) return;
  signaledReady = true;
  requestAnimationFrame(() => {
    void floatReady().catch(() => {});
  });
}
async function read() {
  const current = ++reads;
  let note: Awaited<ReturnType<typeof floatNote>>;
  try {
    note = await floatNote();
  } catch {
    // A window closing, or its folder leaving, meanwhile.
    return;
  }
  if (current !== reads) return;
  gone = note === null;
  const at = path;
  if (!note) {
    markReady();
    return;
  }
  if (note.version === shown?.version && at === shown.path) {
    markReady();
    return;
  }
  const snapshot = { ...note, path: at };
  const showing = section;
  const [fragment, stored] = await Promise.all([
    renderNote(note.text, at, {
      task: (offset) => void saveTask(snapshot, offset),
      fences: true,
    }),
    // Folds are derived: an unreadable store folds nothing.
    floatFolds(showing).catch(() => null),
  ]);
  // Retargeted meanwhile: the read the new section started counts.
  if (current !== reads || showing !== section) return;
  const normalized = normalize(note.text);
  noteSections = sections(normalized);
  const countedSection = noteSections.find((s) => s.key === showing);
  stats = countNote(
    countedSection ? normalized.slice(countedSection.from, countedSection.to) : note.text,
  );
  if (showing && !noteSections.some((s) => s.key === showing)) {
    // Renamed or deleted: the whole note, with its own folds once Rust forgets the section.
    sectionNotice = t("section.gone");
    folds = new Set();
    void floatForgetSection(showing).catch(() => {});
  } else if (stored) {
    accordion = stored.autoCollapse;
    if (showing && stored.keys === null) {
      // Opened on the section just now: it alone is open.
      folds = focusOn(noteSections, showing);
      void floatSetFolds(showing, [...folds]).catch(() => {});
      // Sized to the section's text once it shows.
      fitPending = true;
    } else {
      const keys = stored.keys ?? [];
      const live = new Set(liveKeys(normalized, keys));
      folds = live;
      if (live.size !== keys.length) void floatSetFolds(showing, [...live]).catch(() => {});
    }
  }
  if (snapshot.version !== shown?.version) taskNotice = "";
  shown = snapshot;
  for (const element of fragment.querySelectorAll<HTMLElement>("a, button")) element.tabIndex = -1;
  replaceReading(body, fragment);
  decorate(body);
  markImages();
  markFolds(body, noteSections, folds, foldLabels());
  if (fitPending) {
    fitPending = false;
    void fitWindow();
  }
  scrollToSection();
  measureRail();
  markReady();
}

let fitPending = false;
/** Window height over width a fitted post-it aims for: a little taller than wide, as a card. */
const FIT_RATIO = 1.2;
/** The narrowest a fitted post-it gets: a new one's width, `floats::NOTE_SIZE`. */
const FIT_MIN_WIDTH = 300;
/** The widest a fitted post-it grows for its text alone, in CSS pixels; a long title widens it more. */
const FIT_MAX_WIDTH = 560;
/**
 * Fits the window to the section it shows, from its heading to the next heading outside it, or to
 * the whole text as it shows now, folds included; only while reading. The width keeps the heading
 * on one line with room to spare and the window near `FIT_RATIO`, never under the default post-it.
 * The text rewraps at each new width: a second pass refines the width from it, a last one only
 * the height.
 */
async function fitWindow(pass = 0) {
  if (edit.mode !== "read" || collapsed || scroller.hidden) return;
  const text = textHeight();
  const chromeHeight = innerHeight - scroller.clientHeight;
  const width = pass < 2 ? fitWidth(text, chromeHeight) : innerWidth;
  const height = chromeHeight + text;
  if (Math.abs(height - innerHeight) < 2 && Math.abs(width - innerWidth) < 2) {
    scrollToSection();
    return;
  }
  try {
    await floatFit(width, height);
  } catch {
    return;
  }
  if (pass >= 2) return;
  // The window's resize reaches the WebView a frame or two later.
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  measureRail();
  await tick();
  void fitWindow(pass + 1);
  scrollToSection();
}
/** The window width for `text` pixels of text now `body.clientWidth` wide, as `fitWindow` describes. */
function fitWidth(text: number, chromeHeight: number) {
  const chrome = innerWidth - body.clientWidth;
  // The text's area stays about the same as it rewraps: the width that gives the window its ratio.
  const area = text * body.clientWidth;
  const ratio = (w: number) => (chromeHeight + area / w) / (w + chrome);
  let low = 1;
  let high = FIT_MAX_WIDTH;
  for (let step = 0; step < 20; step++) {
    const mid = (low + high) / 2;
    if (ratio(mid) > FIT_RATIO) low = mid;
    else high = mid;
  }
  const balanced = Math.min(high + chrome, FIT_MAX_WIDTH);
  return Math.ceil(Math.max(balanced, titleWidth() + chrome, FIT_MIN_WIDTH));
}
/**
 * The section heading's width on one line, with room after it as wide as the text's left gutter;
 * 0 without one.
 */
function titleWidth() {
  const heading = section ? headingOf(body, section) : undefined;
  if (!heading) return 0;
  const style = getComputedStyle(heading);
  const context = document.createElement("canvas").getContext("2d");
  if (!context) return 0;
  context.font = style.font;
  const room = Number.parseFloat(getComputedStyle(scroller).paddingLeft);
  return context.measureText(heading.textContent ?? "").width + room;
}
/** The height the shown section, or all the text, takes in the scroller, its padding included. */
function textHeight() {
  const style = getComputedStyle(scroller);
  const padding = Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom);
  const target = section ? noteSections.find((s) => s.key === section) : undefined;
  const heading = target && headingOf(body, target.key);
  if (target && heading) {
    const after = noteSections.find((s) => s.from > target.to);
    const next = after && headingOf(body, after.key);
    // The section ends at its last visible block, not at the next heading's margin; a `---`
    // closes it, as `sections` reads one, and is left out as the separator it is.
    let bottom = heading.getBoundingClientRect().bottom;
    for (let el = heading.nextElementSibling; el && el !== next; el = el.nextElementSibling) {
      if (el.tagName === "HR") break;
      bottom = Math.max(bottom, visibleBottom(el));
    }
    return bottom - heading.getBoundingClientRect().top + padding;
  }
  const top = scroller.getBoundingClientRect().top - scroller.scrollTop;
  return body.getBoundingClientRect().bottom - top + Number.parseFloat(style.paddingBottom);
}

/**
 * Where `el` ends on screen, or -Infinity when hidden; a box-less wrapper (`display: contents`,
 * as text split around images) ends where its children do.
 */
function visibleBottom(el: Element): number {
  if (el.getClientRects().length) return el.getBoundingClientRect().bottom;
  if (getComputedStyle(el).display !== "contents") return Number.NEGATIVE_INFINITY;
  return Math.max(Number.NEGATIVE_INFINITY, ...[...el.children].map(visibleBottom));
}

/** Brings the section's heading to the top once the text shows: not while collapsed or editing. */
function scrollToSection() {
  if (!toSection || !section) return;
  if (scroller.hidden || !scroller.clientHeight) return;
  toSection = false;
  const heading = headingOf(body, section);
  if (heading)
    scroller.scrollTop +=
      heading.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
}

const foldLabels = () => ({ fold: t("section.fold"), unfold: t("section.unfold") });
function setFolds(keys: ReadonlySet<string>) {
  if (keys === folds) return;
  folds = keys;
  markFolds(body, noteSections, keys, foldLabels());
  measureRail();
  void floatSetFolds(section, [...keys]).catch(() => {});
}
/** A chevron folds its section; Alt folds the others at its level. */
function foldToggle(event: MouseEvent) {
  const fold = foldClick(event);
  if (!fold || edit.mode !== "read") return;
  event.preventDefault();
  const heading = (event.target as Element).closest("[data-section]");
  holdPlace(
    body,
    () => heading?.getBoundingClientRect().top,
    () => setFolds(toggle(noteSections, folds, fold.key, { alt: fold.alt, accordion })),
  );
}
/** The rail shows for notes with three headings or more that overflow the post-it. */
function measureRail() {
  overflows = noteSections.length >= 3 && scroller.scrollHeight > scroller.clientHeight + 1;
  // Through the CSSOM: the CSP forbids style attributes.
  sheet.style.setProperty("--rail-right", `${scroller.offsetWidth - scroller.clientWidth}px`);
  currentSection = currentHeading(body, scroller.getBoundingClientRect().top + 1);
}
function jump(section: Section) {
  setFolds(openTo(noteSections, folds, section.key));
  headingOf(body, section.key)?.scrollIntoView({ block: "start" });
  measureRail();
}

async function saveTask(snapshot: NonNullable<typeof shown>, from: number) {
  if (
    savingTask ||
    shown !== snapshot ||
    !snapshot.path ||
    snapshot.path !== path ||
    gone ||
    edit.mode !== "read" ||
    collapsed
  )
    return;
  const offset = taskMarkerOffset(snapshot.text, from);
  if (offset === null) return;
  const byteOffset = new TextEncoder().encode(snapshot.text.slice(0, offset)).length;
  savingTask = true;
  taskNotice = "";
  try {
    const saved = await floatSaveTask(snapshot.path, snapshot.version, byteOffset);
    if (shown !== snapshot || path !== snapshot.path || edit.mode !== "read") return;
    if (saved.status === "conflict") taskNotice = t("postIt.conflict");
    await read();
  } catch (e) {
    if (shown === snapshot && path === snapshot.path && edit.mode === "read")
      taskNotice = errorText(e);
  } finally {
    savingTask = false;
  }
}

// Through the CSSOM: the CSP forbids style attributes.
$effect(() => {
  windowRoot.style.setProperty("--sheet-opacity", String(opacity));
});
$effect(() => {
  // The post-it's own zoom over note text's (`.note-text`), which this inline value replaces.
  body.style.setProperty("zoom", `calc(${textScale} * var(--note-zoom))`);
});

const opacitySending = latestSender(floatSetOpacity);
function setOpacity(value: number) {
  opacity = value;
  void opacitySending.send(value);
}

function toggleOpacity() {
  opacityOpen = !opacityOpen;
  // A collapsed window has only the title bar's height.
  if (opacityOpen && collapsed) {
    void floatSetCollapsed(false).catch(() => {
      opacityOpen = false;
    });
  }
}

function dismissOpacity(event: PointerEvent) {
  if (opacityOpen && !(event.target as Element).closest(".opacity-control")) opacityOpen = false;
}

function pointerleave() {
  hovered = false;
  opacityOpen = false;
  closeMenu();
}
const scaleSending = latestSender(floatSetTextScale);
function setTextScale(value: number) {
  textScale = value;
  void scaleSending.send(value);
}

/** Ctrl and Alt together are AltGr on layouts such as ABNT2: they do nothing here. */
const altGr = (event: MouseEvent) => event.ctrlKey && event.altKey;

/** Ctrl+wheel sizes the text, Alt+wheel fades; so does the plain wheel over the bar. */
function wheel(event: WheelEvent) {
  if (event.deltaY === 0 || altGr(event)) return;
  const up = event.deltaY < 0;
  if (event.ctrlKey && !event.altKey) {
    event.preventDefault();
    setTextScale(stepTextScale(textScale, up));
    return;
  }
  const overBar = controls && (event.target as Element).closest(".bar, .collapse-toggle") !== null;
  if ((event.altKey && !event.ctrlKey) || overBar) {
    event.preventDefault();
    setOpacity(stepOpacity(opacity, up));
  }
}

/** Over the title bar, resize strips, menu or scrollbar, the body leaves the press alone. */
function theirs(event: MouseEvent) {
  const target = event.target as Element;
  if (
    collapsed ||
    target.closest("button, input, summary, audio, video, .title-bar, .edge, .edit, [role='menu']")
  )
    return true;
  const box = scroller.getBoundingClientRect();
  return event.clientX >= box.left + scroller.clientWidth && event.clientX < box.right;
}

/**
 * Alt+drag anywhere moves the window, while reading or editing, ahead of everything inside, the
 * editor included, which would select instead. Controls, resize strips and menus keep their own,
 * so Alt over a window letting clicks through still reaches them.
 */
function altPress(event: PointerEvent) {
  if (event.button !== 0 || !event.altKey || altGr(event)) return;
  // The editor's own controls, such as its search field, sit in its shadow root.
  const own = event
    .composedPath()
    .some((node) => node instanceof Element && node.matches("button, input, .edge, [role='menu']"));
  if (own) return;
  event.preventDefault();
  event.stopPropagation();
  void floatDrag().catch(() => {});
}

/**
 * The text selects as in a page, while focus stays in the app in use. A selection dragged out
 * takes keyboard focus, as a task does, so Ctrl+C copies it; Esc gives focus back. A double
 * click's word does not: it starts the editor, which takes focus itself.
 */
const DRAG_START = 4;
let press: { pointer: number; x: number; y: number } | null = null;
/** The last press moved: its click, as on a link it started on, is not a click. */
let dragged = false;
function pointerdown(event: PointerEvent) {
  press = null;
  dragged = false;
  if (event.button !== 0 || edit.mode !== "read" || altGr(event)) return;
  const task = (event.target as Element).closest<HTMLInputElement>(".note-content input:enabled");
  if (task && !document.hasFocus()) {
    call(async () => {
      if ((await floatFocusTask(true)) && task.isConnected) task.focus({ preventScroll: true });
    });
  }
  if (!theirs(event)) press = { pointer: event.pointerId, x: event.clientX, y: event.clientY };
}
function pointermove() {
  hovered = true;
}
/** On the window: a selection may end outside the note, or outside the window. */
function pointerup(event: PointerEvent) {
  const from = press;
  press = null;
  if (!from || event.pointerId !== from.pointer || event.type !== "pointerup") return;
  dragged = Math.hypot(event.clientX - from.x, event.clientY - from.y) >= DRAG_START;
  // Not gated on `document.hasFocus()`: the page may count as focused after the press while the
  // window is not; Rust checks the window, and the page's focus, itself.
  if (dragged && edit.mode === "read" && selectedText()) call(() => floatFocusTask(true));
}

/** The text selected in the note, if any. */
function selectedText(): string {
  const selection = document.getSelection();
  if (!selection?.rangeCount || selection.isCollapsed || gone) return "";
  if (!body.contains(selection.getRangeAt(0).commonAncestorContainer)) return "";
  // As the browser's copy, without non-breaking spaces.
  return selection.toString().replaceAll("\u00a0", " ");
}

/** A double click edits the note where it was; Ctrl+double-click returns the text to its size. */
function doubleClick(event: MouseEvent) {
  if (edit.mode !== "read" || theirs(event) || altGr(event)) return;
  event.preventDefault();
  if (event.ctrlKey) setTextScale(1);
  else if (
    !gone &&
    !(event.target as Element).closest("a[href], .fold-toggle, img, .image-thumb, .float-badge")
  ) {
    asked = shown ? editStart(body, shown.text, event) : undefined;
    dispatch({ type: "begin" });
  }
}

const noDrag = (event: DragEvent) => event.preventDefault();

/** No autoscroll over what a middle click opens, as in the panel. */
function noAutoscroll(event: MouseEvent) {
  const target = event.target as Element;
  if (event.button === 1 && (target.closest("a[href]") || imageTarget(target)))
    event.preventDefault();
}

let menu: Menu;
let linkMenu: Menu;
let imageMenu: Menu;
let menuImage = $state<HTMLElement | null>(null);
const imageFloats = (image: HTMLElement) =>
  floatingPaths.has(normalizePath(image.dataset.image ?? ""));
function markImages() {
  if (body)
    markFloating(body, floatingPaths, { float: t("float.open"), unfloat: t("float.unfloat") });
}
$effect(() => {
  void floatingPaths;
  void locale;
  markImages();
});
function floatImage(image: HTMLElement, toggle: boolean) {
  if (!image.isConnected || gone || edit.mode !== "read") return;
  imageError = "";
  call(() =>
    openFloating(image, (path, _rect, natural) => floatNoteImage(path, natural, toggle)).catch(
      (e) => {
        imageError = errorText(e);
      },
    ),
  );
}
function readingImage(event: MouseEvent) {
  if (edit.mode !== "read" || gone || dragged) return;
  const image =
    event.type === "click"
      ? badgeImage(event.target)
      : event.button === 1
        ? imageTarget(event.target)
        : null;
  if (!image) return;
  event.preventDefault();
  event.stopPropagation();
  floatImage(image, event.type === "click");
}
async function showImageMenu(event: MouseEvent | KeyboardEvent, image: HTMLElement) {
  event.preventDefault();
  event.stopPropagation();
  closeMenu();
  opacityOpen = false;
  menuImage = image;
  const box = image.getBoundingClientRect();
  const at =
    event instanceof MouseEvent
      ? { x: event.clientX, y: event.clientY }
      : { x: box.left, y: box.bottom };
  await tick();
  if (menuImage === image && image.isConnected && !gone && edit.mode === "read")
    imageMenu.show({
      at,
      focus: event instanceof KeyboardEvent,
      from:
        event instanceof KeyboardEvent && document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null,
    });
}

/** The link the link menu acts on: a note by its relative destination, or a web or email URL. */
let menuLink = $state.raw<{ note: string } | { url: URL; destinations: LinkDestination[] }>();

/** Opens a web or email link in the system browser, or in the panel's Browser tab. */
function openIn(destination: LinkDestination, url: URL) {
  call(() => (destination === "system" ? floatOpenExternal(url.href) : floatOpenPage(url.href)));
}

/**
 * Opens note `path` in the panel, once the editor's text is saved: a failed or conflicting save, or
 * an editor gone meanwhile, keeps the post-it where it is.
 */
function followNote(path: string) {
  call(async () => {
    const current = saving;
    if (current && ((await current.flush()) !== "saved" || current !== saving)) return;
    if (!gone) await floatNoteAction("followLink", path);
  });
}

/** A link opened by a gesture's `choice`: a note in the panel, a web link where the choice says. */
function openLink(link: EditorLink, choice: "preferred" | "other") {
  if ("note" in link) {
    if (choice === "preferred") followNote(link.note);
    return;
  }
  const { url } = link;
  call(async () => openIn(linkDestination(url, choice, await floatLinkDestination()), url));
}

/** A rendered link: a note link by its data, a web or email one by its address. */
function readingTarget(link: HTMLAnchorElement): EditorLink | null {
  if (link.dataset.noteLink) return { note: link.dataset.noteLink };
  const url = systemLink(link.getAttribute("href") ?? "");
  return url && { url };
}

function readingLink(event: MouseEvent) {
  if (event.type === "auxclick" && event.button !== 1) return;
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
  if (!link) return;
  event.preventDefault();
  if (dragged || gone || edit.mode !== "read") return;
  const target = readingTarget(link);
  const choice = linkAction(event, true);
  if (target && choice) openLink(target, choice);
}

/** Shows the link menu for `link` at `at`; focus goes to it only while editing. */
async function showLinkMenu(
  link: EditorLink,
  at: { x: number; y: number },
  current: () => boolean,
) {
  menu.close();
  let target: NonNullable<typeof menuLink>;
  if ("note" in link) target = link;
  else {
    try {
      target = {
        url: link.url,
        destinations: menuDestinations(link.url, await floatLinkDestination()),
      };
    } catch {
      return;
    }
  }
  if (!current()) return;
  menuLink = target;
  await tick();
  if (menuLink === target && current()) linkMenu.show({ at, focus: editing });
}

/** The editor's link menu, from a right click or the caret. */
function editorLinkMenu(
  event: MouseEvent | KeyboardEvent,
  link: EditorLink,
  from: HTMLElement,
  at?: { x: number; y: number },
) {
  event.preventDefault();
  event.stopPropagation();
  const request = ++menuRequests;
  const rect = from.getBoundingClientRect();
  const point =
    at ??
    (event instanceof MouseEvent
      ? { x: event.clientX, y: event.clientY }
      : { x: rect.left, y: rect.bottom });
  void showLinkMenu(link, point, () => request === menuRequests && editing);
}

/** What the open card menu shows, read when it opened. */
let menuState = $state<{
  /** The text selected in the note when the menu opened, for Copy. */
  selected: string;
  pinned: boolean;
  archived: boolean;
  missingDates: boolean;
  blocked: boolean;
} | null>(null);
let menuRequests = 0;
/**
 * A right click on an image opens its menu; elsewhere it opens the note's card menu, as on its card
 * in the panel. The editor and text fields keep their own. A collapsed post-it expands first to
 * make room, as for the opacity slider. Outside
 * editing nothing in the menu takes focus, since the window never activates.
 */
async function contextMenu(event: MouseEvent) {
  if ((event.target as Element).closest(".edit, input, audio, video")) return;
  event.preventDefault();
  // A note that went, or whose folder did, has no card to act on, as in the panel.
  const menuless = () => gone || edit.mode === "parked";
  const at = path;
  if (!at || menuless()) return;
  const request = ++menuRequests;
  opacityOpen = false;
  const image =
    edit.mode === "read" ? (imageTarget(event.target) ?? badgeImage(event.target)) : null;
  if (image) {
    await showImageMenu(event, image);
    return;
  }
  imageMenu.close();
  const selected = selectedText();
  const anchor = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
  const link = anchor && edit.mode === "read" ? readingTarget(anchor) : null;
  if (link) {
    await showLinkMenu(
      link,
      { x: event.clientX, y: event.clientY },
      () => request === menuRequests && at === path && !menuless(),
    );
    return;
  }
  linkMenu.close();
  let pinned: boolean;
  try {
    pinned = await floatPinned();
    if (collapsed) await expand();
  } catch {
    // The window or its folder going meanwhile.
    return;
  }
  if (request !== menuRequests || at !== path || menuless()) return;
  const text = opened !== null ? raw : shown?.text;
  menuState = {
    selected: edit.mode === "read" ? selected : "",
    pinned,
    archived: isArchived(at),
    missingDates: text !== undefined && missesDates(text),
    // As in the panel while a post-it edits the note.
    blocked: edit.mode !== "read",
  };
  await tick();
  menu.show({ at: { x: event.clientX, y: event.clientY }, focus: editing });
}

/** Expands the collapsed post-it, once the page has the window's new height or after a while. */
async function expand() {
  const resized = new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer);
      removeEventListener("resize", done);
      resolve();
    };
    const timer = setTimeout(done, 500);
    addEventListener("resize", done);
  });
  await floatSetCollapsed(false);
  await resized;
}

/** Closing and revealing run here; other items run in the panel, as for the card. */
function menuAction(action: NoteMenuAction) {
  if (action === "float") dispatch({ type: "leave", after: "close" });
  else if (action === "reveal") call(floatReveal);
  else call(() => floatNoteAction(action));
}

function closeMenu() {
  menuRequests++;
  menu?.close();
  linkMenu?.close();
  imageMenu?.close();
  menuImage = null;
}

/** A menu opened while editing gives the focus back to the editor, if the window still has it. */
function refocusEditor() {
  if (editing && document.hasFocus() && !editorCore?.hasFocus()) editorCore?.focus();
}
function menuToggled(open: boolean) {
  if (open) return;
  menuState = null;
  refocusEditor();
}

/** Ctrl+C or Ctrl+Insert, the keys that copy. */
const copyKeys = (event: KeyboardEvent) =>
  event.ctrlKey &&
  !event.altKey &&
  !event.shiftKey &&
  (event.key.toLowerCase() === "c" || event.key === "Insert");

/** Ctrl+= / Ctrl+− / Ctrl+0 size the text, reading or editing, ahead of the editor. */
function zoomKeys(event: KeyboardEvent) {
  const zoom = zoomKey(event, fromEditor(event));
  if (!zoom) return;
  event.preventDefault();
  event.stopPropagation();
  setTextScale(zoom === "reset" ? 1 : stepTextScale(textScale, zoom === "in"));
}

function keydown(event: KeyboardEvent) {
  if (edit.mode === "read" && linkMenuKey(event)) {
    const image = imageTarget(event.target) ?? badgeImage(event.target);
    if (image) {
      void showImageMenu(event, image);
      return;
    }
  }
  // The reading view copies its selection itself, as its Copy item does, rather than rely on the
  // browser's copy of a selection made while the window had no focus.
  if (copyKeys(event) && edit.mode === "read") {
    const text = selectedText();
    if (text) {
      event.preventDefault();
      call(() => floatClipboardWrite(text));
    }
    return;
  }
  if (event.key !== "Escape") return;
  if (opacityOpen) opacityOpen = false;
  else if (!event.defaultPrevented && edit.mode === "read" && document.hasFocus())
    call(() => floatFocusTask(false));
  // The editor leaves on its own Esc; this covers focus on a notice's button.
  else if (!event.defaultPrevented) dispatch({ type: "leave", after: "read" });
}

function focusReadingTask() {
  // Focus taken for a selection stays with it.
  if (!body || edit.mode !== "read" || collapsed || !document.hasFocus() || selectedText()) return;
  // The first task, unfolding its section when a fold hides it.
  const control = body.querySelector<HTMLInputElement>("input:enabled");
  if (!control) return;
  const start = foldedBlockStart(body, control);
  if (start !== undefined) setFolds(reveal(noteSections, folds, start));
  control.focus({ preventScroll: true });
}

$effect(() => {
  if (editorBox) editorBox.style.zoom = String(textScale);
});

// An edit, and its notices, never hide behind the bar: the post-it expands, and stays so until
// reading again (the toggle is off meanwhile).
$effect(() => {
  if (collapsed && edit.mode !== "read") void floatSetCollapsed(false).catch(() => {});
});

onMount(() => {
  locale = session.state.locale;
  setLocale(session.state.locale);
  finishSeen = session.state.finish;
  closeSeen = session.state.closeRequested;
  // Reloaded while editing, as in development: the editor and its text are gone.
  if (session.state.editing) call(floatEndEdit);
  apply(session.state);
  session.listen(apply);
  body.addEventListener("click", readingLink);
  body.addEventListener("click", readingImage);
  body.addEventListener("auxclick", readingImage);
  body.addEventListener("click", foldToggle);
  body.addEventListener("auxclick", readingLink);
  // Images, links and selected text never drag out: they could carry note addresses elsewhere.
  body.addEventListener("dragstart", noDrag);
  body.addEventListener("mousedown", noAutoscroll);
  // Not passive: Ctrl+wheel would otherwise zoom the page itself.
  sheet.parentElement?.addEventListener("wheel", wheel, { passive: false });
  return () => {
    clearTimeout(busyTimer);
    saving?.stop();
    body.removeEventListener("click", readingLink);
    body.removeEventListener("click", readingImage);
    body.removeEventListener("auxclick", readingImage);
    body.removeEventListener("click", foldToggle);
    body.removeEventListener("auxclick", readingLink);
    body.removeEventListener("dragstart", noDrag);
    body.removeEventListener("mousedown", noAutoscroll);
    sheet.parentElement?.removeEventListener("wheel", wheel);
  };
});
</script>

<svelte:document ondragover={refuseDrop} ondrop={refuseDrop} />
<svelte:window onresize={measureRail} onkeydowncapture={zoomKeys} onkeydown={keydown} onpointerup={pointerup} onpointercancel={pointerup} onfocus={focusReadingTask} onblur={() => { closeMenu(); dispatch({ type: "blur" }); }} />

<div
  class="float"
  class:active={controls}
  bind:this={windowRoot}
  role="group"
  aria-label={labels.window}
  onpointerenter={() => { hovered = true; }}
  onpointermove={pointermove}
  onpointerleave={pointerleave}
  onpointerdowncapture={(event) => { dismissOpacity(event); altPress(event); }}
  onpointerdown={pointerdown}
  ondblclick={doubleClick}
  oncontextmenu={contextMenu}
>
  <div class="sheet reading" class:collapsed bind:this={sheet}>
    <div class="scroller" hidden={collapsed || editing} bind:this={scroller} class:railed={overflows} onscroll={measureRail}>
      {#if busy}<div class="notices"><Notice icon="alert">{labels.busy}</Notice></div>{/if}
      {#if taskNotice}<div class="notices"><Notice icon="alert">{taskNotice}</Notice></div>{/if}
      {#if imageError}<p class="image-error" role="alert">{imageError}</p>{/if}
      {#if sectionNotice}<div class="notices"><Notice icon="alert">{sectionNotice}</Notice></div>{/if}
      {#if gone}<p class="gone" role="status">{labels.gone}</p>{/if}
      <!-- Built from the editor's parser as DOM nodes; note text never becomes HTML. -->
      <div class="body note-content note-text" hidden={gone} bind:this={body} aria-label={name}></div>
    </div>
    {#if overflows && !collapsed && !editing && !gone}
      <SectionRail sections={noteSections} current={currentSection} onjump={jump} />
    {/if}
    {#if !collapsed && !editing}
      <div class="status-bar">
        <div class="status-content" class:shown={hovered && !gone}>
          {#if stats}<NoteStats total={stats} full={false} />{/if}
        </div>
      </div>
    {/if}
    {#if Editor && opened !== null && editing}
      <div class="edit" hidden={collapsed}>
        {#if edit.mode === "parked"}
          <div class="notices">
            <Notice icon="alert">
              {labels.parked}
              {#snippet actions()}
                <Button variant="neutral" onclick={() => dispatch({ type: "discard" })}>{labels.discard}</Button>
              {/snippet}
            </Notice>
          </div>
        {:else if edit.mode === "conflict"}
          <div class="notices">
            <Notice icon="alert">
              {labels.conflict}
              {#snippet actions()}
                <Button variant="neutral" onclick={() => dispatch({ type: "resolve", keep: false })}>{labels.reload}</Button>
                <Button onclick={() => dispatch({ type: "resolve", keep: true })}>{labels.keepMine}</Button>
              {/snippet}
            </Notice>
            {#if saveError}<Notice icon="alert">{saveError}</Notice>{/if}
          </div>
        {:else if saveError}
          <div class="notices"><Notice icon="alert">{saveError}</Notice></div>
        {/if}
        {#if attachError && edit.mode !== "parked"}
          <div class="notices"><Notice icon="alert">{attachError}</Notice></div>
        {/if}
        <!-- Parked: hidden at once, its text kept until the folder returns or the user discards. -->
        <div class="editor" hidden={edit.mode === "parked"} bind:this={editorBox}>
          <Editor
            bind:this={editorCore}
            initialText={opened}
            label={name}
            {path}
            {start}
            fill
            spelling={false}
            stats={false}
            folds={{
              initial: folds,
              onchange: (keys) => {
                folds = keys;
                void floatSetFolds(section, [...keys]).catch(() => {});
              },
              accordion: () => accordion,
            }}
            copy={floatClipboardWrite}
            images={{
              attach: (bytes) => floatPasteImage(lease, bytes),
              ready: () => edit.mode === "editing",
              onfailures: (causes) => {
                attachError = causes.length ? errorText(causes.at(-1)) : "";
              },
            }}
            onlink={openLink}
            onlinkmenu={editorLinkMenu}
            onleave={() => dispatch({ type: "leave", after: "read" })}
            onblur={() => queueMicrotask(() => dispatch({ type: "blur" }))}
            onchange={(next) => {
              raw = next;
              typed = true;
              edits++;
              saving?.edit(next);
            }}
          />
        </div>
      </div>
    {/if}
  </div>
  <TitleBar
    {name}
    shown={controls}
    {opacity}
    {clickThrough}
    {locale}
    {collapsed}
    gone={gone || edit.mode === "parked"}
    editing={edit.mode !== "read"}
    status={statusText}
    {textScale}
    onresettext={() => setTextScale(1)}
    onopacity={setOpacity}
    opacityOpen={opacityOpen && !collapsed}
    ontoggleopacity={toggleOpacity}
    canCollapse={edit.mode === "read"}
    ontoggle={() => {
      if (edit.mode === "read") void floatSetCollapsed(!collapsed).catch(() => {});
    }}
    onedit={() => {
      asked = undefined;
      dispatch(edit.mode === "read" ? { type: "begin" } : { type: "leave", after: "read" });
    }}
    onpanel={() => dispatch({ type: "leave", after: "panel" })}
    onfit={() => {
      toSection = true;
      void fitWindow();
    }}
    onclose={() => dispatch({ type: "leave", after: "close" })}
  />
  {#if !clickThrough || revealed}<FloatEdges horizontalOnly={collapsed} />{/if}
  <Menu bind:this={menu} label={t("menu.label")} ontoggle={menuToggled}>
    {#if menuState}
      {#if menuState.selected}
        {@const selected = menuState.selected}
        <button role="menuitem" tabindex="-1" onclick={() => call(() => floatClipboardWrite(selected))}>{labels.copy}</button>
        <hr />
      {/if}
      <NoteMenu
        pinned={menuState.pinned}
        archived={menuState.archived}
        floating
        missingDates={menuState.missingDates}
        blocked={menuState.blocked}
        shortcuts={false}
        onaction={menuAction}
      />
    {/if}
  </Menu>
  <Menu bind:this={linkMenu} label={labels.linkMenu} ontoggle={(open) => { if (!open) { menuLink = undefined; refocusEditor(); } }}>
    {#if menuLink && "note" in menuLink}
      {@const href = menuLink.note}
      <button role="menuitem" tabindex="-1" onclick={() => followNote(href)}>{labels.openNote}</button>
      <button role="menuitem" tabindex="-1" onclick={() => call(() => floatNoteAction("copyLink", href))}>{labels.copyLink}</button>
    {:else if menuLink}
      {@const url = menuLink.url}
      {#each menuLink.destinations as destination (destination)}
        <button role="menuitem" tabindex="-1" onclick={() => openIn(destination, url)}>{destination === "system" ? labels.openBrowser : labels.openPanel}</button>
      {/each}
      <button role="menuitem" tabindex="-1" onclick={() => call(() => floatClipboardWrite(url.href))}>{labels.copyLink}</button>
    {/if}
  </Menu>
  <Menu bind:this={imageMenu} label={t("image.menu")} ontoggle={(open) => { if (!open) menuImage = null; }}>
    {#if menuImage}
      {@const image = menuImage}
      <button role="menuitem" tabindex="-1" onclick={() => floatImage(image, true)}>{t(imageFloats(image) ? "float.unfloat" : "float.open")}</button>
    {/if}
  </Menu>
</div>

<style>
  :global(body:has(> .float)) {
    background: transparent;
  }

  /* `--pad` is the transparent gutter around the sheet, `SHADOW_PAD` in `floats.rs`. */
  .float {
    --pad: var(--space-2);
    /* Matches floats::TITLE_HEIGHT (28 logical px), including the top border. */
    --title-height: var(--size-control);
    position: fixed;
    inset: 0;
  }

  /* The scroller leaves room for the title and the always-reserved reading status bar. */
  .sheet {
    position: absolute;
    inset: var(--pad);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    --rail-top: calc(var(--title-height) + var(--space-2));
    padding: calc(var(--title-height) + var(--space-2) - 1px) 0 var(--space-2);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-fg);
    opacity: var(--sheet-opacity);
    transition: filter var(--duration);
  }

  .sheet.collapsed {
    padding: 0;
  }

  /* As a floating image's: the hairline and soft shadow show where the window ends. */
  .float.active .sheet {
    filter: drop-shadow(0 0 1px var(--color-float-ring))
      drop-shadow(0 1px var(--space-1) var(--color-float-shadow));
  }

  .scroller {
    flex: 1;
    min-height: 0;
    overflow: auto;
    /* Wider on the left: a heading's fold chevron sits there. */
    padding: 0 var(--space-3) 0 calc(var(--space-4) + var(--space-3));
  }

  /* Room for the navigation rail at the right edge. */
  .scroller.railed {
    padding-right: calc(var(--space-4) + var(--space-3));
  }

  /* As the selected card's counts: their own height, close to the bottom edge. */
  .status-bar {
    flex: none;
  }

  .sheet:has(> .status-bar) {
    padding-bottom: 0;
  }

  .status-content {
    visibility: hidden;
  }

  .status-content.shown {
    visibility: visible;
  }

  .scroller[hidden],
  .edit[hidden],
  .editor[hidden] {
    display: none;
  }

  /* The panel's notice, inset as the text is. */
  .notices {
    --panel-inset-left: 0;
    --panel-inset-right: 0;
  }

  .notices :global(.notice) {
    flex-wrap: wrap;
  }

  .edit {
    --panel-inset-left: var(--space-2);
    --panel-inset-right: var(--space-2);
    --editor-pad-top: 0;
    --editor-pad-right: var(--space-3);
    --editor-pad-bottom: 0;
    --editor-pad-left: calc(var(--space-4) + var(--space-3));
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .edit .notices {
    --panel-inset-left: var(--space-2);
    --panel-inset-right: var(--space-2);
  }

  .editor {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .body {
    font-size: var(--font-size-md);
    overflow-wrap: anywhere;
  }

  .image-error {
    margin: var(--space-2) var(--space-3);
    color: var(--color-danger);
    font-size: var(--font-size-sm);
  }

  .body > :global(:first-child) {
    margin-top: 0;
  }

  .body > :global(:last-child) {
    margin-bottom: 0;
  }

  .body :global(.note-header) {
    padding-bottom: var(--space-2);
  }

  /* Alone in the sheet, in its middle, clear of the controls. */
  .gone {
    display: grid;
    place-items: center;
    height: 100%;
    margin: 0;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    text-align: center;
  }

  @media (prefers-reduced-motion: reduce) {
    .sheet {
      transition: none;
    }
  }
</style>
