// Reading view: notes rendered from the editor's own parser into a small element model, then into
// DOM nodes. Note text only ever becomes text nodes or allowlisted attribute values; no HTML is parsed.
import type { SyntaxNode } from "@lezer/common";
import { fenceRenderer, MAX_SOURCE, type Manifest } from "../../plugins/contract";
import { fenceFrames, keepFrameHeights } from "../../plugins/host";
import { attachmentKind, noteAssetUrl } from "./asset-url";
import { codeLanguage, codeSpans } from "./code-colors";
import { colorClass } from "./color-sheet";
import { htmlColor, spanAttributes } from "./colors";
import { type Embed, fillEmbed } from "./embeds";
import { notePath } from "./links";
import { MADE_NAME } from "./list";
import {
  alert,
  type Definitions,
  decodeEntity,
  definitions,
  footnoteLabel,
  frontmatter,
  type ImageRun,
  imagePath,
  imageRuns,
  imageUrl,
  linkTarget,
  mathText,
  maxDepth,
  noteParser,
  safeHref,
} from "./markdown";

type Tag =
  | "a"
  | "blockquote"
  | "br"
  | "button"
  | "code"
  | "del"
  | "details"
  | "div"
  | "em"
  | "h1"
  | "h2"
  | "h3"
  | "h4"
  | "h5"
  | "h6"
  | "header"
  | "hr"
  | "img"
  | "input"
  | "li"
  | "mark"
  | "ol"
  | "p"
  | "pre"
  | "span"
  | "strong"
  | "summary"
  | "table"
  | "tbody"
  | "td"
  | "th"
  | "thead"
  | "tr"
  | "ul";
type Attrs = {
  class?: string;
  href?: string;
  "data-note-link"?: string;
  title?: string;
  src?: string;
  alt?: string;
  type?: "button";
  loading?: "lazy";
  "data-image"?: string;
  "aria-label"?: string;
  id?: string;
  start?: number;
  checked?: boolean;
  open?: boolean;
};
export type Element = { tag: Tag; attrs?: Attrs; children?: Content[]; embed?: Embed };
export type Content = Element | string;

const el = (tag: Tag, attrs?: Attrs, children?: Content[]): Element => ({ tag, attrs, children });
const formulas = new WeakMap<Element, { tex: string; displayMode: boolean }>();
/** Code blocks a plugin can draw, when the view renders them (`renderNote`'s `fences`). */
const fences = new WeakMap<Element, { plugin: Manifest; source: string }>();

/**
 * Where an element's content comes from in the note, line breaks normalized as the editor counts
 * them. Kept beside the model, which stays plain data.
 */
const sources = new WeakMap<Element, { from: number; to: number }>();
export function sourceRange(element: Element) {
  return sources.get(element);
}
function sourced<T extends Element>(element: T, from: number, to: number): T {
  sources.set(element, { from, to });
  return element;
}
/** The model element each rendered DOM element was built from. */
const built = new WeakMap<Node, Element>();
export function builtFrom(node: Node) {
  return built.get(node);
}

/** Renders a whole note: the frontmatter header, then the Markdown after it. `note` is its path. */
export function noteModel(source: string, note: string | null, imagesOnly = false): Content[] {
  const text = source.replace(/\r\n?/g, "\n");
  const lines = text.split("\n");
  const meta = frontmatter((n) => lines[n - 1], lines.length);
  const out: Content[] = [];
  let body = text;
  if (meta) {
    body = lines.slice(meta.end).join("\n");
    if (meta.title || meta.tags.length) {
      // Each value is found from its key on: the title after `title:`, tags after `tags:`.
      const after = (key: RegExp) => {
        let from = 0;
        for (const line of lines.slice(0, meta.end - 1)) {
          const match = line.match(key);
          if (match) return from + match[0].length;
          from += line.length + 1;
        }
        return 0;
      };
      const end = text.length - body.length;
      const header: Content[] = [];
      if (meta.title) header.push(sourced(el("h1", {}, [meta.title]), after(/^title:/), end));
      if (meta.tags.length)
        header.push(
          sourced(
            el(
              "div",
              { class: "tags" },
              meta.tags.map((tag) => el("span", {}, [tag])),
            ),
            after(/^tags?:/),
            end,
          ),
        );
      out.push(sourced(el("header", { class: "note-header" }, header), 0, end));
    }
  }
  const tree = noteParser.parse(body);
  const slice = (from: number, to: number) => body.slice(from, to);
  const renderer = new Renderer(
    slice,
    note,
    definitions(tree.topNode, slice),
    text.length - body.length,
    imagesOnly,
  );
  renderer.blocks(tree.topNode, out);
  return out;
}

const blockTags = new Set<Tag>([
  "blockquote",
  "br",
  "details",
  "div",
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "header",
  "li",
  "p",
  "pre",
  "summary",
  "td",
  "th",
]);
/** The text a reader sees, with blocks kept apart by spaces. */
function plain(content: Content): string {
  if (typeof content === "string") return content;
  const inner = (content.children ?? []).map(plain).join("");
  return blockTags.has(content.tag) ? ` ${inner} ` : inner;
}
const words = (content: Content) => plain(content).replace(/\s+/g, " ").trim();

/**
 * The name for a note still called `Untitled`, as a reader sees it: the frontmatter title (marked, as
 * the file then follows a title that stays), else a top-level first heading, else the first words of the
 * text. Null when the note shows no text.
 */
export function noteName(source: string): { title: string; frontmatter: boolean } | null {
  const model = noteModel(source, "");
  const meta = model[0];
  const metaTitle =
    typeof meta !== "string" && meta?.tag === "header"
      ? meta.children?.find((child) => typeof child !== "string" && child.tag === "h1")
      : undefined;
  if (metaTitle && words(metaTitle)) return { title: words(metaTitle), frontmatter: true };
  const body = model.filter((block) => typeof block === "string" || block.tag !== "header");
  const top = body.find((block) => words(block));
  if (!top) return null;
  if (typeof top !== "string" && top.tag === "h1") return { title: words(top), frontmatter: false };
  const text = Array.from(body.map(words).join(" ").replace(/\s+/g, " ").trim());
  if (text.length <= MADE_NAME) return { title: text.join(""), frontmatter: false };
  // Cut in code points: a lone half of a surrogate pair is no valid file name.
  const cut = text.slice(0, MADE_NAME + 1);
  const space = cut.lastIndexOf(" ");
  return { title: cut.slice(0, space > 0 ? space : MADE_NAME).join(""), frontmatter: false };
}

class Renderer {
  constructor(
    readonly slice: (from: number, to: number) => string,
    /** Null for content that is not a note, such as a page article: it never shows local images. */
    readonly note: string | null,
    readonly defs: Definitions,
    /** Where the parsed text starts in the note, after any frontmatter. */
    readonly base = 0,
    readonly imagesOnly = false,
  ) {}

  /** Marks `element` as showing the parsed text from `from` to `to`. */
  at<T extends Element>(element: T, from: number, to: number): T {
    return sourced(element, this.base + from, this.base + to);
  }

  /** Current nesting; beyond `maxDepth` the rest of a node is shown as text. */
  depth = 0;
  nested<T>(node: SyntaxNode, render: () => T, fallback: (text: string) => T): T {
    if (this.depth >= maxDepth) return fallback(this.slice(node.from, node.to));
    this.depth++;
    try {
      return render();
    } finally {
      this.depth--;
    }
  }

  blocks(parent: SyntaxNode, out: Content[], skipTo = -1) {
    for (let node = parent.firstChild; node; node = node.nextSibling) {
      if (node.name === "QuoteMark" || node.name === "ListMark") continue;
      const block = this.block(node, skipTo);
      if (block) out.push(block);
    }
  }

  block(node: SyntaxNode, skipTo = -1): Element | null {
    const block = this.nested(
      node,
      () => this.blockAt(node, skipTo),
      (text) => el("p", { class: "raw" }, [text]),
    );
    return block && !sources.has(block) ? this.at(block, node.from, node.to) : block;
  }

  blockAt(node: SyntaxNode, skipTo: number): Element | null {
    const { name } = node;
    const heading = name.match(/^(?:ATX|Setext)Heading(\d)$/);
    if (heading) return el(`h${heading[1]}` as Tag, {}, this.inline(node, node.from, node.to));
    switch (name) {
      case "Paragraph": {
        return this.paragraph(node, Math.max(node.from, skipTo));
      }
      case "Blockquote": {
        const line = this.slice(node.from, node.to).split("\n")[0];
        const callout = alert(line);
        const children: Content[] = [];
        this.blocks(node, children, callout ? node.from + line.length + 1 : -1);
        if (!callout) return el("blockquote", {}, children);
        const attrs = { class: `markdown-alert-${callout.kind}` };
        if (callout.open === undefined) return el("blockquote", attrs, children);
        return el("details", { ...attrs, open: callout.open }, [
          el("summary", {}, [callout.title ?? callout.kind.toUpperCase()]),
          ...children,
        ]);
      }
      case "BulletList":
      case "OrderedList": {
        const items: Content[] = [];
        this.blocks(node, items);
        const first = node.firstChild?.getChild("ListMark");
        const start = first ? Number.parseInt(this.slice(first.from, first.to), 10) : 1;
        return name === "BulletList"
          ? el("ul", {}, items)
          : el("ol", start !== 1 && Number.isFinite(start) ? { start } : {}, items);
      }
      case "ListItem": {
        const children: Content[] = [];
        for (let child = node.firstChild; child; child = child.nextSibling) {
          if (child.name === "ListMark") continue;
          if (child.name === "Task") {
            const marker = child.getChild("TaskMarker");
            const label = this.inline(child, marker?.to ?? child.from, child.to);
            const checked = !!marker && /x/i.test(this.slice(marker.from, marker.to));
            children.push(
              this.at(
                el("input", { checked, "aria-label": this.plain(label).trim() || undefined }),
                marker?.from ?? child.from,
                marker?.to ?? child.from,
              ),
              ...label,
            );
          } else {
            const block = this.block(child);
            if (block) children.push(block);
          }
        }
        return el("li", {}, children);
      }
      case "FencedCode":
      case "CodeBlock": {
        const text = this.code(node);
        const info = node.getChild("CodeInfo");
        const children: Content[] = [];
        let pos = 0;
        for (const span of codeSpans(text, info ? this.slice(info.from, info.to) : "")) {
          if (span.from > pos) children.push(text.slice(pos, span.from));
          children.push(el("span", { class: span.className }, [text.slice(span.from, span.to)]));
          pos = span.to;
        }
        if (pos < text.length) children.push(text.slice(pos));
        // The code starts on the line after an opening fence.
        const fence = name === "FencedCode" ? this.slice(node.from, node.to).indexOf("\n") : -1;
        const from =
          name === "FencedCode" ? (fence < 0 ? node.to : node.from + fence + 1) : node.from;
        const block = el("pre", {}, [this.at(el("code", {}, children), from, node.to)]);
        const plugin = info && fenceRenderer(this.slice(info.from, info.to));
        if (plugin && text.length <= MAX_SOURCE) fences.set(block, { plugin, source: text });
        return block;
      }
      case "HorizontalRule":
        return el("hr");
      case "DisplayMath":
        return this.formula(node, true);
      case "Table":
        return this.table(node);
      case "LinkReference":
        return null;
      case "FootnoteDefinition": {
        const mark = node.getChild("FootnoteMark");
        const label = mark ? footnoteLabel(this.slice(mark.from, mark.to)) : "";
        return el("div", { class: "footnote", id: `note-fn-${label}` }, [
          this.at(
            el("span", { class: "footnote-label" }, [label]),
            mark?.from ?? node.from,
            mark?.to ?? node.from,
          ),
          " ",
          ...this.inline(node, mark?.to ?? node.from, node.to),
        ]);
      }
      default:
        // Raw HTML blocks, comments and anything unknown stay visible as text.
        return el("p", { class: "raw" }, [this.slice(node.from, node.to)]);
    }
  }

  formula(node: SyntaxNode, displayMode: boolean): Element {
    const source = this.slice(node.from, node.to);
    const element = el(displayMode ? "div" : "span", displayMode ? { class: "math-block" } : {}, [
      source,
    ]);
    formulas.set(element, { tex: mathText(node, this.slice), displayMode });
    return this.at(element, node.from, node.to);
  }

  /**
   * A paragraph from `from`: its runs of image lines as grids (`imageRuns`), the lines around them
   * as text. Split in several, the parts share a wrapper that lays them out as siblings.
   */
  paragraph(node: SyntaxNode, from: number): Element | null {
    const parts: Element[] = [];
    let pos = from;
    const text = (to: number) => {
      if (!this.slice(pos, to).trim()) return;
      const children = this.inline(node, pos, to);
      if (children.length) parts.push(this.at(el("p", {}, children), pos, to));
    };
    const localImage = (child: SyntaxNode) => {
      const target = linkTarget(child, this.slice, this.defs);
      return this.note !== null && target !== null && imageUrl(target.url, this.note) !== null;
    };
    for (const run of imageRuns(node, this.slice, from, localImage)) {
      const grid = this.imageGrid(run);
      if (!grid) continue;
      text(run.from);
      parts.push(grid);
      pos = run.to;
    }
    if (parts.length === 1 && !this.slice(pos, node.to).trim())
      return this.at(parts[0], from, node.to);
    text(node.to);
    if (parts.length <= 1) return parts[0] ?? null;
    return this.at(el("div", { class: "image-split" }, parts), from, node.to);
  }

  /** The grid of a run of local images, or null if any of them is not one. */
  imageGrid(run: ImageRun): Element | null {
    const thumbs: Element[] = [];
    for (const child of run.images) {
      const [image] = this.inlineNode(child);
      if (typeof image === "string" || image?.tag !== "img") return null;
      const path = image.attrs?.["data-image"];
      if (!path) return null;
      const label = image.attrs?.alt?.trim() || path.slice(path.lastIndexOf("/") + 1);
      thumbs.push(
        this.at(
          el(
            "button",
            { type: "button", class: "image-thumb", "data-image": path, "aria-label": label },
            [image],
          ),
          child.from,
          child.to,
        ),
      );
    }
    return this.at(el("div", { class: "image-grid" }, thumbs), run.from, run.to);
  }

  /** Code lines without their fences and without the container prefix the fence itself has. */
  code(node: SyntaxNode): string {
    // Container prefixes: the quote markers the parser assigns to the block, then as many spaces
    // as precede the code's own start (list or quote indentation).
    let indent = 0;
    while (node.from - indent > 0 && this.slice(node.from - indent - 1, node.from - indent) === " ")
      indent++;
    // The one space after a quote marker belongs to the marker.
    if (indent && this.slice(node.from - indent - 1, node.from - indent) === ">") indent--;
    const quotes = node.getChildren("QuoteMark");
    const lines: string[] = [];
    let start = node.from;
    for (const line of this.slice(node.from, node.to).split("\n")) {
      const end = start + line.length;
      if (start === node.from) lines.push(line);
      else {
        let from = start;
        for (const quote of quotes)
          if (quote.from >= start && quote.to <= end) from = Math.max(from, quote.to);
        if (from > start && this.slice(from, from + 1) === " ") from++;
        lines.push(this.slice(from, end).replace(new RegExp(`^ {0,${indent}}`), ""));
      }
      start = end + 1;
    }
    if (node.name === "FencedCode") {
      lines.shift();
      if (node.lastChild?.name === "CodeMark" && lines.length) lines.pop();
    }
    return lines.join("\n");
  }

  table(node: SyntaxNode): Element {
    const rows = node.getChildren("TableRow");
    const header = node.getChild("TableHeader");
    const delimiter = node.getChildren("TableDelimiter")[0];
    const aligns = delimiter
      ? this.slice(delimiter.from, delimiter.to)
          .replace(/^\||\|$/g, "")
          .split("|")
          .map((cell) => {
            const value = cell.trim();
            if (value.startsWith(":") && value.endsWith(":")) return "align-center";
            if (value.endsWith(":")) return "align-right";
            return "";
          })
      : [];
    const row = (line: SyntaxNode, tag: "th" | "td") =>
      el(
        "tr",
        {},
        line
          .getChildren("TableCell")
          .map((cell, i) =>
            this.at(
              el(tag, aligns[i] ? { class: aligns[i] } : {}, this.inline(cell, cell.from, cell.to)),
              cell.from,
              cell.to,
            ),
          ),
      );
    const parts: Content[] = [];
    if (header) parts.push(el("thead", {}, [row(header, "th")]));
    if (rows.length)
      parts.push(
        el(
          "tbody",
          {},
          rows.map((line) => row(line, "td")),
        ),
      );
    return el("table", {}, parts);
  }

  /** Inline content of `parent` between `from` and `to`; syntax marks are dropped. */
  inline(parent: SyntaxNode, from: number, to: number, trim = true): Content[] {
    const out: Content[] = [];
    let pos = from;
    const text = (end: number) => {
      // Continuation-line indentation is not content.
      if (end > pos) push(out, this.slice(pos, end).replace(/\n[ \t]+/g, "\n"));
    };
    for (let child = parent.firstChild; child; child = child.nextSibling) {
      if (child.to <= from) continue;
      if (child.from >= to) break;
      text(child.from);
      pos = Math.max(pos, child.to);
      // Continuation-line prefixes and the space after them are container syntax.
      if (child.name === "QuoteMark" && this.slice(pos, pos + 1) === " ") pos++;
      for (const item of this.inlineNode(child)) push(out, item);
    }
    text(to);
    // Leading and trailing whitespace of a block is not content.
    if (trim && typeof out[0] === "string") out[0] = out[0].trimStart();
    const last = out.length - 1;
    if (trim && typeof out[last] === "string") out[last] = (out[last] as string).trimEnd();
    return out.filter((item) => item !== "");
  }

  inlineNode(node: SyntaxNode): Content[] {
    return this.nested(
      node,
      () => this.inlineAt(node),
      (text) => [text],
    );
  }

  inlineAt(node: SyntaxNode): Content[] {
    const all = () => this.inline(node, node.from, node.to);
    const whole = <T extends Element>(element: T) => this.at(element, node.from, node.to);
    switch (node.name) {
      case "Emphasis":
        return [whole(el("em", {}, all()))];
      case "StrongEmphasis":
        return [whole(el("strong", {}, all()))];
      case "Strikethrough":
        return [whole(el("del", {}, all()))];
      case "Highlight":
        return [whole(el("mark", {}, all()))];
      case "ColorSpan":
      case "HtmlColor": {
        const marks = node.getChildren(node.name === "ColorSpan" ? "ColorMark" : "HtmlColorMark");
        if (marks.length !== 2) return [this.slice(node.from, node.to)];
        const colors =
          node.name === "ColorSpan"
            ? spanAttributes(this.slice(marks[1].from + 1, node.to))?.colors
            : htmlColor(this.slice(node.from, node.to))?.colors;
        // Spaces inside a span are its text, not a block's edges.
        const label = this.inline(node, marks[0].to, marks[1].from, false);
        const classes = colors ? colorClass(colors) : "";
        // The source it covers runs to the end of `]{…}` or the closing tag, so text after it
        // never maps into the attributes.
        return classes
          ? [this.at(el("span", { class: classes }, label), marks[0].to, node.to)]
          : label;
      }
      case "InlineMath":
        return [this.formula(node, false)];
      case "InlineCode": {
        const marks = node.getChildren("CodeMark");
        const code = this.slice(marks[0]?.to ?? node.from, marks[1]?.from ?? node.to)
          .replace(/\n/g, " ")
          .replace(/^ (.*[^ ].*) $/, "$1");
        return [
          this.at(el("code", {}, [code]), marks[0]?.to ?? node.from, marks[1]?.from ?? node.to),
        ];
      }
      case "Link": {
        const marks = node.getChildren("LinkMark");
        const label = this.inline(node, marks[0]?.to ?? node.from, marks[1]?.from ?? node.to);
        const target = linkTarget(node, this.slice, this.defs);
        if (!target) return [this.slice(node.from, node.to)];
        const internal = this.note !== null && notePath(target.url, this.note);
        const href = internal ? "#" : safeHref(target.url);
        const attrs: Attrs = target.title
          ? { href: href ?? undefined, title: target.title }
          : { href: href ?? undefined };
        if (internal) attrs["data-note-link"] = target.url;
        return href
          ? [this.at(el("a", attrs, label), marks[0]?.to ?? node.from, marks[1]?.from ?? node.to)]
          : label;
      }
      case "Image": {
        const marks = node.getChildren("LinkMark");
        const alt = this.plain(
          this.inline(node, marks[0]?.to ?? node.from, marks[1]?.from ?? node.to),
        );
        const target = linkTarget(node, this.slice, this.defs);
        if (!target) return [this.slice(node.from, node.to)];
        const path = this.note === null ? null : imagePath(target.url, this.note);
        if (path === null) return [alt];
        const kind = attachmentKind(path);
        if (!kind) return [alt];
        if (kind !== "image") {
          const label = alt.trim() || path.slice(path.lastIndexOf("/") + 1);
          if (this.imagesOnly) return [label];
          for (let parent = node.parent; parent; parent = parent.parent) {
            if (parent.name === "Link" || parent.name === "Image") return [label];
          }
          return [
            whole({
              ...el("span", { class: "note-embed" }),
              embed: { kind, path, label },
            }),
          ];
        }
        const attrs: Attrs = { src: noteAssetUrl(path), alt, loading: "lazy", "data-image": path };
        if (target.title !== undefined) attrs.title = target.title;
        return [whole(el("img", attrs))];
      }
      case "Autolink":
      case "URL": {
        const url = node.name === "URL" ? node : node.getChild("URL");
        const value = url ? this.slice(url.from, url.to) : this.slice(node.from, node.to);
        const href = safeHref(value);
        return href
          ? [this.at(el("a", { href }, [value]), url?.from ?? node.from, url?.to ?? node.to)]
          : [this.slice(node.from, node.to)];
      }
      case "FootnoteReference": {
        const label = footnoteLabel(this.slice(node.from, node.to));
        return this.defs.footnotes.has(label)
          ? [whole(el("a", { class: "footnote-ref", href: `#fn-${label}` }, [label]))]
          : [this.slice(node.from, node.to)];
      }
      case "Escape":
        return [this.slice(node.from + 1, node.to)];
      case "Entity":
        return [decodeEntity(this.slice(node.from, node.to))];
      case "HardBreak":
        return [whole(el("br"))];
      case "EmphasisMark":
      case "StrikethroughMark":
      case "HighlightMark":
      case "ColorMark":
      case "HtmlColorMark":
      case "HeaderMark":
      case "QuoteMark":
      case "LinkMark":
      case "CodeMark":
      case "TaskMarker":
      case "FootnoteMark":
        return [];
      default:
        // Inline HTML, comments and anything unknown stay visible as text.
        return [this.slice(node.from, node.to)];
    }
  }

  plain(content: Content[]): string {
    return content
      .map((item) => (typeof item === "string" ? item : this.plain(item.children ?? [])))
      .join("");
  }
}

function push(out: Content[], item: Content) {
  const last = out.length - 1;
  if (typeof item === "string" && typeof out[last] === "string") out[last] += item;
  else out.push(item);
}

export type TaskClick = (offset: number) => void;
type MathRender = typeof import("./math").renderMath;
type FenceFrame = ReturnType<typeof fenceFrames>;

/**
 * Builds DOM nodes from the model, delegating only formula contents to the MathML renderer and,
 * given `frame`, fences a plugin draws to sandboxed frames around their code blocks.
 */
function toDom(
  content: Content[],
  task?: TaskClick,
  math?: MathRender,
  frame?: FenceFrame,
): DocumentFragment {
  const doc = document;
  const fragment = doc.createDocumentFragment();
  for (const item of content) {
    if (typeof item === "string") {
      fragment.append(doc.createTextNode(item));
      continue;
    }
    const node = doc.createElement(item.tag);
    built.set(node, item);
    const attrs = item.attrs ?? {};
    if (attrs.class) node.className = attrs.class;
    if (attrs.id) node.id = attrs.id;
    if (attrs.href) node.setAttribute("href", attrs.href);
    if (attrs["data-note-link"]) {
      node.dataset.noteLink = attrs["data-note-link"];
      // Keep the anchor keyboard-accessible without letting any view navigate to its destination.
      node.addEventListener("click", (event) => event.preventDefault());
      node.addEventListener("auxclick", (event) => event.preventDefault());
      node.draggable = false;
    }
    if (attrs.title !== undefined) node.title = attrs.title;
    if (attrs.type) node.setAttribute("type", attrs.type);
    if (attrs.loading) node.setAttribute("loading", attrs.loading);
    if (attrs.src) node.setAttribute("src", attrs.src);
    if (attrs.alt !== undefined) node.setAttribute("alt", attrs.alt);
    if (attrs["data-image"]) node.setAttribute("data-image", attrs["data-image"]);
    if (attrs["aria-label"]) node.setAttribute("aria-label", attrs["aria-label"]);
    if (attrs.start !== undefined) node.setAttribute("start", String(attrs.start));
    if (item.tag === "details") (node as HTMLDetailsElement).open = !!attrs.open;
    if (item.tag === "input") {
      const input = node as HTMLInputElement;
      const range = sourceRange(item);
      input.type = "checkbox";
      input.checked = !!attrs.checked;
      input.disabled = !task || !range || range.to - range.from !== 3;
      if (!input.disabled && task && range)
        input.addEventListener("click", (event) => {
          // The saved version redraws the checkbox. Until then it still shows the old one.
          event.preventDefault();
          task(range.from);
        });
    }
    const formula = formulas.get(item);
    if ((!formula || !math?.(node, formula)) && item.children)
      node.append(toDom(item.children, task, math, frame));
    if (item.embed) fillEmbed(node, item.embed);
    const fence = frame && fences.get(item);
    fragment.append(fence ? frame(fence.plugin, fence.source, node) : node);
  }
  return fragment;
}

/** Keep open callouts, the focused task and diagram heights when a saved marker redraws the note. */
export function replaceReading(element: HTMLElement, fragment: DocumentFragment) {
  const range = (node: Node) => {
    const item = builtFrom(node);
    return item && sourceRange(item);
  };
  const focus = element.ownerDocument.activeElement;
  const focusedOffset =
    focus?.matches('input[type="checkbox"]') && element.contains(focus)
      ? range(focus)?.from
      : undefined;
  const callouts = new Map(
    Array.from(element.querySelectorAll("details"), (details) => [range(details)?.from, details]),
  );
  for (const next of fragment.querySelectorAll("details")) {
    const previous = callouts.get(range(next)?.from);
    if (
      previous &&
      previous.className === next.className &&
      builtFrom(previous)?.attrs?.open === builtFrom(next)?.attrs?.open
    )
      next.open = previous.open;
  }
  const nextFocus =
    focusedOffset === undefined
      ? undefined
      : Array.from(fragment.querySelectorAll<HTMLInputElement>("input:enabled")).find(
          (input) => range(input)?.from === focusedOffset,
        );
  keepFrameHeights(element, fragment);
  element.replaceChildren(fragment);
  nextFocus?.focus({ preventScroll: true });
}

/**
 * A note that cannot be rendered still shows its text. `fences` draws the code fences a plugin
 * renders (Mermaid) in sandboxed frames; other views keep them as code.
 */
export async function renderNote(
  text: string,
  note: string | null,
  {
    task,
    imagesOnly = false,
    fences = false,
  }: { task?: TaskClick; imagesOnly?: boolean; fences?: boolean } = {},
): Promise<DocumentFragment> {
  try {
    const loads: Promise<unknown>[] = [];
    let math: Promise<typeof import("./math")> | undefined;
    const source = text.replace(/\r\n?/g, "\n");
    noteParser.parse(source).iterate({
      enter(node) {
        if (node.name === "DisplayMath" || node.name === "InlineMath") {
          if (!math) {
            math = import("./math");
            loads.push(math);
          }
          return false;
        }
        if (node.name !== "FencedCode") return;
        const info = node.node.getChild("CodeInfo");
        const language = info && codeLanguage(source.slice(info.from, info.to));
        if (language) loads.push(language.load());
      },
    });
    // A failed chunk must not hide the note, including other successfully loaded grammars.
    await Promise.allSettled(loads);
    const renderer = await math?.catch(() => undefined);
    return toDom(
      noteModel(source, note, imagesOnly),
      task,
      renderer?.renderMath,
      fences ? fenceFrames() : undefined,
    );
  } catch (error) {
    console.error(error);
    return toDom([el("p", { class: "raw" }, [text])]);
  }
}
