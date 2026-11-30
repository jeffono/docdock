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
      const next = movedTarget(raw, before, after, moved);
      if (next !== null) edits.push({ from: start + node.from, to: start + node.to, text: next });
    },
  });
  let out = text;
  for (const edit of edits.reverse())
    out = out.slice(0, edit.from) + edit.text + out.slice(edit.to);
  return out;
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
  const angle = raw.startsWith("<");
  const body = angle ? raw.slice(1, -1) : raw;
  const target = decodeMarkdown(body);
  if (!target || safeHref(target) !== null || SCHEME.test(target)) return null;
  if (/^[/\\#?]/.test(target) || target.includes("\\")) return null;
  // The query or fragment stays exactly as written.
  const cut = body.search(/[?#]/);
  const path = cut < 0 ? body : body.slice(0, cut);
  const suffix = body.slice(path.length);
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
  let common = 0;
  while (
    common < after.length &&
    common < parts.length &&
    after[common].toLowerCase() === parts[common].name.toLowerCase()
  )
    common++;
  const trailing = path.endsWith("/") ? "/" : "";
  const ups = after.slice(common).map(() => "..");
  const moved = [...ups, ...parts.slice(common).map((p) => p.raw)].join("/") + trailing || ".";
  if (moved === path) return null;
  return angle ? `<${moved}${suffix}>` : moved + suffix;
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
