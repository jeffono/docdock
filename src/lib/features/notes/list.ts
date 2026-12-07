// The note list as a pure model: which cards and rows exist, in which order, and what each keyboard
// action does. The component only draws it and runs the effects. No IPC here.
import type { PinnedItem } from "../../ipc";
import {
  type DateGroup,
  type FolderGroup,
  folderCompare,
  folderOf,
  insideFolder,
} from "./grouping";
import { effectiveFilters, filterQuery, type QueryCompletion } from "./query";
import type { Hit } from "./search";

/** `line` is a one-line row for a note that is not pinned. */
export type Level = "line" | "preview" | "expanded";

/** Esc leaves one Notes layer at a time, independently of the search text. */
export function escapeAction(
  editing: boolean,
  inBar: boolean,
): "leaveEditor" | "focusSearch" | "close" {
  if (editing) return "leaveEditor";
  return inBar ? "close" : "focusSearch";
}
export type Card = {
  hit: Hit;
  /** Web cards stay one line and open this URL instead of expanding. */
  url?: string;
  pinned: boolean;
  level: Level;
  /** The note was deleted or moved outside the app; it stays on screen with its last content. */
  gone: boolean;
};
/** A pinned note that no longer exists. */
export type Missing = { target: string; title: string };
export type ListModel = {
  /** The text a "Create" item would use; null when the query is empty or a title already equals it. */
  create: string | null;
  /** In `_pinned.md` order. */
  pinned: (Card | Missing)[];
  /** In search order, without the pinned ones. */
  notes: Card[];
};

export const isMissing = (entry: Card | Missing): entry is Missing => "target" in entry;

/** Preserve an expanded note's last content when it disappears, including an empty unsaved editor. */
export function keptNote(input: {
  expanded: string;
  hits: Hit[];
  notes: { path: string }[];
  hasContent: boolean;
  editing: boolean;
  ready: boolean;
  index: ReadonlyMap<string, Pick<Hit, "title" | "tags" | "url" | "modified">>;
}): (Hit & { gone: boolean }) | null {
  const { expanded, hits, notes, hasContent, editing, ready, index } = input;
  if (!expanded || hits.some((hit) => hit.path === expanded)) return null;
  const listed = notes.some((note) => note.path === expanded);
  if (!listed && !hasContent && !editing) return null;
  const name = expanded.slice(expanded.lastIndexOf("/") + 1).replace(/\.md$/i, "");
  const entry = listed ? index.get(expanded) : undefined;
  return {
    path: expanded,
    title: entry?.title ?? name,
    tags: entry?.tags ?? [],
    url: entry?.url,
    modified: entry?.modified ?? 0,
    snippet: null,
    gone: !listed && ready,
  };
}

export function buildList(input: {
  hits: Hit[];
  exactTitle: boolean;
  query: string;
  pinned: PinnedItem[];
  /** Path of the expanded card, or "". */
  expanded: string;
  /**
   * The expanded note when the hits leave it out, with `gone` when it is no longer listed. A gone note
   * stays on screen with its last content; a note the search filtered out only stays while edited.
   */
  kept: (Hit & { gone: boolean }) | null;
  /** The expanded card is being edited: whatever the search or `_pinned.md` say, it stays a card. */
  editing: boolean;
  /** Following a link keeps the expanded destination visible through the current search. */
  following?: boolean;
  now?: Date;
  completing?: QueryCompletion | null;
}): ListModel {
  const { hits, query, expanded, kept, editing, now, completing = null } = input;
  const byPath = new Map(hits.map((hit) => [hit.path, hit]));
  const searching = query.trim() !== "";
  const filters = effectiveFilters(query, now, completing);
  const urlAllowed =
    filters.tags.length === 0 &&
    filters.dates.length === 0 &&
    !filters.needGallery &&
    !filters.needArchived;
  const urlTerms = filters.text
    ? filters.text.toLocaleLowerCase().split(/\s+/).filter(Boolean)
    : [];
  const keptCard = (pinned: boolean): Card | null => {
    if (!kept || !(editing || input.following || (kept.gone && !pinned))) return null;
    const { gone, ...hit } = kept;
    return { hit, pinned, level: "expanded", gone };
  };
  const pinnedPaths = new Set<string>();
  const pinned: (Card | Missing)[] = [];
  let held: Card | null = null;
  for (const item of input.pinned) {
    if (item.kind === "url") {
      const targetText = `${item.title} ${item.target}`.toLocaleLowerCase();
      if (
        !pinnedPaths.has(item.target) &&
        (!searching || (urlAllowed && urlTerms.every((term) => targetText.includes(term))))
      ) {
        pinned.push({
          hit: { path: item.target, title: item.title, tags: [], modified: 0, snippet: null },
          url: item.target,
          pinned: true,
          level: "line",
          gone: false,
        });
      }
      pinnedPaths.add(item.target);
      continue;
    }
    // A hand-edited file may list a note twice; it shows once.
    if (item.kind !== "note" || pinnedPaths.has(item.target)) continue;
    pinnedPaths.add(item.target);
    const hit = byPath.get(item.target);
    if (!hit && item.target === expanded) {
      held = keptCard(true);
      if (held) continue;
    }
    if (item.missing) {
      if (!searching) pinned.push({ target: item.target, title: item.title });
    } else if (hit) {
      pinned.push({
        hit,
        pinned: true,
        level: expanded === hit.path ? "expanded" : item.collapsed ? "line" : "preview",
        gone: false,
      });
    }
  }
  // The edited card the search would hide stays at the top of its section until editing ends.
  if (held) pinned.unshift(held);
  const notes: Card[] = hits
    .filter((hit) => !pinnedPaths.has(hit.path))
    .map((hit) => ({
      hit,
      pinned: false,
      level: expanded === hit.path ? "expanded" : "line",
      gone: false,
    }));
  if (kept && !byPath.has(kept.path) && !pinnedPaths.has(kept.path)) {
    const card = keptCard(false);
    if (card) notes.unshift(card);
  }
  return {
    create: searching && !filterQuery(query) && !input.exactTitle ? query.trim() : null,
    pinned,
    notes,
  };
}

export type Row =
  | { key: string; heading: "pinned" | "notes" }
  | { key: string; group: DateGroup | FolderGroup; collapsed?: boolean; hidden?: number }
  | { key: string; entry: Card | Missing };

/**
 * The list as one sequence, so a card that changes section, by pinning or by an edit of `_pinned.md`,
 * moves instead of being rebuilt. The edited card keeps one key even when its note is renamed: rebuilding
 * it would drop the editor and its unsaved text.
 */
export function rows(
  model: ListModel,
  editing: string,
  headings: ReadonlyMap<string, DateGroup | FolderGroup> = new Map(),
  folders?: string[],
  collapsed: ReadonlySet<string> = new Set(),
  revealed = "",
): Row[] {
  return collapseRows(groupRows(model, editing, headings, folders), collapsed, editing || revealed);
}

function groupRows(
  model: ListModel,
  editing: string,
  headings: ReadonlyMap<string, DateGroup | FolderGroup>,
  folders?: string[],
): Row[] {
  const key = (entry: Card | Missing) =>
    isMissing(entry)
      ? `missing:${entry.target}`
      : entry.hit.path === editing
        ? "editing"
        : `note:${entry.hit.path}`;
  if (folders) {
    const groups = new Map<string, Card[]>();
    for (const folder of ["", ...folders]) groups.set(folder, []);
    for (const entry of model.notes) {
      const folder = folderOf(entry.hit.path);
      if (!groups.has(folder)) groups.set(folder, []);
      groups.get(folder)?.push(entry);
    }
    return [
      ...rows({ ...model, notes: [] }, editing),
      ...(model.notes.length || folders.length
        ? [{ key: "heading:notes", heading: "notes" as const }]
        : []),
      ...[...groups.keys()]
        .sort(folderCompare)
        .flatMap((folder): Row[] => [
          ...(folder
            ? [{ key: `group:folder:${folder}`, group: { key: `folder:${folder}`, folder } }]
            : []),
          ...(groups.get(folder) ?? []).map((entry) => ({ key: key(entry), entry })),
        ]),
    ];
  }
  return [
    ...(model.pinned.length ? [{ key: "heading:pinned", heading: "pinned" as const }] : []),
    ...model.pinned.map((entry) => ({ key: key(entry), entry })),
    ...(model.notes.length ? [{ key: "heading:notes", heading: "notes" as const }] : []),
    ...model.notes.flatMap((entry): Row[] => {
      const group = headings.get(entry.hit.path);
      return [
        ...(group ? [{ key: `group:${group.key}:${entry.hit.path}`, group }] : []),
        { key: key(entry), entry },
      ];
    }),
  ];
}

/** Collapse only grouped notes; pins and the note explicitly revealed remain mounted. */
export function collapseRows(source: Row[], collapsed: ReadonlySet<string>, revealed = ""): Row[] {
  const result: Row[] = [];
  let dateClosed = false;
  // Only folders with a visible header can hide descendants: otherwise nothing could expand them.
  const folderGroups = source.flatMap((row) =>
    "group" in row && "folder" in row.group ? [row.group] : [],
  );
  const closedFolders = folderGroups
    .filter((group) => collapsed.has(group.key))
    .map((group) => group.folder);
  const groupedFolders = folderGroups.length > 0;
  for (let i = 0; i < source.length; i++) {
    const row = source[i];
    if ("heading" in row) dateClosed = false;
    if ("group" in row) {
      const group = row.group;
      if (
        "folder" in group &&
        closedFolders.some(
          (parent) => parent !== group.folder && insideFolder(group.folder, parent),
        )
      )
        continue;
      const closed = collapsed.has(group.key);
      let hidden = 0;
      for (let j = i + 1; closed && j < source.length; j++) {
        const next = source[j];
        if ("heading" in next) break;
        if (
          "group" in next &&
          (!("folder" in group) ||
            !("folder" in next.group) ||
            !insideFolder(next.group.folder, group.folder))
        )
          break;
        if ("entry" in next && !isMissing(next.entry) && next.entry.hit.path !== revealed) hidden++;
      }
      dateClosed = !("folder" in group) && closed;
      result.push({ ...row, collapsed: closed, hidden: closed ? hidden : 0 });
    } else if (
      "entry" in row &&
      !isMissing(row.entry) &&
      !row.entry.pinned &&
      row.entry.hit.path !== revealed &&
      (dateClosed ||
        (groupedFolders &&
          closedFolders.some((parent) => insideFolder(folderOf(entryKey(row.entry)), parent))))
    ) {
    } else result.push(row);
  }
  return result;
}

/** The selection key of a list entry: a card's path, or a missing item's target. */
export const entryKey = (entry: Card | Missing) =>
  isMissing(entry) ? entry.target : entry.hit.path;

/**
 * Keys of what arrows can select, top to bottom: "create" first when offered, then every pinned entry,
 * missing ones included so the keyboard can remove them, then folder/date labels and notes as displayed.
 */
export function navKeys(model: ListModel, visibleRows = rows(model, "")): string[] {
  return [
    ...(model.create === null ? [] : ["create"]),
    ...visibleRows.flatMap((row) =>
      "entry" in row ? [entryKey(row.entry)] : "group" in row ? [row.group.key] : [],
    ),
  ];
}

/** What is selected before any arrow: the first match, else "Create"; nothing for an empty query. */
export function defaultKey(model: ListModel, query: string): string {
  if (!query.trim()) return "";
  return navKeys(model).find((key) => key !== "create") ?? (model.create === null ? "" : "create");
}

/** One step up (-1) or down (1); stays at the ends. With nothing selected, either starts at the top. */
export function move(keys: string[], current: string, delta: -1 | 1): string {
  const at = keys.indexOf(current);
  if (at < 0) return keys[0] ?? "";
  return keys[Math.min(keys.length - 1, Math.max(0, at + delta))];
}

/**
 * Jump to the first note or web pin of the previous / next visible section. Group labels are not
 * destinations when expanded; collapsed labels remain reachable. From an expanded label, its own
 * section counts as the next one.
 */
export function jumpSection(visibleRows: Row[], current: string, delta: -1 | 1): string {
  const starts: string[] = [];
  // Index of the current section; a half step means a label right before section `starts.length`.
  let section: number | null = null;
  let boundary = true;
  for (const row of visibleRows) {
    if ("heading" in row || "group" in row) boundary = true;
    if ("group" in row && row.group.key === current) {
      section = starts.length - 0.5;
    }
    if ("group" in row && row.collapsed) {
      starts.push(row.group.key);
      if (row.group.key === current) section = starts.length - 1;
      boundary = true;
    }
    if (!("entry" in row)) continue;
    const key = entryKey(row.entry);
    if (boundary) starts.push(key);
    boundary = false;
    if (key === current) section = starts.length - 1;
  }
  if (section === null) return starts[0] ?? "";
  const to = delta > 0 ? Math.floor(section) + 1 : Math.ceil(section) - 1;
  return starts[Math.max(0, Math.min(starts.length - 1, to))] ?? "";
}

/** A vertical extent on screen, in pixels; `top` above `bottom`. */
export type Span = { top: number; bottom: number };

/**
 * What ↓ (`down`) or ↑ does on a long expanded card: the pixels to scroll the list (`view`) by, or 0
 * to move the selection. While the card goes on past the edge in that direction, the list scrolls
 * by `step`, never past the card's end, so the next press moves on. A card wholly outside the view
 * in that direction is brought to the edge instead of crawled to.
 */
export function arrowScroll(card: Span, view: Span, down: boolean, step: number): number {
  // Fractional layout leaves sub-pixel gaps that must not count as hidden content.
  const slack = 1;
  if (down) {
    if (card.top >= view.bottom) return card.top - view.top;
    const hidden = card.bottom - view.bottom;
    return hidden > slack ? Math.min(step, hidden) : 0;
  }
  if (card.bottom <= view.top) return card.bottom - view.bottom;
  const hidden = view.top - card.top;
  return hidden > slack ? -Math.min(step, hidden) : 0;
}

/**
 * The pixels to scroll the list (`view`) by so an opened card shows: its end comes into view, but never
 * by pushing its top out; a card above the view comes to the top. 0 when it already shows.
 */
export function revealScroll(card: Span, view: Span): number {
  const slack = 1;
  if (card.top < view.top - slack) return card.top - view.top;
  const hidden = card.bottom - view.bottom;
  return hidden > slack ? Math.min(hidden, card.top - view.top) : 0;
}

export type Activation =
  | { action: "create"; text: string }
  | { action: "open"; path: string }
  | { action: "openPage"; url: string }
  | { action: "remove"; target: string };

/** Enter on the selected key: run "Create", expand the card, or remove a missing pinned item. */
export function enter(model: ListModel, key: string): Activation | null {
  if (key === "create")
    return model.create === null ? null : { action: "create", text: model.create };
  if (model.pinned.some((entry) => isMissing(entry) && entry.target === key))
    return { action: "remove", target: key };
  const page = model.pinned.find(
    (entry) => !isMissing(entry) && entry.url && entry.hit.path === key,
  );
  if (page && !isMissing(page) && page.url) return { action: "openPage", url: page.url };
  return navKeys(model).includes(key) ? { action: "open", path: key } : null;
}

/** The level one step further open (→), or null when already expanded. Pinned cards pass through preview. */
export function deeper(card: Card): Level | null {
  if (card.url || card.level === "expanded") return null;
  return card.level === "line" && card.pinned ? "preview" : "expanded";
}

/** The level one step closed (←), or null when already a line. */
export function shallower(card: Card): Level | null {
  if (card.level === "line") return null;
  return card.level === "expanded" && card.pinned ? "preview" : "line";
}

const RESERVED = /^(?:con|prn|aux|nul|com\d|lpt\d)$/i;
/** File name lengths, in characters before ".md": for a title typed, and for one the app made up. */
export const TYPED_NAME = 60;
export const MADE_NAME = 30;
/** The longest path most Windows programs open, File Explorer and Office included. */
const MAX_PATH = 259;
const NEVER = "_pinned";

/**
 * The longest name, up to `wanted`, a note in `folder` ("" for the root) of the notes folder at
 * `root` can take while its whole path stays one most programs open; never below a short word.
 */
export function nameRoom(wanted: number, root: string, folder = ""): number {
  const used = root.length + 1 + (folder ? folder.length + 1 : 0) + ".md".length;
  return Math.max(8, Math.min(wanted, MAX_PATH - used));
}

/** `text` cut at a word end within `max` characters, or at `max` when its first word is longer. */
function cutAtWord(text: string, max: number): string {
  const chars = Array.from(text);
  if (chars.length <= max) return text;
  // Cut in code points: a lone half of a surrogate pair is no valid file name.
  const cut = chars.slice(0, max + 1);
  const space = cut.lastIndexOf(" ");
  return cut.slice(0, space > 0 ? space : max).join("");
}

/** The typed text as a file name can hold it, before any cut. */
function fileStem(text: string): string {
  return Array.from(text, (c) => (c < " " || '<>:"/\\|?*'.includes(c) ? " " : c))
    .join("")
    .replace(/\.md$/i, "")
    .replace(/\s+/g, " ")
    .replace(/^[.\s]+|[.\s]+$/g, "");
}

/**
 * The file a new note gets for the typed text, at the root of the notes folder, cut at a word within
 * `max` characters. It never leaves the folder (no separators, no drive, no "..") and never takes a
 * name in `taken` (compared ignoring case, as Windows does) nor `_pinned.md`, which belongs to the
 * pinned list.
 */
export function noteFileName(text: string, taken: Iterable<string>, max = TYPED_NAME): string {
  let stem = cutAtWord(fileStem(text), max)
    .trim()
    .replace(/[.\s]+$/, "");
  if (!stem) stem = "Untitled";
  // Device names are reserved on Windows even with an extension.
  if (RESERVED.test(stem.split(".")[0])) stem += "_";
  const used = new Set([`${NEVER}.md`]);
  for (const name of taken) used.add(name.toLowerCase());
  let name = `${stem}.md`;
  for (let n = 2; used.has(name.toLowerCase()); n++) name = `${stem} ${n}.md`;
  return name;
}

/** Whether a note named `name` (with ".md") for `text` holds all of it, so it needs no frontmatter title. */
export function holdsTitle(name: string, text: string): boolean {
  return name.slice(0, -3) === text.replace(/\s+/g, " ").trim();
}

/**
 * The note's file name when it differs from the title shown beyond what a file name cannot hold or
 * a cut at a word (the frontmatter title of a note whose name was taken, or a file renamed
 * elsewhere); else null.
 */
export function fileLabel(path: string, title: string): string | null {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return noteFileName(title, [], Array.from(name).length - 3) === name ? null : name;
}

/** A note named as `noteFileName` names one created without text, which gets a name when left. */
export function isUntitled(path: string): boolean {
  return /^Untitled(?: \d+)?\.md$/.test(path.slice(path.lastIndexOf("/") + 1));
}

/**
 * The path a note gets when renamed to `title`: the same folder and a name free there, as
 * `noteFileName` picks it. `paths` are every note's path; the note's own name counts as free, so a
 * case-only change keeps it.
 */
export function renamedPath(
  from: string,
  title: string,
  paths: Iterable<string>,
  max = TYPED_NAME,
): string {
  const dirPrefix = (path: string) => path.slice(0, path.lastIndexOf("/") + 1);
  const folder = dirPrefix(from);
  const taken: string[] = [];
  for (const path of paths) {
    const sibling = dirPrefix(path).toLowerCase() === folder.toLowerCase();
    if (sibling && path.toLowerCase() !== from.toLowerCase()) taken.push(path.slice(folder.length));
  }
  return folder + noteFileName(title, taken, max);
}

/**
 * The path a note gets when moved to `folder` ("" for the root): its own file name, numbered " 2" and
 * so on when taken there (ignoring case, as Windows does), as a rename numbers it. At the root,
 * `_pinned.md` is never taken.
 */
export function movedPath(from: string, folder: string, paths: Iterable<string>): string {
  const name = from.slice(from.lastIndexOf("/") + 1);
  const prefix = folder ? `${folder}/` : "";
  const taken = new Set(folder ? [] : [`${NEVER}.md`]);
  for (const path of paths)
    if (folderOf(path).toLowerCase() === folder.toLowerCase())
      taken.add(path.slice(prefix.length).toLowerCase());
  const stem = name.slice(0, -3);
  const extension = name.slice(-3);
  let moved = name;
  for (let n = 2; taken.has(moved.toLowerCase()); n++) moved = `${stem} ${n}${extension}`;
  return prefix + moved;
}

/** `path` is the folder `folder` or lies below it, ignoring case as Windows does. */
export function withinFolder(path: string, folder: string): boolean {
  const [inner, outer] = [path.toLowerCase(), folder.toLowerCase()];
  return inner === outer || inner.startsWith(`${outer}/`);
}

/**
 * The path the folder `from` gets when moved into `folder` ("" for the root): its own name, numbered
 * " 2" and so on when a folder there has it (ignoring case), as Move numbers a note. `folders` are
 * every folder's path.
 */
export function movedFolderPath(from: string, folder: string, folders: Iterable<string>): string {
  const name = from.slice(from.lastIndexOf("/") + 1);
  const prefix = folder ? `${folder}/` : "";
  const taken = new Set([...folders].map((path) => path.toLowerCase()));
  let moved = name;
  for (let n = 2; taken.has(`${prefix}${moved}`.toLowerCase()); n++) moved = `${name} ${n}`;
  return prefix + moved;
}

export function pageHost(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * Only note-bearing folders and completely empty ones get labels. An `attachments` folder, at any
 * depth, holds what notes embed (the cleanup's rule in `docs/ARCHITECTURE.md`): it gets one only for
 * notes put there, so it never appears and then disappears as its first image is pasted.
 */
export function folderLabels(
  notes: { path: string }[],
  folders: { path: string; empty: boolean }[],
): string[] {
  const attachments = (path: string) => path.split("/").at(-1)?.toLowerCase() === "attachments";
  return folders
    .filter(
      (folder) =>
        (folder.empty && !attachments(folder.path)) ||
        notes.some((note) =>
          note.path.toLowerCase().startsWith([folder.path.toLowerCase(), ""].join("/")),
        ),
    )
    .map((folder) => folder.path);
}
