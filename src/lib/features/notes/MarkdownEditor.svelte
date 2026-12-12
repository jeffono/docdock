<script lang="ts">
import { isolateHistory, undo as runUndo } from "@codemirror/commands";
import { Compartment, EditorSelection, EditorState, Prec, type Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { onMount, tick, untrack } from "svelte";
import { privateCut } from "../../clipboard";
import { t } from "../../i18n";
import { clipboardWrite, spellingAdd, spellingCheck, spellingSuggest } from "../../ipc";
import Menu from "../../ui/Menu.svelte";
import { adoptColors } from "./color-sheet";
import contentCssUrl from "./content.css?url";
import { type Counts, countSelection, countText, noteBodyStart } from "./count";
import { editorExtensions, editorState, restoreEditorState } from "./editor";
import cssUrl from "./editor.css?url";
import { applyFolds, docSections, foldedKeys, sectionFolding } from "./editor-folds";
import { type EditorLink, editorLinkAt, editorLinkClick } from "./editor-links";
import { moveSectionTo } from "./editor-section-move";
import { openTo, sectionAt } from "./folds";
import { droppedImages, insertAttachments, pastedImage, writeImages } from "./image-paste";
import { keepInPlace } from "./keep-in-place";
import { linkAction, linkMenuKey } from "./link-actions";
import { notePath } from "./live-formatting";
import NoteStats from "./NoteStats.svelte";
import type { LinkChoice } from "./note-completion";
import type { EditStart } from "./reading-position";
import { diskReload, exactText, rawHistory, rawText } from "./reload";
import SectionRail from "./SectionRail.svelte";
import { validTargets } from "./section-move";
import type { Section } from "./sections";
import { learned, type Misspelling, spelling } from "./spelling";
import { loadSpelling, spellingOn } from "./spelling-store";

let {
  initialText,
  initialState,
  label,
  path = null,
  frontmatter = true,
  leaveOnCtrlE = true,
  placeholder,
  fill = false,
  autofocus = true,
  spelling: checksSpelling = true,
  stats = true,
  copy = clipboardWrite,
  tags = () => [],
  linkChoices,
  taskDetails,
  onleave = () => {},
  onblur,
  onchange,
  onlink,
  onlinkmenu,
  images,
  onspellerror,
  start,
  folds,
}: {
  initialText: string;
  initialState?: EditorState;
  label: string;
  path?: string | null;
  frontmatter?: boolean;
  leaveOnCtrlE?: boolean;
  placeholder?: string;
  fill?: boolean;
  autofocus?: boolean;
  /** Off where the spelling commands are out of reach, as in a post-it. */
  spelling?: boolean;
  stats?: boolean;
  /** Writes a copy or cut privately; a post-it has its own command. */
  copy?: (text: string) => Promise<void>;
  /** The folder's tags, offered while typing them in the frontmatter. */
  tags?: () => string[];
  linkChoices?: () => LinkChoice[];
  /** Opens the task dialog for the cursor's line, from the "Task details" slash command. */
  taskDetails?: (view: EditorView) => void;
  onleave?: () => void;
  onblur?: () => void;
  onchange?: (raw: string) => void;
  /** Ctrl+click opens a link in the preferred destination; Shift+click and middle click in the other. */
  onlink?: (link: EditorLink, choice: "preferred" | "other") => void;
  onlinkmenu?: (
    event: MouseEvent | KeyboardEvent,
    link: EditorLink,
    from: HTMLElement,
    at?: { x: number; y: number },
  ) => void;
  /**
   * Where pasted and dropped images go, for every surface alike: `attach` writes one beside the note
   * and answers its link, `ready` may refuse them for now, and `onfailures` gets, after each paste
   * or drop, the images that failed (none clears), apart from saving's errors, which clear on the
   * next save. Without it the editor takes no images; dropped files are never read as text.
   */
  images?: {
    attach: (bytes: Uint8Array) => Promise<string>;
    ready?: () => boolean;
    onfailures: (causes: unknown[]) => void;
  };
  onspellerror?: (error: unknown) => void;
  /** Where a double click on the reading view asked to start. */
  start?: EditStart;
  /**
   * Folds heading sections: the keys folded at the start, where changes go and whether opening a
   * section folds its siblings. Without it, nothing folds.
   */
  folds?: {
    initial: ReadonlySet<string>;
    onchange: (keys: Set<string>) => void;
    accordion: () => boolean;
  };
} = $props();

// The navigation rail, when the editor scrolls itself (`fill`): three headings or more that overflow.
let railSections = $state<Section[]>([]);
let railCurrent = $state<string>();
let railShown = $state(false);
let core = $state<HTMLElement>();
function measureRail(editor: EditorView) {
  const list = docSections(editor.state);
  const scroller = editor.scrollDOM;
  railShown = list.length >= 3 && scroller.scrollHeight > scroller.clientHeight + 1;
  // Through the CSSOM: the CSP forbids style attributes.
  core?.style.setProperty("--rail-right", `${scroller.offsetWidth - scroller.clientWidth}px`);
  railSections = list;
  const top = scroller.getBoundingClientRect().top - editor.documentTop + 1;
  railCurrent = sectionAt(list, editor.lineBlockAtHeight(Math.max(0, top)).from)?.key;
}
function jump(section: Section) {
  if (!view) return;
  applyFolds(view, openTo(docSections(view.state), foldedKeys(view.state), section.key));
  view.dispatch({ effects: EditorView.scrollIntoView(section.from, { y: "start" }) });
}

let host: HTMLDivElement;
let view: EditorView | undefined;
let raw = untrack(() => initialState?.field(rawText) ?? initialText);
let total = $state<Counts | null>(null);
let selected = $state<Counts | null>(null);
let pendingSelection: Counts | null = null;
let bodyStart = 0;
let countTimer: ReturnType<typeof setTimeout> | undefined;
let disposed = false;
let replacing = false;

function followLink(event: MouseEvent, editorView: EditorView) {
  const choice = linkAction(event, false);
  if (!choice) return false;
  const link = editorLinkClick(editorView, event, bodyStart);
  // A note has one destination: only the gesture for the preferred one follows it.
  if (!link || ("note" in link && choice !== "preferred")) return false;
  // Keep mouse-down from selecting text or starting middle-button autoscroll.
  if (event.type !== "mousedown") onlink?.(link, choice);
  return true;
}

const linkHandlers = Prec.high(
  EditorView.domEventHandlers({
    mousedown: followLink,
    click: followLink,
    auxclick: followLink,
    contextmenu(event, editorView) {
      if (!onlinkmenu) return false;
      const link = editorLinkClick(editorView, event, bodyStart);
      if (!link) return false;
      onlinkmenu(event, link, editorView.contentDOM);
      return true;
    },
    keydown(event, editorView) {
      if (!onlinkmenu || event.isComposing || !linkMenuKey(event)) return false;
      const { head } = editorView.state.selection.main;
      if (head < bodyStart) return false;
      const link =
        editorLinkAt(editorView.state, head, 1) ?? editorLinkAt(editorView.state, head, -1);
      const rect = link && editorView.coordsAtPos(head);
      if (!link || !rect) return false;
      onlinkmenu(event, link, editorView.contentDOM, { x: rect.left, y: rect.bottom });
      return true;
    },
  }),
);

const editable = new Compartment();
let isReadOnly = false;
const location = new Compartment();
const checker = new Compartment();
/** Read-only while images are written, so their links land where they were pasted or dropped. */
const attachLock = new Compartment();
let attaching: Promise<void> | undefined;
/** Where the images being written go: the paste's selection, moved along any change meanwhile. */
let attachAt: EditorSelection | null = null;
const followAttachAt = EditorView.updateListener.of((update) => {
  if (attachAt && update.docChanged) attachAt = attachAt.map(update.changes);
});
/** Images still being written, which saves, reloads and renames wait for. */
export function pasting(): Promise<void> | undefined {
  return attaching;
}
function takeImages(editor: EditorView, files: File[]) {
  const target = images;
  if (!target || !files.length || attaching || editor.state.readOnly) return;
  if (target.ready && !target.ready()) return;
  attachAt = editor.state.selection;
  editor.dispatch({ effects: attachLock.reconfigure(EditorState.readOnly.of(true)) });
  attaching = (async () => {
    try {
      const written = await writeImages(files, target.attach, () => view === editor);
      if (!written) return;
      if (written.links.length && attachAt) insertAttachments(editor, attachAt, written.links);
      target.onfailures(written.failures);
    } finally {
      attaching = undefined;
      attachAt = null;
      if (view === editor) editor.dispatch({ effects: attachLock.reconfigure([]) });
    }
  })();
}
function dragOver(event: DragEvent) {
  if (event.dataTransfer?.types.includes("Files")) event.preventDefault();
}
function drop(event: DragEvent) {
  const files = event.dataTransfer?.files;
  if (!files?.length) return;
  // CodeMirror would read dropped files as text.
  event.preventDefault();
  if (view) takeImages(view, droppedImages(files));
}
const spellingExtension = spelling(spellingCheck, (target) => void suggest(target));
let spellMenu: Menu;
/** The misspelled word the suggestions menu is for. */
let misspelling = $state<(Misspelling & { suggestions: string[]; doc: Text }) | null>(null);

/**
 * The text the menu was opened for, still editable: an edit, an image paste (read-only meanwhile) or
 * a closed editor makes its positions stale, and a fix would replace other text.
 */
function current(doc: Text) {
  return !disposed && view !== undefined && view.state.doc === doc && !view.state.readOnly;
}

async function suggest(target: Misspelling) {
  const doc = view?.state.doc;
  if (!doc) return;
  const suggestions = await spellingSuggest(target.word).catch(() => []);
  if (!current(doc)) return;
  misspelling = { ...target, suggestions, doc };
  // Rendered first, so the menu measures its items.
  await tick();
  if (view && current(doc) && view.hasFocus)
    spellMenu.show({ at: { x: target.x, y: target.y }, from: view.contentDOM });
}

function correct(replacement: string) {
  const target = misspelling;
  if (!view || !target || !current(target.doc)) return;
  view.dispatch({
    changes: { from: target.from, to: target.to, insert: replacement },
    selection: { anchor: target.from + replacement.length },
    // Its own undo step: typing right after must not join it.
    annotations: isolateHistory.of("full"),
    userEvent: "input.spelling",
  });
}

async function addWord() {
  const target = misspelling;
  if (!view || !target) return;
  try {
    await spellingAdd(target.word);
    if (!disposed) learned(view, target.word);
  } catch (e) {
    onspellerror?.(e);
  }
}

/**
 * The cursor keeps about three lines from the top and bottom of what shows when it moves; in card
 * mode it never sits under the card's stuck header.
 */
function scrollRoom() {
  const tokens = getComputedStyle(host);
  const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
  const line =
    Number.parseFloat(tokens.getPropertyValue("--font-size-md")) *
    rem *
    Number.parseFloat(tokens.getPropertyValue("--line-height"));
  const cursor = EditorView.cursorScrollMargin.of({ x: 5, y: Math.round(3 * line) || 5 });
  if (untrack(() => fill)) return [cursor];
  return [
    cursor,
    EditorView.scrollMargins.of(() => {
      const header = host.closest(".card")?.querySelector<HTMLElement>(":scope > header");
      return { top: header?.offsetHeight ?? 0 };
    }),
  ];
}

function extensions() {
  const withFrontmatter = untrack(() => frontmatter);
  const withCtrlE = untrack(() => leaveOnCtrlE);
  const initialPath = untrack(() => path);
  const placeholderText = untrack(() => placeholder);
  return [
    rawText.init(() => raw),
    rawHistory,
    scrollRoom(),
    EditorView.updateListener.of(({ state, docChanged, selectionSet }) => {
      if (docChanged) {
        bodyStart = withFrontmatter ? noteBodyStart(state.doc) : 0;
        clearTimeout(countTimer);
        const from = bodyStart;
        countTimer = setTimeout(() => {
          total = countText(state.sliceDoc(from));
          selected = pendingSelection;
          countTimer = undefined;
        }, 150);
      }
      if (docChanged || selectionSet) {
        pendingSelection = countSelection(state.doc, state.selection, bodyStart);
        if (countTimer === undefined) selected = pendingSelection;
      }
    }),
    EditorView.updateListener.of((update) => {
      const next = update.state.field(rawText);
      if (next === raw || replacing) return;
      raw = next;
      onchange?.(raw);
    }),
    // First: the read-only facet takes its first value, so a lock must come before `editable`.
    attachLock.of([]),
    followAttachAt,
    editable.of(EditorState.readOnly.of(isReadOnly)),
    location.of(notePath.of(initialPath)),
    checker.of([]),
    ...(onlink || onlinkmenu ? [linkHandlers] : []),
    EditorView.domEventHandlers({
      paste: (event, editorView) => {
        const file = pastedImage(event.clipboardData);
        if (!file) return false;
        takeImages(editorView, [file]);
        return true;
      },
    }),
    privateCut(untrack(() => copy)),
    ...foldExtensions(),
    ...editorExtensions(
      onleave,
      (focused) => {
        if (!focused) onblur?.();
      },
      untrack(() => label),
      tags,
      {
        frontmatter: withFrontmatter,
        leaveOnCtrlE: withCtrlE,
        placeholder: placeholderText,
        linkChoices,
        taskDetails,
      },
    ),
  ];
}

function foldExtensions() {
  const options = untrack(() => folds);
  if (!options) return [];
  const rail = untrack(() => fill)
    ? [
        EditorView.updateListener.of((update) => {
          if (update.docChanged || update.viewportChanged || update.geometryChanged)
            measureRail(update.view);
        }),
        EditorView.domEventHandlers({ scroll: (_event, editor) => measureRail(editor) }),
      ]
    : [];
  return [
    sectionFolding({
      ...options,
      labels: { fold: t("section.fold"), unfold: t("section.unfold") },
    }),
    ...rail,
  ];
}

/** Folds exactly `keys`, as read from the store after the editor opened. */
export function setFolds(keys: ReadonlySet<string>) {
  if (view && untrack(() => folds)) applyFolds(view, keys);
}

export function text(): string {
  return raw;
}

export function getView(): EditorView | undefined {
  return view;
}

export function focus() {
  view?.focus();
}

export function blur() {
  view?.contentDOM.blur();
}

export function measure() {
  view?.requestMeasure();
}

export function hasFocus(): boolean {
  return Boolean(view?.hasFocus);
}

export function setReadOnly(readOnly: boolean) {
  isReadOnly = readOnly;
  view?.dispatch({ effects: editable.reconfigure(EditorState.readOnly.of(readOnly)) });
}

export function setNotePath(next: string | null) {
  view?.dispatch({ effects: location.reconfigure(notePath.of(next)) });
}

export function undo() {
  if (!view) return;
  runUndo(view);
  view.focus();
}

export function clear(options: { refocus?: boolean; allowReadOnly?: boolean } = {}): boolean {
  const { refocus = true, allowReadOnly = false } = options;
  if (!view || (!allowReadOnly && view.state.readOnly) || view.state.doc.length === 0) return false;
  view.dispatch({
    changes: { from: 0, to: view.state.doc.length, insert: "" },
    selection: { anchor: 0 },
    annotations: isolateHistory.of("full"),
    userEvent: "delete",
  });
  if (refocus) view.focus();
  return true;
}

/** Replaces text from disk without emitting an edit event. */
export function reloadText(next: string) {
  replacing = true;
  try {
    if (view && next !== raw) view.dispatch(diskReload(view.state, next));
  } finally {
    replacing = false;
  }
  raw = next;
}

/** Dispatches a full-document text edit that records history and triggers `onchange`. */
export function applyEdit(next: string) {
  if (view && next !== raw) view.dispatch(diskReload(view.state, next));
}

/** Appends text at the end as one undoable edit preserving CRLF raw endings. */
export function appendText(edit: {
  from: number;
  to: number;
  insert: string;
  nextRaw: string;
}): boolean {
  if (!view || view.state.readOnly) return false;
  view.dispatch({
    changes: { from: edit.from, to: edit.to, insert: edit.insert },
    effects: exactText.of(edit.nextRaw),
    selection: { anchor: edit.from + edit.insert.length },
    annotations: isolateHistory.of("full"),
    userEvent: "input",
    scrollIntoView: true,
  });
  return true;
}

/**
 * Starts where the reading view was double-clicked: the word selected, drawn where it was clicked.
 * Positions apply only to the text the reading view showed, which may differ from the text opened.
 */
function placeStart(editor: EditorView, styled: Promise<unknown>) {
  const at = untrack(() => start);
  const { state } = editor;
  if (at && at.text === raw && at.from <= state.doc.length) {
    const range =
      at.word && state.sliceDoc(at.from, at.from + at.word.length) === at.word
        ? EditorSelection.range(at.from, at.from + at.word.length)
        : (state.wordAt(at.from) ?? EditorSelection.cursor(at.from));
    editor.dispatch({ selection: range });
    // Laid out with its styles, the word goes back where it was clicked.
    void styled.then(() => {
      if (!disposed && editor.dom.isConnected) keepInPlace(editor, range.from, at.top);
    });
  }
  // A note created with only frontmatter (tags from the search) takes typing after it, not inside.
  else if (untrack(() => frontmatter) && /^---\r?\n[\s\S]*\r?\n---\r?\n?$/.test(raw))
    editor.dispatch({ selection: { anchor: state.doc.length } });
}

onMount(() => {
  // The CSP blocks runtime <style> tags. CodeMirror's style-mod (4.1.4) uses an adopted stylesheet
  // only in a root without `head`, so the editor lives in a shadow root; external links load the
  // editor and content CSS inside it, with `:host` specificity above CodeMirror's base styles.
  const root = host.attachShadow({ mode: "open" });
  // Colored text's rules, which the palette rebuilds in place.
  adoptColors(root);
  const css = document.createElement("link");
  css.rel = "stylesheet";
  css.href = cssUrl;
  const contentCss = document.createElement("link");
  contentCss.rel = "stylesheet";
  contentCss.href = contentCssUrl;
  const styled = Promise.all(
    [contentCss, css].map(
      (link) =>
        new Promise((resolve) => {
          link.onload = link.onerror = resolve;
        }),
    ),
  );
  root.append(contentCss, css);
  const remembered = untrack(() => initialState);
  view = new EditorView({
    root,
    parent: root,
    state: remembered
      ? restoreEditorState(remembered, extensions())
      : editorState(raw, extensions()),
  });
  bodyStart = untrack(() => frontmatter) ? noteBodyStart(view.state.doc) : 0;
  total = countText(view.state.sliceDoc(bodyStart));
  placeStart(view, styled);
  if (untrack(() => autofocus)) view.focus();
  const stopSpelling = untrack(() => checksSpelling)
    ? spellingOn.subscribe((on) => {
        view?.dispatch({ effects: checker.reconfigure(on ? spellingExtension : []) });
      })
    : () => {};
  if (untrack(() => checksSpelling)) loadSpelling().catch(() => {});
  return () => {
    stopSpelling();
    clearTimeout(countTimer);
    disposed = true;
    view?.destroy();
    view = undefined;
  };
});
</script>

<div class="editor-core" class:fill class:railed={railShown} bind:this={core}>
  <div
    class="surface note-text"
    class:fill
    role="presentation"
    bind:this={host}
    ondragover={dragOver}
    ondropcapture={drop}
  ></div>
  {#if railShown}
    <SectionRail sections={railSections} current={railCurrent} onjump={jump} reorder={{ targets: (index) => (view && !view.state.readOnly ? validTargets(view.state.doc.toString(), docSections(view.state), index) : []), onmove: (index, target) => view && moveSectionTo(view, index, target) }} />
  {/if}
  {#if stats && total}
    <div class="stats">
      <NoteStats {total} {selected} />
    </div>
  {/if}
  <Menu bind:this={spellMenu} label={t("editor.spelling")} ontoggle={(open) => { if (!open) misspelling = null; }}>
    {#each misspelling?.suggestions ?? [] as suggestion}
      <button role="menuitem" onclick={() => correct(suggestion)}>{suggestion}</button>
    {:else}
      <p>{t("editor.spellingNone")}</p>
    {/each}
    <hr />
    <button role="menuitem" onclick={addWord}>{t("editor.spellingAdd")}</button>
  </Menu>
</div>

<style>
.editor-core.fill {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}

/* Room for the navigation rail at the right edge. */
.editor-core.railed {
  --editor-pad-right: calc(var(--space-4) + var(--space-3));
}

.surface.fill {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}

.editor-core.fill .stats {
  flex: none;
  border-top: 1px solid var(--color-line);
  padding-top: var(--space-1);
}
</style>
