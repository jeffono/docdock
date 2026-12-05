// Color math shared by the palette and the themes: WCAG contrast, and colors moved in lightness
// through OKLCH, keeping their hue. Values are `#rrggbb`.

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
  const rgb = linearOf(color);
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
  return hexOf(inGamut(high, chroma, hue));
}

const channel = (v: number) =>
  Math.round(encoded(Math.min(1, Math.max(0, v))) * 255)
    .toString(16)
    .padStart(2, "0");
const hexOf = (rgb: number[]) => `#${rgb.map(channel).join("")}`;
const linearOf = (color: string) =>
  [1, 3, 5].map((i) => linear(Number.parseInt(color.slice(i, i + 2), 16) / 255));

/**
 * `color` moved in lightness, keeping its OKLCH hue and chroma, until it reaches `minimum` contrast
 * against `background`: darker on a light background, lighter on a dark one. Unchanged when it
 * already reads.
 */
export function readable(color: string, background: string, minimum = 4.5): string {
  if (contrast(color, background) >= minimum) return color;
  const [lightness, a, b] = labOf(linearOf(color));
  const [chroma, hue] = [Math.hypot(a, b), Math.atan2(b, a)];
  // Toward whichever of black and white contrasts more with the background: the only side where
  // the minimum can be reached, or where it comes closest.
  const darker = contrast(background, "#000000") >= contrast(background, "#ffffff");
  // Bisect between the color and black or white for the least move that reads.
  let [near, far] = [lightness, darker ? 0 : 1];
  for (let i = 0; i < 30; i++) {
    const middle = (near + far) / 2;
    if (contrast(hexOf(inGamut(middle, chroma, hue)), background) >= minimum) far = middle;
    else near = middle;
  }
  return hexOf(inGamut(far, chroma, hue));
}

/** `share` (0–1) of `color` over `base`, mixed in linear light. */
export function mix(color: string, base: string, share: number): string {
  const [x, y] = [linearOf(color), linearOf(base)];
  return hexOf(x.map((value, i) => value * share + y[i] * (1 - share)));
}
