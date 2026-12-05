// Applying and removing colors (decision 0021): the edit that wraps the selection in a span, or
// changes or unwraps the span it already is. Pure; the editor dispatches the result.
import type { SyntaxNode, Tree } from "@lezer/common";
import { attributesFor, htmlColor, htmlFor, type SpanColors, spanAttributes } from "./colors";

/** For each kind, a name to set, `null` to remove it, or absent to keep it. */
export type ColorChange = { text?: string | null; background?: string | null };

export type ColorEdit = {
  from: number;
  to: number;
  insert: string;
  /** The text that shows colored, to select after the edit. */
  anchor: number;
  head: number;
};

type Options = {
  /** Write Obsidian's HTML form for new spans. */
  html: boolean;
  /** A palette name's light value, for the HTML form. */
  hex: (name: string) => string | undefined;
};

/** The colored span whose text is exactly `from`–`to`, or holds the empty selection at `from`. */
function spanAt(tree: Tree, from: number, to: number): SyntaxNode | null {
  for (let node: SyntaxNode | null = tree.resolveInner(from, 1); node; node = node.parent) {
    if (node.name !== "ColorSpan" && node.name !== "HtmlColor") continue;
    const [open, close] = node.getChildren(
      node.name === "ColorSpan" ? "ColorMark" : "HtmlColorMark",
    );
    if (!open || !close) continue;
    const exact = (from === open.to && to === close.from) || (from === node.from && to === node.to);
    const inside = from === to && from >= open.to && from <= close.from;
    if (exact || inside) return node;
  }
  return null;
}

function merged(colors: SpanColors, change: ColorChange): SpanColors {
  const next = { ...colors };
  for (const kind of ["text", "background"] as const) {
    if (change[kind] === null) delete next[kind];
    else if (change[kind] !== undefined) next[kind] = change[kind];
  }
  return next;
}

/**
 * The edit that applies `change` to `from`–`to` of `doc`, parsed as `tree`: a span whose text that
 * is, or that holds the cursor, changes or loses its colors in its own form; other text gets a new
 * span, in HTML when chosen. `null` when nothing changes, such as removing a color from plain text.
 */
export function colorEdit(
  doc: string,
  tree: Tree,
  from: number,
  to: number,
  change: ColorChange,
  options: Options,
): ColorEdit | null {
  const inner = spanAt(tree, from, to);
  if (inner) {
    const html = inner.name === "HtmlColor";
    const [open, close] = inner.getChildren(html ? "HtmlColorMark" : "ColorMark");
    const text = doc.slice(open.to, close.from);
    let span = inner;
    let colors = html
      ? (htmlColor(doc.slice(inner.from, inner.to))?.colors ?? {})
      : (spanAttributes(doc.slice(close.from + 1, inner.to))?.colors ?? {});
    // Obsidian nests a tag per color: tags wrapping exactly this one color the same text.
    for (let outer = span.parent; html && outer?.name === "HtmlColor"; outer = outer.parent) {
      const [outerOpen, outerClose] = outer.getChildren("HtmlColorMark");
      if (outerOpen?.to !== span.from || outerClose?.from !== span.to) break;
      colors = { ...htmlColor(doc.slice(outer.from, outer.to))?.colors, ...colors };
      span = outer;
    }
    const next = merged(colors, change);
    const written = write(text, next, html, options);
    if (written === null || written.insert === doc.slice(span.from, span.to)) return null;
    return { from: span.from, to: span.to, ...placed(span.from, written) };
  }
  const next = merged({}, change);
  if (!next.text && !next.background) return null;
  const written = write(doc.slice(from, to), next, options.html, options);
  return written && { from, to, ...placed(from, written) };
}

/** `text` with `colors` in one form, and where `text` sits in it; plain text without colors. */
function write(text: string, colors: SpanColors, html: boolean, options: Options) {
  if (!colors.text && !colors.background) return { insert: text, start: 0, end: text.length };
  if (!html) {
    const insert = `[${text}]${attributesFor(colors)}`;
    return { insert, start: 1, end: 1 + text.length };
  }
  // A name becomes its hex value; a hex value read from the note stays.
  const hex = (value?: string) => (value?.startsWith("#") ? value : value && options.hex(value));
  const values = { text: hex(colors.text), background: hex(colors.background) };
  if ((colors.text && !values.text) || (colors.background && !values.background)) return null;
  const insert = htmlFor(text, values);
  const closing = /(<\/(?:span|mark)>)+$/.exec(insert)?.[0].length ?? 0;
  const end = insert.length - closing;
  return { insert, start: end - text.length, end };
}

function placed(at: number, written: { insert: string; start: number; end: number }) {
  return { insert: written.insert, anchor: at + written.start, head: at + written.end };
}
