// The stylesheet that colors text (decision 0021): one rule per palette name and per Obsidian hex
// value met, as classes. Built through the CSSOM, since the CSP forbids style attributes, and
// adopted by the document and each editor's shadow root.
import type { PaletteColor, SpanColors } from "./colors";
import { defaultPalette, validName } from "./colors";

/** The alpha, as two hex digits, of a color that tints a background: about 40%. */
const BACKGROUND_ALPHA = "66";

const sheet = typeof CSSStyleSheet === "undefined" ? null : new CSSStyleSheet();
let paletteRules = "";
const hexRules = new Map<string, string>();

const validHex = (value: string) => /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/.test(value);

function rebuild() {
  sheet?.replaceSync(paletteRules + [...hexRules.values()].join(""));
}

/** `null` until a palette is applied: the default one then waits for the page's tokens. */
let current: PaletteColor[] | null = null;
let html = false;
/** The palette that colors text now. */
export const currentPalette = () => current ?? applyPalette();
/** Whether new colors are written as Obsidian's HTML. */
export const writesHtml = () => html;

/** Colors spans from `palette`; names outside it stay uncolored. `html` is for new colors. */
export function applyPalette(palette: PaletteColor[] = defaultPalette(), writeHtml = false) {
  current = palette;
  html = writeHtml;
  paletteRules = palette
    .filter(
      (color) =>
        validName(color.name) &&
        /^#[0-9a-f]{6}$/.test(color.light) &&
        /^#[0-9a-f]{6}$/.test(color.dark),
    )
    .map(({ name, light, dark }) => {
      const text = `light-dark(${light}, ${dark})`;
      // A background takes the other theme's value: the bright one tints a light page, the deep one
      // a dark page, and the text over it keeps its contrast.
      const tint = `light-dark(${dark}${BACKGROUND_ALPHA}, ${light}${BACKGROUND_ALPHA})`;
      return `.note-color-${name}{color:${text}}.note-bg-${name}{background:${tint}}`;
    })
    .join("");
  rebuild();
  return palette;
}

/** The class for an Obsidian `#hex`, its rule added once. */
function hexClass(value: string, kind: "text" | "background") {
  const key = `${kind === "text" ? "note-hex-color" : "note-hex-bg"}-${value.slice(1)}`;
  if (!hexRules.has(key)) {
    hexRules.set(key, `.${key}{${kind === "text" ? "color" : "background"}:${value}}`);
    rebuild();
  }
  return key;
}

/** The classes that give a span its colors: palette names, or Obsidian's hex values. */
export function colorClass(colors: SpanColors): string {
  if (current === null) applyPalette();
  const one = (value: string | undefined, kind: "text" | "background") => {
    if (!value) return "";
    const lower = value.toLowerCase();
    if (validHex(lower)) return hexClass(lower, kind);
    if (!validName(value)) return "";
    return kind === "text" ? `note-color-${value}` : `note-bg-${value}`;
  };
  return [one(colors.text, "text"), one(colors.background, "background")].filter(Boolean).join(" ");
}

/** Lets `root` show colored text: the document once, each editor's shadow root. */
export function adoptColors(root: Document | ShadowRoot) {
  if (sheet && !root.adoptedStyleSheets.includes(sheet))
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet];
}

if (typeof document !== "undefined") adoptColors(document);
