import { describe, expect, it } from "vitest";
import { contrast, counterpart, readable } from "./color";

describe("counterpart", () => {
  const hue = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
    return Math.atan2(Math.sqrt(3) * (g - b), 2 * r - g - b);
  };

  // Catches the derived color going the wrong way, or drifting to another hue.
  it("turns a dark text color light and a light one dark, keeping its hue", () => {
    const light = counterpart("#0969da");
    expect(light).toMatch(/^#[0-9a-f]{6}$/);
    expect(Number.parseInt(light.slice(1, 3), 16)).toBeGreaterThan(0x60);
    expect(Math.abs(hue(light) - hue("#0969da"))).toBeLessThan(0.15);
    expect(Number.parseInt(counterpart("#79c0ff").slice(5, 7), 16)).toBeLessThan(0xd0);
  });

  // Catches out-of-gamut channels producing invalid hex values.
  it("gives a valid color for the extremes", () => {
    for (const color of ["#000000", "#ffffff", "#ff0000", "#00ff00"])
      expect(counterpart(color)).toMatch(/^#[0-9a-f]{6}$/);
  });
});

describe("readable", () => {
  // Catches a hard-to-read scheme color reaching the page as text.
  it("moves a color until it reads on the background, in the right direction", () => {
    const light = readable("#fabd2f", "#fbf1c7");
    expect(contrast(light, "#fbf1c7")).toBeGreaterThanOrEqual(4.5);
    const dark = readable("#504945", "#1d2021");
    expect(contrast(dark, "#1d2021")).toBeGreaterThanOrEqual(4.5);
    expect(Number.parseInt(dark.slice(1, 3), 16)).toBeGreaterThan(0x50);
  });

  // Catches a mid-gray background sending text toward white, which cannot reach 4.5:1 there.
  it("moves toward the side that can read on a mid-tone background", () => {
    expect(contrast(readable("#808080", "#808080"), "#808080")).toBeGreaterThanOrEqual(4.5);
  });

  it("leaves a color that already reads", () => {
    expect(readable("#1b1e23", "#f7f8fa")).toBe("#1b1e23");
  });
});
