import { frontmatter, noteParser } from "./markdown";

export type Section = {
  level: number;
  title: string;
  from: number;
  headingTo: number;
  to: number;
  key: string;
};

/** Section ranges in the original text, including its line endings. */
export function sections(text: string): Section[] {
  const crlfs: number[] = [];
  const source = text.replace(/\r\n?/g, (ending: string, offset: number) => {
    if (ending === "\r\n") crlfs.push(offset - crlfs.length);
    return "\n";
  });
  const lines = source.split("\n");
  const meta = frontmatter((n) => lines[n - 1], lines.length);
  const body = meta ? lines.slice(meta.end).join("\n") : source;
  const bodyFrom = source.length - body.length;

  const originalOffset = (offset: number) => {
    const position = bodyFrom + offset;
    // A position on a normalized newline still points to the start of the original CRLF.
    let low = 0;
    let high = crlfs.length;
    while (low < high) {
      const middle = Math.floor((low + high) / 2);
      if (crlfs[middle] < position) low = middle + 1;
      else high = middle;
    }
    return position + low;
  };
  const lineEnd = (offset: number) => {
    const newline = body.indexOf("\n", offset);
    return newline === -1 ? body.length : newline;
  };

  const result: Section[] = [];
  const open: Section[] = [];
  const occurrences = new Map<string, number>();
  const closeSections = (boundary: number, level: number) => {
    if ((open.at(-1)?.level ?? 0) < level) return;
    let end = boundary;
    while (end > 0 && /\s/.test(body[end - 1])) end--;
    // Keep any trailing spaces on the last non-blank line.
    const to = originalOffset(lineEnd(end));
    for (let section = open.at(-1); section && section.level >= level; section = open.at(-1)) {
      section.to = to;
      open.pop();
    }
  };

  for (let node = noteParser.parse(body).topNode.firstChild; node; node = node.nextSibling) {
    const heading = /^(ATX|Setext)Heading([1-6])$/.exec(node.name);
    if (!heading && node.name !== "HorizontalRule") continue;
    const from = body.lastIndexOf("\n", node.from - 1) + 1;
    if (!heading) {
      closeSections(from, 1);
      continue;
    }

    const level = Number(heading[2]);
    closeSections(from, level);
    const [marker, closing] = node.getChildren("HeaderMark");
    const titleFrom = heading[1] === "ATX" ? marker.to : node.from;
    const titleTo = heading[1] === "ATX" ? (closing?.from ?? node.to) : marker.from;
    const title = body.slice(titleFrom, titleTo).replace(/\s+/g, " ").trim();
    const path = [...open.map((section) => section.title), title];
    const pathKey = JSON.stringify(path);
    const occurrence = occurrences.get(pathKey) ?? 0;
    occurrences.set(pathKey, occurrence + 1);

    const headingTo = originalOffset(lineEnd(node.to));
    const section = {
      level,
      title,
      from: originalOffset(from),
      headingTo,
      to: headingTo,
      key: JSON.stringify([...path, occurrence]),
    };
    result.push(section);
    open.push(section);
  }
  closeSections(body.length, 1);
  return result;
}

/** Line breaks as the reading view counts them, so sections line up with its source ranges. */
export const normalize = (text: string) => text.replace(/\r\n?/g, "\n");

export function liveKeys(text: string, keys: Iterable<string>): string[] {
  const present = new Set(sections(text).map((section) => section.key));
  return Array.from(keys).filter((key) => present.has(key));
}
