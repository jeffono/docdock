import { describe, expect, it } from "vitest";
import { identityPairs, parseScheme, themeProperties } from "./theme";

const colors = Array.from({ length: 16 }, (_, i) => `#${i.toString(16).repeat(6)}`);
const yaml = (lines: string[]) => lines.join("\n");

describe("parseScheme", () => {
  it("reads the current layout, with the palette nested and comments", () => {
    const text = yaml([
      'system: "base16"',
      'name: "Test, dark"',
      "variant: dark",
      "palette:",
      ...colors.map((color, i) => `  base0${i.toString(16).toUpperCase()}: "${color}" # role`),
    ]);
    expect(parseScheme(text)).toEqual({ name: "Test, dark", colors });
  });

  it("reads the older layout, values without #", () => {
    const text = yaml([
      'scheme: "Old"',
      ...colors.map((color, i) => `base0${i.toString(16)}: "${color.slice(1)}"`),
    ]);
    expect(parseScheme(text)?.name).toBe("Old");
  });

  // Catches an imported file carrying CSS into the root's properties.
  it("refuses a file with a color that is not a hex value", () => {
    const text = yaml([
      "name: Bad",
      ...colors.map((color, i) => `base0${i.toString(16)}: "${i === 3 ? "red;}" : color}"`),
    ]);
    expect(parseScheme(text)).toBeNull();
  });
});

describe("themeProperties", () => {
  // Catches the theme without a scheme losing the identity's colors.
  it("keeps the identity's value for the theme without a scheme", () => {
    // Vitest serves stylesheets empty: a stand-in for the identity's tokens.
    const pairs = identityPairs("  --color-bg: light-dark(#f7f8fa, rgb(0 0 0 / 0.5));");
    const properties = themeProperties(null, { name: "Dark", colors }, pairs);
    expect(properties["--color-bg"]).toBe("light-dark(#f7f8fa, #000000)");
    expect(properties["--palette-red-light"]).toBeNull();
  });

  it("removes every property without schemes", () => {
    expect(Object.values(themeProperties(null, null)).every((value) => value === null)).toBe(true);
  });
});
