import { describe, expect, it } from "vitest";
import { clearsSearch, clearsSearchOutsideField } from "./search-clear";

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

describe("search clearing outside the field", () => {
  const shortcut = { ...key, key: "Backspace", ctrlKey: true };
  const context = { browser: false, overlayOpen: false, editable: false };

  it("clears and returns to search from noneditable tab controls", () => {
    expect(clearsSearchOutsideField(shortcut, context)).toBe(true);
  });
  it("preserves word deletion in editable elements and shadow-root editors", () => {
    expect(clearsSearchOutsideField(shortcut, { ...context, editable: true })).toBe(false);
  });
  it("leaves keys to open dialogs and menus", () => {
    expect(clearsSearchOutsideField(shortcut, { ...context, overlayOpen: true })).toBe(false);
  });
  it("does not clear the browser address from outside its field", () => {
    expect(clearsSearchOutsideField(shortcut, { ...context, browser: true })).toBe(false);
  });
  it("does not extend Escape or other modified shortcuts beyond the field", () => {
    expect(clearsSearchOutsideField(key, context)).toBe(false);
    for (const modifier of ["altKey", "shiftKey", "metaKey", "isComposing"] as const) {
      expect(clearsSearchOutsideField({ ...shortcut, [modifier]: true }, context)).toBe(false);
    }
  });
});
