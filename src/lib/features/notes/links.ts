import { decodeMarkdown, frontmatter, imagePath, noteParser, safeHref } from "./markdown";

const SCHEME = /^[a-z][a-z\d+.-]*:/i;
/** Characters a destination segment cannot hold as themselves: Markdown or a URL reads them otherwise. */
const sensitive = (c: string) => c <= " " || c === "\u007f" || `"#%&'()*<>?[\\]^\`{|}`.includes(c);

const folders = (note: string) => note.split("/").slice(0, -1);
// The same unreserved characters as attachment_link in notes.rs.
const encodeDestination = (char: string) => /[^\w.~-]/u.test(char);

/** Resolve a decoded Markdown destination. Match the resulting path against the notes listing. */
export function notePath(href: string, note: string): string | null {
  const [destination] = href.split("#", 1);
  // A fragment alone is a local anchor. The final segment must actually name a note file.
  if (/(?:^|\/)(?:\.|%2e){0,2}$/i.test(destination) || /%2f|\p{Cc}/iu.test(destination))
    return null;
  const path = imagePath(destination, note);
  return path && /\.md$/i.test(path) && !/\p{Cc}/u.test(path) ? path : null;
}

/** Insert an ordinary Markdown link, with the same segment encoding as pasted attachments. */
export function noteLink(title: string, from: string, to: string): string {
  const source = folders(from);
  const target = to.split("/");
  // Compare only folders: the destination must always include the file itself.
  let common = 0;
  while (
    common < source.length &&
    common < target.length - 1 &&
    source[common].toLowerCase() === target[common].toLowerCase()
  )
    common++;
  const path = [
    ...source.slice(common).map(() => ".."),
    ...target.slice(common).map((name) => encodeName(name, encodeDestination)),
  ].join("/");
  const label = title.replace(/\s+/g, " ").replace(/[\\[\]<>&`*_~^]/g, "\\$&");
  return `[${label}](${path})`;
}

/**
 * The text of a note moved from `from` to `to`, with every relative link and image destination
 * (inline, and reference definitions) pointing at the same file from the new folder. Web, email and
 * `#` targets, absolute paths, paths that leave the notes folder and anything in code or the
 * frontmatter stay as they are; so does every other byte, line endings and a byte order mark
 * included. Raw HTML is not touched: it shows as text (decision 0007).
 *
 * With `folder`, the note moved with the whole folder `folder.from`, now `folder.to`: a target inside
 * it moved too, so it is pointed at where it is now, and a link that already reaches it stays.
 */
export function movedLinks(
  text: string,
  from: string,
  to: string,
  folder?: { from: string; to: string },
): string {
  const before = folders(from);
  const after = folders(to);
  const moved = folder && { from: folder.from.split("/"), to: folder.to.split("/") };
  if (before.join("/").toLowerCase() === after.join("/").toLowerCase()) return text;
  return rewriteDestinations(text, (raw) => movedTarget(raw, before, after, moved));
}

/** A note or, with `folder`, a folder and everything below it, moved from `from` to `to`. */
export type LinkMove = { from: string; to: string; folder?: boolean };

/**
 * The text of `note` with every relative link and image destination (inline, and reference
 * definitions) that resolves to a moved note, or for a folder move to any path below `from`,
 * pointed at its new path from `note`'s folder. Matching ignores case, as Windows does. Segments the
 * move left as they were keep the link's spelling; new names are encoded as `movedLinks` encodes
 * folder names. Everything `movedLinks` leaves alone stays, and so does every unmatched link; with
 * nothing matched, `text` itself comes back. Undo passes the moves reversed. A destination resolves
 * as the reader resolves it (`readerPath`); one the reader reads differently from its segments, such
 * as `sub%2Ffoto.png`, is written anew in canonical form.
 */
export function inboundLinks(text: string, note: string, moves: LinkMove[]): string {
  const base = folders(note);
  const plans = moves.map((move) => ({
    from: move.from.split("/"),
    to: move.to.split("/"),
    folder: !!move.folder,
  }));
  return rewriteDestinations(text, (raw, kind) => {
    const link = destination(raw, note);
    if (!link) return null;
    const at = readerPath(link.target, note, kind);
    if (!at) return null;
    const spelled = resolved(link.path, base);
    const parts =
      spelled && spelled.map((part) => part.name.toLowerCase()).join("/") === at.toLowerCase()
        ? spelled
        : at.split("/").map((name) => ({ name, raw: encodeName(name) }));
    if (!parts.length || parts.some((part) => /[:\\]/.test(part.name))) return null;
    const move = plans.find(({ from, folder }) =>
      folder ? startsWith(parts, from) : parts.length === from.length && startsWith(parts, from),
    );
    if (!move) return null;
    // A name the move kept exactly keeps the link's spelling, whatever its case: the last one when
    // both paths end in it, the folders above where both paths start with them.
    const last = move.from.length - 1;
    const target = [
      ...move.to.map((name, i) => {
        const at = i === move.to.length - 1 ? last : i < last ? i : -1;
        return at >= 0 && move.from[at] === name ? parts[at] : { name, raw: encodeName(name) };
      }),
      ...parts.slice(move.from.length),
    ];
    const next = relative(target, base, link.path);
    if (next === link.path) return null;
    return link.angle ? `<${next}${link.suffix}>` : next + link.suffix;
  });
}

/**
 * `text` with each link and image destination (inline, and reference definitions) replaced by what
 * `edit` answers for it as written, or kept where it answers null. Code, the frontmatter and raw HTML
 * are never offered, and every other byte stays, line endings and a byte order mark included.
 */
function rewriteDestinations(
  text: string,
  edit: (raw: string, kind: DestinationKind) => string | null,
): string {
  // Same length as `text`, so offsets match: the parser sees `\n` line ends.
  const flat = text.replace(/\r(?!\n)/g, "\n").replace(/\r/g, " ");
  // A byte order mark is ignored for detection only; the offsets below still count it.
  const lines = text.replace(/^﻿/, "").split(/\r\n?|\n/);
  const meta = frontmatter((n) => lines[n - 1], lines.length);
  let start = 0;
  if (meta) {
    const flatLines = flat.split("\n");
    for (let n = 0; n < meta.end; n++) start += flatLines[n].length + 1;
    start = Math.min(start, flat.length);
  }
  const edits: { from: number; to: number; text: string }[] = [];
  noteParser.parse(flat.slice(start)).iterate({
    enter(node) {
      if (node.name !== "URL") return;
      const parent = node.node.parent?.name ?? "";
      if (!/^(Link|Image|LinkReference)$/.test(parent)) return;
      const raw = text.slice(start + node.from, start + node.to);
      const next = edit(raw, parent as DestinationKind);
      if (next !== null) edits.push({ from: start + node.from, to: start + node.to, text: next });
    },
  });
  let out = text;
  for (const edit of edits.reverse())
    out = out.slice(0, edit.from) + edit.text + out.slice(edit.to);
  return out;
}

/** The node a destination belongs to: a link, an image or a reference definition. */
type DestinationKind = "Link" | "Image" | "LinkReference";

/**
 * Where the reader takes `url`, a destination decoded, in `note` (`render.ts`): an image's file by
 * `imagePath`; a link's note by `notePath`, else nothing for a web or email address, else its file by
 * `imagePath` unless it names a note. A reference definition serves links and images alike: an image where `imagePath`
 * resolves it, otherwise a link. Null where the reader follows nothing inside the folder.
 */
function readerPath(url: string, note: string, kind: DestinationKind): string | null {
  if (kind !== "Link") {
    const image = imagePath(url, note);
    if (image !== null || kind === "Image") return image;
  }
  const linked = notePath(url, note);
  if (linked !== null) return linked;
  if (safeHref(url) !== null || SCHEME.test(url)) return null;
  // Another file, such as a PDF; a note `notePath` refused stays unfollowed.
  const file = imagePath(url, note);
  return file === null || /\.md$/i.test(file) ? null : file;
}

/**
 * A note's text before a move rewrote its links, at `path`, and the text the move wrote; `folder`, the
 * folder's path before, when the note moved with it.
 */
export type LinkRewrite = { before: string; after: string; path: string; folder?: string };

/**
 * The text that takes back a move's link rewrite, for a note holding `text` moved back from `from` to
 * `to` (and `folder` as for `movedLinks`). While it still holds what the move wrote: its exact text
 * from before the move, so nothing the move changed is spelled differently, pointed from `to` when
 * that is a free name rather than the path it left. Otherwise its links recomputed for where it is
 * back, keeping any later edit.
 */
export function revertedLinks(
  text: string,
  rewrite: LinkRewrite | undefined,
  from: string,
  to: string,
  folder?: { from: string; to: string },
): string {
  if (!rewrite || text !== rewrite.after) return movedLinks(text, from, to, folder);
  // Back at its own path, this is `before` itself.
  const back = folder && rewrite.folder !== undefined && { from: rewrite.folder, to: folder.to };
  return movedLinks(rewrite.before, rewrite.path, to, back || undefined);
}

/** A segment as the reader gets it: Markdown escapes and entities, then percent-encoding. */
function segmentName(raw: string): string | null {
  try {
    return decodeURIComponent(decodeMarkdown(raw).replace(/%(?![a-f\d]{2})/gi, "%25"));
  } catch {
    return null;
  }
}

type Part = { name: string; raw: string };

/** `path` read from the folder `base` as the folders and name it names; null where it leaves it. */
function resolved(path: string, base: string[]): Part[] | null {
  const parts = base.map((name) => ({ name, raw: encodeName(name) }));
  for (const segment of path.split("/")) {
    const name = segmentName(segment);
    if (name === null || name.includes("/")) return null;
    if (!name || name === ".") continue;
    if (name === "..") {
      if (!parts.length) return null;
      parts.pop();
    } else parts.push({ name, raw: segment });
  }
  return parts;
}

/** `parts` start with the folder names `prefix`, ignoring case as Windows does. */
const startsWith = (parts: Part[], prefix: string[]) =>
  prefix.length <= parts.length &&
  prefix.every((name, i) => name.toLowerCase() === parts[i].name.toLowerCase());

/**
 * `raw` as written, `<...>` or bare, pointing at the same file from `after`; null to keep it. Only the
 * leading `..` segments and the folders the note left change: the segments the link already had keep
 * their exact spelling, and folder names taken from the note path are percent-encoded wherever
 * Markdown or a URL would read a character differently. A target inside the `folder` moved along is
 * where that folder is now.
 */
function movedTarget(
  raw: string,
  before: string[],
  after: string[],
  folder?: { from: string[]; to: string[] },
): string | null {
  const link = destination(raw);
  if (!link) return null;
  const { path } = link;
  let parts = resolved(path, before);
  if (!parts) return null;
  if (folder && startsWith(parts, folder.from)) {
    parts = [
      ...folder.to.map((name) => ({ name, raw: encodeName(name) })),
      ...parts.slice(folder.from.length),
    ];
    // Read from the new folder, the link may still reach it, as between notes inside.
    const now = resolved(path, after);
    if (
      now &&
      now.length === parts.length &&
      startsWith(
        now,
        parts.map((part) => part.name),
      )
    )
      return null;
  }
  const moved = relative(parts, after, path);
  if (moved === path) return null;
  return link.angle ? `<${moved}${link.suffix}>` : moved + link.suffix;
}

/**
 * A relative destination as written, `<...>` or bare, split into its path and the query or fragment
 * kept exactly as written, with `target`, the destination decoded as the reader reads it; null for
 * `#` and absolute targets, and, without `note`, for web and email ones. With `note`, the one whose
 * text holds it, the caller tells those apart as the reader does (`readerPath`), so `www.x.md` can be
 * a note beside it.
 */
function destination(
  raw: string,
  note?: string,
): { angle: boolean; path: string; suffix: string; target: string } | null {
  const angle = raw.startsWith("<");
  const body = angle ? raw.slice(1, -1) : raw;
  const target = decodeMarkdown(body);
  if (!target) return null;
  if (note === undefined && (safeHref(target) !== null || SCHEME.test(target))) return null;
  if (/^[/\\#?]/.test(target) || target.includes("\\")) return null;
  const cut = body.search(/[?#]/);
  const path = cut < 0 ? body : body.slice(0, cut);
  return { angle, path, suffix: body.slice(path.length), target };
}

/**
 * `parts` reached from the folder `base`: leading `..` segments, then the segments past the folders
 * they share as spelled in `parts`, keeping the trailing slash `written` had.
 */
function relative(parts: Part[], base: string[], written: string): string {
  let common = 0;
  while (
    common < base.length &&
    common < parts.length &&
    base[common].toLowerCase() === parts[common].name.toLowerCase()
  )
    common++;
  const trailing = written.endsWith("/") ? "/" : "";
  const ups = base.slice(common).map(() => "..");
  return [...ups, ...parts.slice(common).map((p) => p.raw)].join("/") + trailing || ".";
}

/** A folder name as a destination segment that reads back as the same name. */
function encodeName(name: string, encode = sensitive): string {
  return Array.from(name, (c) =>
    encode(c)
      ? Array.from(
          new TextEncoder().encode(c),
          (b) => `%${b.toString(16).toUpperCase().padStart(2, "0")}`,
        ).join("")
      : c,
  ).join("");
}
