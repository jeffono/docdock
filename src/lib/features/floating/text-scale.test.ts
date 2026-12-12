import { describe, expect, it } from "vitest";
import { stepTextSize } from "../../fonts";
import { zoomKey } from "./text-scale";

const key = (key: string, extra: Partial<KeyboardEvent> = {}) =>
  ({
    ctrlKey: true,
    altKey: false,
    metaKey: false,
    isComposing: false,
    key,
    code: "",
    ...extra,
  }) as KeyboardEvent;

describe("zoomKey", () => {
  it("takes + with Shift, as layouts such as ABNT2 type it", () => {
    expect(zoomKey(key("+", { shiftKey: true }))).toBe("in");
  });

  it("leaves AltGr alone, which types = and 0 on some layouts", () => {
    expect(zoomKey(key("=", { altKey: true }))).toBeUndefined();
    expect(zoomKey(key("0", { altKey: true }))).toBeUndefined();
  });

  it("resets with Ctrl+0", () => {
    expect(zoomKey(key("0"))).toBe("reset");
  });

  it("leaves Ctrl+Insert alone from the keypad without NumLock", () => {
    expect(zoomKey(key("Insert", { code: "Numpad0" }))).toBeUndefined();
  });
});

describe("stepTextSize", () => {
  it("stays at either end", () => {
    expect(stepTextSize("larger", true)).toBe("larger");
    expect(stepTextSize("small", false)).toBe("small");
  });
});
