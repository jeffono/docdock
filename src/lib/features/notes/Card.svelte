<script lang="ts">
import { type Snippet, untrack } from "svelte";
import { date, dateTime, t } from "../../i18n";
import IconButton from "../../ui/IconButton.svelte";
import Menu from "../../ui/Menu.svelte";
import TextField from "../../ui/TextField.svelte";
import { badgeImage, decorate, imageTarget, markFloating, normalizePath } from "../floating/detach";
import { countNote } from "./count";
import { cachedFolds, loadFolds, saveFolds } from "./fold-store";
import { openTo, parentOf, reveal, toggle } from "./folds";
import { folderOf } from "./grouping";
import Highlight from "./Highlight.svelte";
import { holdPlace } from "./hold-place";
import { linkMenuKey } from "./link-actions";
import { type Card, fileLabel, pageHost } from "./list";
import NoteStats from "./NoteStats.svelte";
import { autoCollapseSections, relativeDates } from "./order-store";
import {
  currentHeading,
  foldClick,
  foldedBlockStart,
  headingOf,
  markFolds,
  REVEAL,
} from "./reading-folds";
import { type EditStart, editStart } from "./reading-position";
import { relativeDate } from "./relative-date";
import { renderNote, replaceReading } from "./render";
import { normalize, type Section, sections } from "./sections";
import "./content.css";

// Card dates use the effective modification time supplied by the search index.
let {
  card,
  now,
  text,
  version,
  selected,
  onheader,
  onrename,
  ontitledone,
  onexpand,
  onpreview,
  onpin,
  onedit,
  ontask,
  onlink,
  onlinkmenu,
  onimagemenu,
  onimagefloat,
  onfloat,
  onunfloat,
  onheaddown,
  onsectionfloat,
  onsectiondown,
  floating,
  onpage,
  editing = false,
  editingInFloat = false,
  status = "",
  editor,
  folder = false,
  deleting = false,
  droptarget = false,
}: {
  card: Card;
  now: number;
  /** Raw text of the note once read; the line state does not need it. */
  text: string | undefined;
  version: string | undefined;
  /** Chosen with the arrows or the mouse. */
  selected: boolean;
  /** Header click: open a line, close anything else. */
  onheader: () => void;
  /** The title field, while editing, was left with this title. */
  /** False when the note kept its name: the field keeps the title typed. */
  onrename: (title: string) => Promise<boolean>;
  /** Enter, ↓ or Esc in the title field: go on to the text. */
  ontitledone: () => void;
  onexpand: () => void;
  onpreview: () => void;
  onpin: () => void;
  /** Edits the note; a double click on its text says where. */
  onedit: (start?: EditStart) => void;
  ontask: (source: string, version: string, offset: number) => void;
  /** Handles a click or middle click on a link in the content; true if it was one. */
  onlink: (event: MouseEvent) => boolean;
  onlinkmenu: (event: MouseEvent | KeyboardEvent, href: string, from: HTMLElement) => void;
  /** A right click, Shift+F10 or Menu on a local image, a single one or a grid thumbnail. */
  onimagemenu: (event: MouseEvent | KeyboardEvent, image: HTMLElement) => void;
  /** Detaches a note image into a floating window; `toggle` closes it instead if one shows it. */
  onimagefloat: (image: HTMLElement, toggle: boolean) => void;
  /** Closes the floating window that shows this note. */
  onunfloat: () => void;
  /** Toggles the note as a floating post-it. */
  onfloat: () => void;
  onheaddown?: (event: PointerEvent, cardElement: HTMLElement) => void;
  /** Opens the section `key` as a post-it, or shows it in the note's open one. */
  onsectionfloat: (key: string) => void;
  /** Alt+press on a heading of the expanded card, which drags its section out of the panel. */
  onsectiondown: (event: PointerEvent, key: string, from: HTMLElement) => void;
  /** The images and notes floating windows show, as `normalizePath` gives them. */
  floating: ReadonlySet<string>;
  onpage: (url: string) => void;
  /** This card holds the one editor; the pencil stays accented. */
  editing?: boolean;
  editingInFloat?: boolean;
  /** Saving… or Saved while editing; empty when a notice explains a problem instead. */
  status?: string;
  /** The editor, drawn in place of the content while editing. */
  editor?: Snippet;
  /** Shows the note's folder before its title, unless a folder group already names it. */
  folder?: boolean;
  /** Its delete is taking a while: a scrim over the card says so, and takes the pointer. */
  deleting?: boolean;
  /** Something dragged from another app would be added to its end if dropped now. */
  droptarget?: boolean;
} = $props();

const path = $derived(card.hit.path);
const level = $derived(card.level);
const open = $derived(level !== "line");
const row = $derived(!card.pinned && card.level === "line");
const stats = $derived(text === undefined ? null : countNote(text));
let body = $state<HTMLElement>();
let clipped = $state(false);

// Sections fold in the expanded card only; a preview or a saved page's card shows the whole text.
const folding = $derived(level === "expanded" && !card.url && text !== undefined);
// Reading offsets count normalized line breaks, as the rendered blocks' source ranges do.
const noteSections = $derived(folding ? sections(normalize(text ?? "")) : []);
let folds = $state<ReadonlySet<string>>(new Set());
const foldLabels = $derived({ fold: t("section.fold"), unfold: t("section.unfold") });
$effect(() => {
  if (!folding) return;
  const at = path;
  folds = cachedFolds(at);
  let current = true;
  void untrack(() => loadFolds(at, text ?? "")).then((keys) => {
    if (current) folds = keys;
  });
  return () => {
    current = false;
  };
});
$effect(() => {
  if (body && folding) markFolds(body, noteSections, folds, foldLabels);
});
$effect(() => {
  const element = body;
  element?.addEventListener(REVEAL, foldReveal);
  return () => element?.removeEventListener(REVEAL, foldReveal);
});
function setFolds(keys: ReadonlySet<string>) {
  if (keys === folds) return;
  folds = keys;
  saveFolds(path, keys);
  // At once, so whatever revealed a block can scroll to it in the same task.
  if (body) markFolds(body, noteSections, keys, foldLabels);
}
// The expanded card scrolls inside the list: past a heading, lines stuck under the card's header
// name the sections the text in sight belongs to, outermost first, for notes with three headings
// or more; they open a heading menu.
let stuck = $state<Section[]>([]);
let headingMenu = $state<Menu>();
let stuckRows = $state<HTMLElement>();
// Measured from the rows once they show; until then, close to what they will be.
let rowHeight = 22;
let padding = 8;
let headerHeight = 0;
/** Where a jump lands a heading: below the header and its parents' rows, the padding as a gap. */
const below = (depth: number) => (depth ? padding + depth * rowHeight : 0);
const marginFor = (section: Section) =>
  `${headerHeight + below(ancestors.get(section.key)?.length ?? 0) + padding}px`;
/** Each section's enclosing sections, outermost first. */
const ancestors = $derived.by(() => {
  const found = new Map<string, Section[]>();
  for (const section of noteSections) {
    const parent = parentOf(noteSections, section);
    found.set(section.key, parent ? [...(found.get(parent.key) ?? []), parent] : []);
  }
  return found;
});
$effect(() => {
  const element = body;
  const root = cardEl;
  if (!element || !root || !folding || noteSections.length < 3) {
    stuck = [];
    return;
  }
  const list = noteSections;
  const chains = ancestors;
  // Measures again once the rows show.
  void stuckRows;
  const measure = () => {
    const header = root.querySelector<HTMLElement>(":scope > header");
    headerHeight = header?.offsetHeight ?? 0;
    const top = header?.getBoundingClientRect().bottom ?? 0;
    root.style.setProperty("--card-stuck-top", `${headerHeight}px`);
    const rows = stuckRows?.children;
    if (stuckRows && rows?.length) {
      rowHeight = (rows[0] as HTMLElement).offsetHeight;
      padding = stuckRows.offsetHeight - rows.length * rowHeight;
    }
    const shown: { section: Section; top: number }[] = [];
    for (const heading of element.querySelectorAll<HTMLElement>(":scope > [data-section]")) {
      const section = list.find((s) => s.key === heading.dataset.section);
      const box = heading.getClientRects()[0];
      if (!section || !box) continue;
      heading.style.scrollMarginTop = marginFor(section);
      shown.push({ section, top: box.top });
    }
    // The stack for a bottom edge `depth` rows down: the sections of the text there, a section's
    // own row only once its heading went under. A heading just below the edge already counts, so a
    // jump's landing, rounded to whole pixels, keeps its parents' rows. The first depth it fits is
    // the one shown.
    const stackAt = (depth: number) => {
      const edge = top + below(depth);
      let inner: { section: Section; top: number } | undefined;
      for (const entry of shown) {
        if (entry.top - 2 * padding > edge) break;
        inner = entry;
      }
      if (!inner) return [];
      const chain = chains.get(inner.section.key) ?? [];
      return inner.top < edge ? [...chain, inner.section] : chain;
    };
    for (let depth = 0; ; depth++) {
      const next = stackAt(depth);
      if (next.length <= depth || depth > 6) {
        const now = untrack(() => stuck);
        if (next.length !== now.length || next.some((s, i) => s.key !== now[i].key)) stuck = next;
        return;
      }
    }
  };
  untrack(measure);
  // Rendering and folding move the headings too.
  const observer = new ResizeObserver(measure);
  observer.observe(element);
  document.addEventListener("scroll", measure, { capture: true, passive: true });
  return () => {
    observer.disconnect();
    document.removeEventListener("scroll", measure, { capture: true });
  };
});
function showHeadings(from: HTMLElement) {
  const box = stuckRows?.getBoundingClientRect();
  if (box) headingMenu?.show({ at: { x: box.left, y: box.bottom }, from });
}
function jumpTo(section: Section) {
  setFolds(openTo(noteSections, folds, section.key));
  const heading = body && headingOf(body, section.key);
  if (!heading) return;
  // A heading a fold hid until now has no margin yet.
  heading.style.scrollMarginTop = marginFor(section);
  heading.scrollIntoView({ block: "start" });
}

/** A link to an anchor, or a task taking focus, unfolds the section hiding its target. */
function foldReveal(event: Event) {
  const start = body && foldedBlockStart(body, event.target as Element);
  if (start !== undefined) setFolds(reveal(noteSections, folds, start));
}

/**
 * A preview grows past its usual height to show whole any image grid that starts within it, its
 * thumbnails smaller there, and a faded line of what follows. Through the CSSOM: the CSP forbids
 * style attributes.
 */
function fitGrids(element: HTMLElement) {
  element.style.maxHeight = "";
  const style = getComputedStyle(element);
  // `max-height` holds the content box: offsets count from below the top padding.
  const usual = Number.parseFloat(style.maxHeight);
  const top = element.getBoundingClientRect().top + Number.parseFloat(style.paddingTop);
  let reach = usual;
  for (const grid of element.querySelectorAll<HTMLElement>(".image-grid")) {
    const box = grid.getBoundingClientRect();
    if (box.top - top >= usual) break;
    reach = Math.max(reach, box.bottom - top);
  }
  if (reach <= usual) return;
  // Room for the fade over the first line after, when more follows.
  const more = element.scrollHeight > reach + Number.parseFloat(style.paddingTop) + 1;
  const fade = more ? 2.5 * Number.parseFloat(style.fontSize) : 0;
  element.style.maxHeight = `${Math.ceil(reach + fade)}px`;
}

// The fade at the bottom of a preview only makes sense when something is cut off.
$effect(() => {
  void text;
  const element = body;
  if (!element || level !== "preview") return;
  const measure = () => {
    fitGrids(element);
    clipped = element.scrollHeight > element.clientHeight + 1;
  };
  const frame = requestAnimationFrame(measure);
  const observer = new ResizeObserver(measure);
  observer.observe(element);
  return () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
    element.style.maxHeight = "";
  };
});

function bodyClick(event: MouseEvent) {
  const fold = foldClick(event);
  if (fold) {
    const heading = (event.target as Element).closest("[data-section]");
    holdPlace(
      body ?? (event.target as Element),
      () => heading?.getBoundingClientRect().top,
      () =>
        setFolds(
          toggle(noteSections, folds, fold.key, {
            alt: fold.alt,
            accordion: $autoCollapseSections,
          }),
        ),
    );
    return;
  }
  if ((event.target as Element).closest(".pdf-card, audio, video")) return;
  const badged = badgeImage(event.target);
  if (badged) {
    onimagefloat(badged, true);
    return;
  }
  if (onlink(event)) return;
  if (card.level === "preview") onexpand();
}
/** A middle click on a note image, outside a link, detaches it. */
function bodyAuxClick(event: MouseEvent) {
  if (onlink(event)) return;
  const image = event.button === 1 ? imageTarget(event.target) : null;
  if (image && !image.closest("a[href]")) {
    event.preventDefault();
    onimagefloat(image, false);
  }
}
const floatLabels = $derived.by(() => {
  void floating;
  return { float: t("float.open"), unfloat: t("float.unfloat") };
});
$effect(() => {
  if (body) markFloating(body, floating, floatLabels);
});
function bodyMenu(event: MouseEvent | KeyboardEvent) {
  if (
    event instanceof KeyboardEvent &&
    (event.key === "Enter" || event.key === " ") &&
    (event.target as Element).closest("summary")
  ) {
    event.stopPropagation();
    return;
  }
  if (event instanceof KeyboardEvent && !linkMenuKey(event)) return;
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
  if (link) return onlinkmenu(event, link.getAttribute("href") ?? "", link);
  const image = imageTarget(event.target);
  if (image) return onimagemenu(event, image);
  const heading = sectionHeading(event.target);
  if (heading) showSectionMenu(event, heading);
}

/** A foldable heading's section key, for a heading of the expanded card's reading view. */
function sectionHeading(target: EventTarget | null) {
  if (!folding || editing || !(target instanceof Element) || target.closest(".fold-toggle")) return;
  const heading = target.closest<HTMLElement>("[data-section]");
  return heading?.parentElement === body ? heading : undefined;
}
let sectionMenu = $state<Menu>();
let menuSection = "";
function showSectionMenu(event: MouseEvent | KeyboardEvent, heading: HTMLElement) {
  event.preventDefault();
  menuSection = heading.dataset.section ?? "";
  const box = heading.getBoundingClientRect();
  const at =
    event instanceof MouseEvent && event.clientX
      ? { x: event.clientX, y: event.clientY }
      : { x: box.left, y: box.bottom };
  sectionMenu?.show({ at, from: heading });
}
/** Alt+drag on a heading takes its section out of the panel, as Alt+drag moves a post-it. */
function headingDown(event: PointerEvent) {
  if (event.button !== 0 || !event.altKey || !cardEl) return;
  const key = sectionHeading(event.target)?.dataset.section;
  if (!key) return;
  // No text selection, and the card holds the capture: a re-render may replace the heading.
  event.preventDefault();
  onsectiondown(event, key, cardEl);
}
/** A double click on the text edits it; its first click already expanded a preview. */
function bodyDoubleClick(event: MouseEvent) {
  if (
    editing ||
    card.url ||
    (event.target as Element).closest(
      "a, .image-thumb, img, .float-badge, .note-embed, input, summary, .fold-toggle",
    )
  )
    return;
  onedit(body && text !== undefined ? editStart(body, text, event) : undefined);
}

const tags = $derived(card.hit.tags);
const file = $derived(card.url ? null : fileLabel(card.hit.path, card.hit.title));
// A pinned link's path is its address, not a file; saved pages are notes and keep their folder.
const prefix = $derived(folder && /\.md$/i.test(card.hit.path) ? folderOf(card.hit.path) : "");

// While editing, the title is a field; leaving it renames. It follows the note while not focused.
let title = $state("");
let typing = false;
$effect(() => {
  const next = card.hit.title;
  if (!typing) title = next;
});
function fieldKey(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "Escape") title = card.hit.title;
  if (event.key === "Enter" || event.key === "ArrowDown" || event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    ontitledone();
  }
}
const toggleLabel = $derived(open ? t("card.collapse") : t("card.show"));
const floats = $derived(!card.url && floating.has(normalizePath(card.hit.path)));
let cardEl = $state<HTMLElement>();

function middleClickFloats(event: MouseEvent): boolean {
  if (event.button !== 1 || editing || card.url) return false;
  const target = event.target;
  if (!(target instanceof Element) || target.closest(".actions, .gutter")) return false;
  return !open || Boolean(target.closest(".head"));
}
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: middle click is a pointer shortcut alongside the card actions menu. -->
<div
  bind:this={cardEl}
  class="card"
  role="group"
  aria-label={card.hit.title}
  aria-current={selected || undefined}
  class:current={selected}
  class:selected={selected && !editing}
  class:line={!open}
  class:row
  class:page={!!card.hit.url}
  class:expanded={card.level === "expanded"}
  class:editing
  class:floats
  class:drop={droptarget}
  aria-busy={deleting || undefined}
  data-note={card.url ? undefined : ""}
  data-path={card.hit.path}
  onmousedown={(event) => {
    if (middleClickFloats(event)) event.preventDefault();
  }}
  onauxclick={(event) => {
    if (middleClickFloats(event)) {
      event.preventDefault();
      onfloat();
    }
  }}
>
  <header>
    {#if !card.url}<div class="gutter">
      <IconButton tabindex={-1} quiet icon={open ? "chevronDown" : "chevronRight"} label={toggleLabel} onclick={onheader} />
    </div>{/if}
    {#if editing}
      <span class="rename">
        <TextField
          bind:value={title}
          aria-label={t("card.rename")}
          spellcheck={false}
          onkeydown={fieldKey}
          onfocus={() => { typing = true; }}
          onblur={async () => { typing = false; const renamed = await onrename(title); if (!typing && renamed) title = card.hit.title; }}
        />
      </span>
    {/if}
    <!-- Hidden rather than removed while editing so the header layout does not shift. -->
    <button
      tabindex="-1"
      class="head"
      hidden={editing}
      onclick={onheader}
      onpointerdown={(event) => {
        if (cardEl) onheaddown?.(event, cardEl);
      }}
    >
      <span class="title">{#if prefix}<small class="folder">{prefix}/</small>{/if}{card.hit.title}{#if file}<small class="file">{file}</small>{/if}</span>
      <span class="meta">
      {#if card.url}<small class="tag" title={card.url}>{pageHost(card.url)}</small>{/if}
      {#if tags.length > 0}
        <small class="tag">{tags[0]}{#if tags.length > 1}<span class="more"> +{tags.length - 1}</span>{/if}</small>
      {/if}
      {#if card.hit.modified}<small class="date" title={dateTime(card.hit.modified)}>{$relativeDates ? relativeDate(card.hit.modified, now, document.documentElement.lang || "en") : date(card.hit.modified)}</small>{/if}
      </span>
    </button>
    {#if status}<small class="status" role="status">{status}</small>{/if}
    <div class="actions">
      {#if card.hit.url}
        <IconButton tabindex={-1} quiet icon="globe" label={t("web.openPage")} onclick={() => onpage(card.hit.url!)} />
      {/if}
      {#if card.level === "expanded"}
        <div class="pencil" class:active={editing}>
          <IconButton tabindex={-1} quiet accent={editing} icon="pencil" label={t(editing ? "editor.endEditing" : "editor.toggle")} pressed={editing} onclick={() => onedit()} />
        </div>
      {/if}
      {#if floats}
        <IconButton tabindex={-1} quiet icon="pictureInPicture" label={t("float.unfloat")} pressed onclick={onunfloat} />
      {/if}
      <IconButton tabindex={-1} quiet icon="bookmark" label={t(card.pinned ? "card.unpin" : "card.pin")} pressed={card.pinned} onclick={onpin} />
    </div>
  </header>
  {#if editingInFloat}<p class="notice">{t("floating.editing")}</p>{/if}
  {#if card.gone}<p class="notice" role="status">{t("notes.gone")}</p>{/if}
  {#if !open && card.hit.snippet}
    <p class="match"><Highlight snippet={card.hit.snippet} /></p>
  {/if}
  {#if editor}
    {@render editor()}
  {:else if open}
    <!-- Built from the editor's parser as DOM nodes; note text never becomes HTML. -->
    <div class="reading">
      {#if stuck.length && card.level === "expanded"}
        <div class="stuck">
          <div class="rows" bind:this={stuckRows}>
            {#each stuck as section, depth (section.key)}
              <button type="button" tabindex="-1" class="depth-{Math.min(depth, 5)}" class:inner={depth === stuck.length - 1} aria-haspopup="menu" title={t("section.headings")} onclick={(event) => showHeadings(event.currentTarget)}>{section.title}</button>
            {/each}
          </div>
        </div>
        <Menu bind:this={headingMenu} class="heading-menu" label={t("section.headings")}>
          {#each noteSections as section (section.key)}
            <button role="menuitem" class="heading-item level-{Math.min(section.level, 3)}" aria-current={section.key === stuck.at(-1)?.key || undefined} onclick={() => jumpTo(section)}>{section.title}</button>
          {/each}
        </Menu>
      {/if}
      {#if folding}
        <Menu bind:this={sectionMenu} label={t("section.menu")}>
          <button role="menuitem" onclick={() => onsectionfloat(menuSection)}>{t("section.float")}</button>
        </Menu>
      {/if}
      <div
        bind:this={body}
        class="body note-content note-text"
        class:preview={card.level === "preview"}
        class:clipped={card.level === "preview" && clipped}
        onclick={bodyClick}
        onauxclick={bodyAuxClick}
        onpointerdown={headingDown}
        onmousedown={(event) => {
          // No autoscroll over what a middle click opens.
          const target = event.target as Element;
          if (event.button === 1 && (target.closest("a[href]") || imageTarget(target)))
            event.preventDefault();
        }}
        oncontextmenu={bodyMenu}
        onkeydown={bodyMenu}
        ondblclick={bodyDoubleClick}
        role="presentation"
        {@attach (element) => {
          let current = true;
          const source = text;
          const base = version;
          const expanded = level === "expanded";
          const task = expanded && !editingInFloat && !card.gone && source !== undefined && base
            ? (offset: number) => { if (current) ontask(source, base, offset); }
            : undefined;
          // Diagrams only in the expanded card: each costs its own sandboxed renderer.
          void renderNote(source ?? "", path, { task, fences: expanded }).then((fragment) => {
            if (!current) return;
            for (const stop of fragment.querySelectorAll<HTMLElement>("a, .image-thumb, summary, .pdf-card, audio, video"))
              stop.tabIndex = -1;
            replaceReading(element, fragment);
            // The editor may have changed them meanwhile, in this window's store.
            if (expanded && !card.url) {
              folds = cachedFolds(path);
              markFolds(element, noteSections, folds, foldLabels);
            }
            decorate(element);
            markFloating(element, floating, floatLabels);
          });
          return () => { current = false; };
        }}
      ></div>
      {#if card.level === "preview" && clipped}
        <div class="reveal"><button tabindex="-1" onclick={onexpand}>{t("card.showAll")}</button></div>
      {:else if card.level === "expanded" && card.pinned}
        <div class="reveal"><button tabindex="-1" onclick={onpreview}>{t("card.showLess")}</button></div>
      {/if}
    </div>
    {#if selected && stats}
      <NoteStats total={stats} full={false} />
    {/if}
  {/if}
  {#if deleting}
    <div class="deleting">
      <span class="busy" role="status"><span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>{t("card.deleting")}</span>
    </div>
  {/if}
</div>

<style>
  .card {
    position: relative;
    margin: 0 var(--panel-inset-right) var(--space-2) var(--panel-inset-left);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
  }

  /* A row is the same card, reduced to its line. */
  .card.row {
    margin-bottom: 0;
    border-color: transparent;
    background: transparent;
  }

  .card.selected {
    border-color: var(--color-accent);
  }

  .card.selected.line {
    background: var(--color-selected);
  }

  .card.editing {
    border-color: var(--color-accent);
  }

  .card.drop {
    border-color: var(--color-accent);
    background: var(--color-selected);
  }

  .card.selected.line .title {
    color: var(--color-accent);
  }

  header {
    position: relative;
    display: flex;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1);
    border-radius: var(--radius-sm);
  }

  .gutter {
    position: absolute;
    right: calc(100% + 1px);
    top: var(--space-1);
    width: var(--panel-inset-left);
    display: flex;
    justify-content: center;
  }

  .gutter, .actions :global(button) {
    opacity: 0;
  }
  .card:hover .gutter,
  .card.current .gutter,
  .gutter:has(:focus-visible),
  .card:is(:hover, .current, .selected, :has(:focus-visible), .editing) .actions :global(button) {
    opacity: 1;
  }

  .actions {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
  }

  .card.expanded > header {
    position: sticky;
    z-index: 1;
    top: 0;
    border-bottom: 1px solid var(--color-line);
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: var(--color-surface);
  }

  .head {
    display: flex;
    flex: 1;
    gap: var(--space-2);
    align-items: baseline;
    box-sizing: border-box;
    min-width: 0;
    min-height: var(--size-control);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-fg);
    font: inherit;
    font-size: var(--font-size-sm);
    text-align: left;
  }

  .card.row:not(.selected):hover {
    background: var(--color-surface);
  }

  .rename {
    display: flex;
    flex: 1;
    min-width: 0;
  }

  /* The card already has the accent border: the focused field shows only through the accent line
     under the header. */
  .card.editing > header:has(.rename :global(input:focus)) {
    border-bottom-color: var(--color-accent);
  }

  .rename {
    margin-right: var(--header-actions);
  }

  .rename :global(input) {
    border: 0;
    outline: none;
    background: transparent;
    font-weight: 600;
  }

  .head[hidden] {
    display: none;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: flex;
    align-items: baseline;
    justify-content: flex-end;
    gap: var(--space-2);
    min-width: 0;
    max-width: 50%;
  }

  /* Stable title clearance lets metadata move without animating layout. */
  .meta .tag { flex-shrink: 1; }
  .card {
    --page-actions: 0;
    --edit-actions: 0;
    --float-actions: 0;
    --header-actions: calc((var(--size-control) + var(--space-1)) * (1 + var(--page-actions) + var(--edit-actions) + var(--float-actions)));
  }
  .card.page { --page-actions: 1; }
  .card.expanded { --edit-actions: 1; }
  .card.floats { --float-actions: 1; }

  .title { margin-right: var(--header-actions); }
  .meta { transition: transform var(--duration) ease; }
  /* Rows share section edges at rest; the existing box keeps its inset when active. */
  .card.row .title { transform: translateX(calc(-1 * (var(--space-3) + 1px))); transition: transform var(--duration) ease; }
  .card.row .meta { transform: translateX(calc(var(--space-1) + 1px)); }
  .card.row:is(:hover, .current, .selected, :has(:focus-visible)) .title { transform: none; }
  .card.row:is(:hover, .current, .selected, :has(:focus-visible)) { background: var(--color-surface); }
  .card.row.selected { background: var(--color-selected); }
  .actions { position: absolute; right: var(--space-1); }
  .actions :global(button) { transition: opacity var(--duration), color var(--duration); }
  .card:is(:hover, .current, .selected, :has(:focus-visible), .editing) .meta { transform: translateX(calc(-1 * var(--header-actions))); }
  .status { margin-right: var(--header-actions); }
  @media (prefers-reduced-motion: reduce) {
    .meta, .card.row .title, .actions :global(button) { transition: none; }
  }

  /* A delete that takes a while, as on a network folder: the card dims under a quiet pill. */
  .deleting {
    position: absolute;
    inset: -1px;
    z-index: 2;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: var(--color-scrim);
    animation: appear var(--duration) ease-out;
  }

  .busy {
    display: inline-flex;
    gap: var(--space-2);
    align-items: center;
    padding: 0 var(--space-3);
    min-height: calc(var(--size-control) - var(--space-1));
    border: 1px solid var(--color-line);
    border-radius: var(--radius-full);
    background: var(--color-surface);
    color: var(--color-fg);
    font-size: var(--font-size-sm);
  }

  .dots {
    display: inline-flex;
    gap: var(--space-1);
  }

  .dots i {
    width: var(--space-1);
    height: var(--space-1);
    border-radius: var(--radius-full);
    background: var(--color-muted);
    animation: pulse calc(var(--duration) * 8) ease-in-out infinite;
  }

  .dots i:nth-child(2) { animation-delay: calc(var(--duration) * 8 / 3); }
  .dots i:nth-child(3) { animation-delay: calc(var(--duration) * 16 / 3); }

  @keyframes appear {
    from { opacity: 0; }
  }

  @keyframes pulse {
    0%, 100% { opacity: 0.3; }
    40% { opacity: 1; }
  }

  @media (prefers-reduced-motion: reduce) {
    .deleting, .dots i { animation: none; }
  }

  .file {
    margin-left: var(--space-2);
  }

  .folder,
  .file {
    font-weight: normal;
  }

  .date,
  .folder,
  .file,
  .tag,
  .status {
    flex: none;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  .tag {
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .match,
  .notice {
    margin: 0;
    padding: 0 var(--space-2) var(--space-1);
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  .match {
    display: flex;
  }

  .reading {
    position: relative;
  }
  /* Below the fade, never over it: faded text beside the button reads as noise. */
  .reveal {
    display: flex;
    justify-content: center;
    padding-bottom: var(--space-2);
  }
  .reveal button {
    border: 0;
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    background: var(--color-surface);
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
  }
  .reveal button:hover {
    background: var(--color-bg);
    color: var(--color-fg);
  }

  /* Wider on the left: a heading's fold chevron sits there. */
  .body {
    padding: var(--space-1) var(--space-3) var(--space-3) calc(var(--space-4) + var(--space-3));
    overflow-wrap: anywhere;
  }

  /* Takes no room: it shows over the text it scrolled past, under the card's stuck header. One row
     per section, indented by depth, with no rule between them; the heading menu hangs from it. */
  .stuck {
    position: sticky;
    z-index: 1;
    top: var(--card-stuck-top, 0);
    height: 0;
  }

  .stuck .rows {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    border-bottom: 1px solid var(--color-line);
    padding: var(--space-1) 0;
    background: var(--color-surface);
  }

  .stuck button {
    overflow: hidden;
    border: 0;
    padding: calc(var(--space-1) / 2) var(--space-3) calc(var(--space-1) / 2)
      calc(var(--space-4) + var(--space-3));
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
    font-weight: 600;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stuck button.inner {
    color: var(--color-fg);
  }

  .stuck button.depth-1 {
    padding-left: calc(var(--space-4) + 2 * var(--space-3));
  }

  .stuck button.depth-2 {
    padding-left: calc(var(--space-4) + 3 * var(--space-3));
  }

  .stuck button.depth-3 {
    padding-left: calc(var(--space-4) + 4 * var(--space-3));
  }

  .stuck button.depth-4 {
    padding-left: calc(var(--space-4) + 5 * var(--space-3));
  }

  .stuck button.depth-5 {
    padding-left: calc(var(--space-4) + 6 * var(--space-3));
  }

  .stuck button:hover {
    color: var(--color-accent);
  }

  /* Hangs from the stuck lines, with no gap. */
  :global(.menu.heading-menu) {
    margin-top: 0;
    border-top-left-radius: 0;
    border-top-right-radius: 0;
  }

  :global(.menu) .heading-item.level-2 {
    padding-left: calc(var(--space-2) + var(--space-3));
  }

  :global(.menu) .heading-item.level-3 {
    padding-left: calc(var(--space-2) + 2 * var(--space-3));
  }

  :global(.menu) .heading-item[aria-current="true"] {
    color: var(--color-accent);
  }

  .body.preview {
    max-height: calc(8 * var(--line-height) * var(--font-size-md));
    overflow: hidden;
    cursor: pointer;
  }

  /* Smaller thumbnails, so a grid shows whole in a preview (`fitGrids`). */
  .body.preview :global(.image-grid) {
    grid-template-columns: repeat(auto-fill, minmax(calc(2 * var(--size-control)), 1fr));
    gap: var(--space-1);
  }

  .body.clipped {
    mask-image: linear-gradient(to bottom, black calc(100% - 2.5em), transparent);
    padding-bottom: 0;
  }

  /* The header already shows the title. */
  .body :global(.note-header h1) {
    display: none;
  }

  /* The line already shows the first tag; the expanded card lists them all. */
  .body.preview :global(.note-header) {
    display: none;
  }

  /* The card header sits right above: no leading gap. */
  .body > :global(:first-child),
  .body.preview > :global(.note-header + *) {
    margin-top: 0;
  }

  .body :global(.note-header) {
    padding-bottom: var(--space-2);
  }

</style>
