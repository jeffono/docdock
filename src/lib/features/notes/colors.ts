// Colored text (decision 0021): `[text]{.name .bg-name}` spans and Obsidian's exact HTML forms.
// Pure syntax rules shared by the parser, the reading view, the editor and the writers; the
// palette's stylesheet lives in `color-sheet.ts`.

import type { PaletteColor } from "../../ipc";

export type { PaletteColor };

const defaultNames = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "brown"];

/** The eight base16 hues, from the `--palette-*` tokens; values are empty without a page. */
export function defaultPalette(): PaletteColor[] {
  const tokens =
    typeof document === "undefined" ? null : getComputedStyle(document.documentElement);
  const token = (name: string) => tokens?.getPropertyValue(name).trim().toLowerCase() ?? "";
  return defaultNames.map((name) => ({
    name,
    light: token(`--palette-${name}-light`),
    dark: token(`--palette-${name}-dark`),
  }));
}

/** A palette name: lowercase letters, digits and hyphens, from a letter, never `bg-` first. */
export const validName = (name: string) =>
  /^[a-z][a-z0-9-]*$/.test(name) && !name.startsWith("bg-");

/** What a span colors: its text, its background, or both; names or `#hex` values. */
export type SpanColors = { text?: string; background?: string };

/** The longest attribute block read, so a scan never runs through a long line. */
const ATTRIBUTES_LIMIT = 200;

/**
 * The colors in a span's `{…}` at the start of `rest`, and its length; `null` unless it holds only
 * color classes, at most one of each kind.
 */
export function spanAttributes(rest: string): { colors: SpanColors; length: number } | null {
  const match = /^\{([^{}\n]*)\}/.exec(rest.slice(0, ATTRIBUTES_LIMIT));
  if (!match) return null;
  const colors: SpanColors = {};
  const classes = match[1].trim().split(/\s+/);
  for (const item of classes) {
    const name = /^\.([a-z][a-z0-9-]*)$/.exec(item)?.[1];
    if (!name) return null;
    const background = name.startsWith("bg-");
    const color = background ? name.slice(3) : name;
    if (!validName(color)) return null;
    const kind = background ? "background" : "text";
    if (colors[kind]) return null;
    colors[kind] = color;
  }
  return { colors, length: match[0].length };
}

const hex = "#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})";
/** Obsidian's color forms, read exactly; the tag's colors and its closing tag. */
const htmlForms = [
  {
    open: new RegExp(`^<span style="color:\\s*(${hex});?">`),
    tag: "span",
    kind: "text" as const,
  },
  {
    open: new RegExp(`^<mark style="background(?:-color)?:\\s*(${hex});?">`),
    tag: "mark",
    kind: "background" as const,
  },
];

/** The longest span of text read between an HTML color tag and its closing tag. */
const HTML_LIMIT = 4000;

/**
 * An Obsidian color tag at the start of `rest`: its colors, the length of the opening tag and where
 * its matching closing tag starts and ends, or `null`.
 */
export function htmlColor(
  rest: string,
): { colors: SpanColors; open: number; close: number; end: number } | null {
  for (const form of htmlForms) {
    const match = form.open.exec(rest);
    if (!match) continue;
    const text = rest.slice(0, HTML_LIMIT);
    const opening = new RegExp(`<${form.tag}[\\s>]`, "g");
    const closing = `</${form.tag}>`;
    let depth = 1;
    let at = match[0].length;
    while (depth > 0) {
      const next = text.indexOf(closing, at);
      if (next < 0) return null;
      opening.lastIndex = at;
      const inner = opening.exec(text);
      if (inner && inner.index < next) {
        depth++;
        at = inner.index + 1;
        continue;
      }
      depth--;
      at = next + closing.length;
      if (depth === 0)
        return {
          colors: { [form.kind]: match[1].toLowerCase() },
          open: match[0].length,
          close: next,
          end: at,
        };
    }
  }
  return null;
}

/** The longest text read for a span's closing bracket. */
const SPAN_LIMIT = 4000;

/**
 * Where the `]` that closes the `[` at the start of `text` is, or -1: brackets nest, a backslash
 * escapes the next character and code spans hide their contents.
 */
export function closingBracket(text: string): number {
  let depth = 0;
  const end = Math.min(text.length, SPAN_LIMIT);
  for (let at = 0; at < end; at++) {
    const char = text[at];
    if (char === "\\") at++;
    else if (char === "`") at = codeEnd(text, at, end);
    else if (char === "[") depth++;
    else if (char === "]") {
      if (--depth === 0) return at;
      // An inner link's destination and title may hold brackets of their own.
      if (text[at + 1] === "(") at = destinationEnd(text, at + 1, end);
    }
  }
  return -1;
}

/** The last backtick of the code span opening at `at`, closed by a run of the same length only. */
function codeEnd(text: string, at: number, end: number): number {
  const length = /^`+/.exec(text.slice(at, end))?.[0].length ?? 1;
  for (let next = at + length; next < end; next++) {
    if (text[next] !== "`") continue;
    const run = /^`+/.exec(text.slice(next, end))?.[0].length ?? 1;
    if (run === length) return next + run - 1;
    next += run - 1;
  }
  // Unclosed: the backticks are plain text.
  return at + length - 1;
}

/** The `)` that closes the link destination whose `(` is at `at`, or `at` when there is none. */
function destinationEnd(text: string, at: number, end: number): number {
  let depth = 0;
  for (let next = at; next < end; next++) {
    const char = text[next];
    if (char === "\\") next++;
    else if (char === "\n") return at;
    else if (char === "(") depth++;
    else if (char === ")" && --depth === 0) return next;
  }
  return at;
}

/** The `{…}` that gives a span `colors`, or "" for none. */
export function attributesFor(colors: SpanColors): string {
  const classes = [
    colors.text && `.${colors.text}`,
    colors.background && `.bg-${colors.background}`,
  ].filter(Boolean);
  return classes.length ? `{${classes.join(" ")}}` : "";
}

/** The WCAG contrast ratio of two colors, as `#rrggbb` or as computed styles give them; 21 when either is unreadable. */
export function contrast(a: string, b: string): number {
  const luminance = (color: string) => {
    const hex = /^#([0-9a-f]{6})$/i.exec(color)?.[1];
    const channels = hex
      ? [0, 2, 4].map((i) => Number.parseInt(hex.slice(i, i + 2), 16))
      : (/(\d+)\D+(\d+)\D+(\d+)/.exec(color)?.slice(1).map(Number) ?? null);
    if (!channels) return null;
    const [r, g, b] = channels.map((value) => {
      const c = value / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [x, y] = [luminance(a), luminance(b)];
  if (x === null || y === null) return 21;
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const encoded = (c: number) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);

/** Linear sRGB to OKLab's lightness, a and b (Björn Ottosson's matrices). */
function labOf([r, g, b]: number[]): [number, number, number] {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function linearRgb(lightness: number, a: number, b: number): number[] {
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

/** CIELAB lightness (L*, 0–100), the "tone" Material Design pairs its themes by. */
const tone = ([r, g, b]: number[]) => {
  const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return y > 216 / 24389 ? 116 * Math.cbrt(y) - 16 : (24389 / 27) * y;
};

/** The sRGB color at an OKLCH lightness, hue and chroma, its chroma reduced until it fits. */
function inGamut(lightness: number, chroma: number, hue: number): number[] {
  const at = (c: number) => linearRgb(lightness, c * Math.cos(hue), c * Math.sin(hue));
  const fits = (rgb: number[]) => rgb.every((v) => v >= -1e-4 && v <= 1 + 1e-4);
  if (fits(at(chroma))) return at(chroma);
  let [low, high] = [0, chroma];
  for (let i = 0; i < 20; i++) {
    const middle = (low + high) / 2;
    if (fits(at(middle))) low = middle;
    else high = middle;
  }
  return at(low);
}

/**
 * A `#rrggbb` text color's counterpart for the other theme: the same OKLCH hue and chroma at the
 * mirrored tone, 120 − L*, as Material Design pairs text roles across themes (tone 40 ↔ 80). The
 * default palette's hand-made pairs sit close to it. The result is `#rrggbb`.
 */
export function counterpart(color: string): string {
  const rgb = [1, 3, 5].map((i) => linear(Number.parseInt(color.slice(i, i + 2), 16) / 255));
  const [, a, b] = labOf(rgb);
  const [chroma, hue] = [Math.hypot(a, b), Math.atan2(b, a)];
  const target = Math.min(98, Math.max(2, 120 - tone(rgb)));
  // Tone rises with OKLCH lightness at a fixed hue and chroma: bisect for it.
  let [low, high] = [0, 1];
  for (let i = 0; i < 30; i++) {
    const middle = (low + high) / 2;
    if (tone(inGamut(middle, chroma, hue)) < target) low = middle;
    else high = middle;
  }
  const channel = (v: number) =>
    Math.round(encoded(Math.min(1, Math.max(0, v))) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${inGamut(high, chroma, hue).map(channel).join("")}`;
}

/** `text` colored in Obsidian's HTML form, background outside text color. */
export function htmlFor(text: string, colors: { text?: string; background?: string }): string {
  let out = text;
  if (colors.text) out = `<span style="color:${colors.text}">${out}</span>`;
  if (colors.background) out = `<mark style="background:${colors.background}">${out}</mark>`;
  return out;
}
