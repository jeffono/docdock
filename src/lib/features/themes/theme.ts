// base16 themes (decision 0022): a scheme's sixteen colors mapped onto the identity's color tokens,
// text colors moved until they read, and the result set on the root for one theme or both.
import { contrast, mix, readable } from "../../color";
import type { Scheme } from "../../ipc";
import identitySource from "../../styles/tokens.css?raw";

export type { Scheme };

/** Whether a scheme suits the dark theme: its background is dark. */
export const isDark = (scheme: Scheme) => contrast(scheme.colors[0], "#000000") < 7;

/** The palette names base16's accents recolor, `base08` through `base0F`. */
const accents = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "brown"];

/**
 * The token values a scheme gives one theme, by token name: `--color-*` and the default palette's
 * hues, as `--palette-<name>`. Every color shown as text reaches 4.5:1 on the scheme's background.
 */
export function schemeTokens(scheme: Scheme): Record<string, string> {
  const c = scheme.colors;
  const bg = c[0];
  const text = (index: number) => readable(c[index], bg);
  const accent = text(13);
  const [warning, success] = [text(10), text(11)];
  const tokens: Record<string, string> = {
    "--color-bg": bg,
    "--color-surface": c[1],
    // Field suggestions: the surface, subtly translucent (alpha f5, about 96%).
    "--color-suggestion-bg": `${c[1]}f5`,
    "--color-fg": text(5),
    "--color-muted": text(3),
    "--color-line": c[2],
    "--color-accent": accent,
    "--color-accent-fg": contrast(bg, accent) >= contrast(c[5], accent) ? bg : c[5],
    "--color-selected": c[2],
    "--color-danger": text(8),
    "--color-warning": warning,
    "--color-warning-bg": mix(warning, bg, 0.12),
    "--color-warning-line": mix(warning, bg, 0.4),
    "--color-success": success,
    "--color-success-bg": mix(success, bg, 0.12),
    "--color-success-line": mix(success, bg, 0.4),
    // base16's styling guide: comments 03, tags 08, constants 09, types 0A, strings 0B,
    // functions 0D, keywords 0E.
    "--color-code-comment": text(3),
    "--color-code-keyword": text(14),
    "--color-code-string": text(11),
    "--color-code-constant": text(9),
    "--color-code-function": accent,
    "--color-code-type": warning,
    "--color-code-tag": text(8),
  };
  accents.forEach((name, i) => {
    tokens[`--palette-${name}`] = text(8 + i);
  });
  return tokens;
}

/** Each `--color-*` token's value in the light and the dark theme, from a stylesheet's source. */
export const identityPairs = (source: string) =>
  new Map(
    [...source.matchAll(/^\s*(--color-[\w-]+):\s*light-dark\((.*)\);/gm)].flatMap(
      ([, name, pair]) => {
        // The comma between the two values, outside any parentheses.
        let depth = 0;
        for (let i = 0; i < pair.length; i++) {
          if (pair[i] === "(") depth++;
          else if (pair[i] === ")") depth--;
          else if (pair[i] === "," && depth === 0)
            return [[name, [pair.slice(0, i).trim(), pair.slice(i + 1).trim()]] as const];
        }
        return [];
      },
    ),
  );
/** The identity's, from `tokens.css`. */
const identity = identityPairs(identitySource);

/**
 * The root properties that show `light` in the light theme and `dark` in the dark one; a theme
 * without a scheme keeps the identity's values. `null` removes a property.
 */
export function themeProperties(
  light: Scheme | null,
  dark: Scheme | null,
  pairs = identity,
): Record<string, string | null> {
  const [lightTokens, darkTokens] = [light && schemeTokens(light), dark && schemeTokens(dark)];
  const properties: Record<string, string | null> = {};
  for (const [name, [lightIdentity, darkIdentity]] of pairs) {
    const [l, d] = [lightTokens?.[name], darkTokens?.[name]];
    properties[name] = l || d ? `light-dark(${l ?? lightIdentity}, ${d ?? darkIdentity})` : null;
  }
  for (const name of accents) {
    properties[`--palette-${name}-light`] = lightTokens?.[`--palette-${name}`] ?? null;
    properties[`--palette-${name}-dark`] = darkTokens?.[`--palette-${name}`] ?? null;
  }
  return properties;
}

/** Shows the schemes on `root`, through the CSSOM: the CSP forbids style attributes. */
export function applyThemes(
  light: Scheme | null,
  dark: Scheme | null,
  root = document.documentElement,
) {
  for (const [name, value] of Object.entries(themeProperties(light, dark))) {
    if (value === null) root.style.removeProperty(name);
    else root.style.setProperty(name, value);
  }
}

const keys = Array.from({ length: 16 }, (_, i) => `base0${i.toString(16)}`);

/**
 * A base16 scheme from a YAML file's text, old or new layout (`baseXX` at the top or under
 * `palette:`), or `null` when a color or the name is missing. Reads only `key: value` lines.
 */
export function parseScheme(text: string): Scheme | null {
  const values = new Map<string, string>();
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s*([\w-]+)\s*:\s*(?:"([^"]*)"|'([^']*)'|([^#\s][^#]*?))\s*(?:#.*)?$/.exec(
      line,
    );
    if (match) values.set(match[1].toLowerCase(), (match[2] ?? match[3] ?? match[4]).trim());
  }
  const name = values.get("name") || values.get("scheme");
  const colors = keys.map((key) => {
    const value = values.get(key)?.replace(/^#/, "").toLowerCase();
    return value && /^[0-9a-f]{6}$/.test(value) ? `#${value}` : null;
  });
  if (!name || colors.some((color) => color === null)) return null;
  return { name: name.slice(0, 80), colors: colors as string[] };
}
