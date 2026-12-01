import { describe, expect, it } from "vitest";
import type { Spaces } from "../../ipc";
import { primaryChange, spaceAtKey } from "./spaces";

const spaces = (count: number, active = "s1", primary = "s1"): Spaces => ({
  spaces: Array.from({ length: count }, (_, i) => ({
    id: `s${i + 1}`,
    name: `Space ${i + 1}`,
    folder: `C:/Spaces/${i + 1}`,
    vaultFile: null,
  })),
  active,
  primary,
});
const key = (code: string, modifiers: { ctrlKey?: boolean; shiftKey?: boolean } = {}) => ({
  code,
  altKey: true,
  ctrlKey: false,
  shiftKey: false,
  metaKey: false,
  ...modifiers,
});

describe("spaceAtKey", () => {
  it("switches to the space at the digit's position by the physical key", () => {
    expect(spaceAtKey(key("Digit2"), spaces(3))).toBe("s2");
  });

  it("ignores a position with no space, the active space and a single space", () => {
    expect(spaceAtKey(key("Digit4"), spaces(3))).toBeNull();
    expect(spaceAtKey(key("Digit1"), spaces(3))).toBeNull();
    expect(spaceAtKey(key("Digit1"), spaces(1, "s2"))).toBeNull();
  });

  it("leaves Alt with other modifiers alone", () => {
    expect(spaceAtKey(key("Digit2", { ctrlKey: true }), spaces(3))).toBeNull();
    expect(spaceAtKey(key("Digit2", { shiftKey: true }), spaces(3))).toBeNull();
  });
});

describe("primaryChange", () => {
  const has =
    (...ids: string[]) =>
    async (id: string) =>
      ids.includes(id);
  const unreadable = (id: string) => async (asked: string) => (asked === id ? null : false);

  it("asks when only the current primary has a Scratchpad file", async () => {
    expect(await primaryChange(spaces(2), "s2", has("s1"))).toEqual({
      kind: "ask",
      unavailable: [],
    });
  });

  it("asks when only the target has a Scratchpad file", async () => {
    expect(await primaryChange(spaces(2), "s2", has("s2"))).toEqual({
      kind: "ask",
      unavailable: [],
    });
  });

  it("asks, naming it, when the current primary cannot be read", async () => {
    expect(await primaryChange(spaces(2), "s2", unreadable("s1"))).toEqual({
      kind: "ask",
      unavailable: ["s1"],
    });
  });

  it("changes without asking when neither has one", async () => {
    expect(await primaryChange(spaces(2), "s2", has())).toEqual({ kind: "change" });
  });

  it("does nothing for the primary space itself", async () => {
    expect(await primaryChange(spaces(2), "s1", has("s1"))).toEqual({ kind: "none" });
  });
});
