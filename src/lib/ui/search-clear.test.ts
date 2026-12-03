import { describe, expect, it } from "vitest";
import { clearsSearch } from "./search-clear";

const key = {
  key: "Escape",
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  isComposing: false,
};

describe("search clearing", () => {
  it("keeps Escape for the next action unless opted in with nonempty text", () => {
    expect(clearsSearch(key, "query", null)).toBe(false);
    expect(clearsSearch(key, "query", false)).toBe(false);
    expect(clearsSearch(key, "query", true)).toBe(true);
    expect(clearsSearch(key, "", true)).toBe(false);
  });
  it("clears the entire field with Ctrl+Backspace regardless of the Escape preference", () => {
    expect(clearsSearch({ ...key, key: "Backspace", ctrlKey: true }, "two words", false)).toBe(
      true,
    );
    expect(clearsSearch({ ...key, key: "Backspace" }, "two words", true)).toBe(false);
  });
  it("leaves composition and modified shortcuts to their owners", () => {
    expect(clearsSearch({ ...key, isComposing: true }, "query", true)).toBe(false);
    for (const modifier of ["altKey", "shiftKey", "metaKey"] as const) {
      expect(clearsSearch({ ...key, [modifier]: true }, "query", true)).toBe(false);
    }
  });
});
