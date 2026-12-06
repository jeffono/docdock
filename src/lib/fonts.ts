// Font stacks: the tweak window's font picker and the note font choices in Preferences, which
// note text then uses (`applyNoteText`).
import { applyPalette } from "./features/notes/color-sheet";
import { applyThemes } from "./features/themes/theme";
import type { NoteTextStyle, TextSize } from "./ipc";

/** Offered first, before the installed families. */
export const curatedFonts = [
  '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
  '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif',
  '"Segoe UI", system-ui, sans-serif',
  "Arial, sans-serif",
  "Verdana, sans-serif",
  "Georgia, serif",
  '"Cascadia Mono", Consolas, monospace',
  "Consolas, monospace",
];

/** A CSS stack for an installed `family`, quoted and escaped, with a matching fallback. */
export function fontStack(family: string, mono: boolean) {
  const quoted = Array.from(family, (char) => {
    const code = char.charCodeAt(0);
    return code < 32 || code === 127 || char === '"' || code === 92
      ? `\\${code.toString(16)} `
      : char;
  }).join("");
  return `"${quoted}", ${mono ? '"Cascadia Mono", Consolas, monospace' : '"Segoe UI", system-ui, sans-serif'}`;
}
/** Filtering keeps installed names and curated stacks in their original order. */
export function filterFonts(choices: string[], query: string) {
  return choices.filter((stack) =>
    stack.split(",")[0].toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()),
  );
}

/** A stack's first family, unquoted: the name the settings keep. */
export const familyOf = (stack: string) => stack.split(",")[0].trim().replaceAll('"', "");

/** The stack for a family by name: a curated one keeps its own fallbacks. */
export function stackFor(family: string, mono: boolean) {
  return curatedFonts.find((stack) => familyOf(stack) === family) ?? fontStack(family, mono);
}

/** The text sizes in order, smallest first. */
export const textSizes = ["small", "default", "large", "larger"] as const satisfies TextSize[];

/** The size one step larger (`up`) or smaller, staying at either end. */
export function stepTextSize(size: TextSize, up: boolean): TextSize {
  const at = textSizes.indexOf(size);
  return textSizes[Math.min(textSizes.length - 1, Math.max(0, at + (up ? 1 : -1)))];
}

/** Body text size over the identity's 13 px: 12, 13, 15 and 17 px. */
export const textZoom: Record<TextSize, number> = {
  small: 12 / 13,
  default: 1,
  large: 15 / 13,
  larger: 17 / 13,
};

/**
 * Note text's font and size as the root's `--note-*` properties, which the `.note-text` scope
 * applies; the identity's where none is chosen.
 */
export function applyNoteText(text: NoteTextStyle, root = document.documentElement) {
  // Through the CSSOM: the CSP forbids style attributes.
  const set = (name: string, value: string | null) =>
    value === null ? root.style.removeProperty(name) : root.style.setProperty(name, value);
  set("--note-font-sans", text.font && stackFor(text.font, false));
  set("--note-font-mono", text.mono && stackFor(text.mono, true));
  set("--note-zoom", text.size === "default" ? null : String(textZoom[text.size] ?? 1));
  // The themes first: the default palette reads its hues from the tokens they set.
  applyThemes(text.lightScheme ?? null, text.darkScheme ?? null, root);
  applyPalette(text.palette ?? undefined, text.htmlColors);
}
