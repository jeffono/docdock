import { describe, expect, it } from "vitest";
import { focusOn, hidden, openTo, reveal, toggle } from "./folds";
import { sections } from "./sections";

const note = ["# A", "a", "## A1", "a1", "## A2", "a2", "# B", "b", "## B1", "b1"].join("\n");
const list = sections(note);
const key = (title: string) => list.find((s) => s.title === title)?.key ?? "";
const at = (text: string) => note.indexOf(text);

describe("toggle", () => {
  it("folds an open section and opens a folded one", () => {
    const folded = toggle(list, new Set(), key("A1"));
    expect([...folded]).toEqual([key("A1")]);
    expect(toggle(list, folded, key("A1")).size).toBe(0);
  });

  it("with Alt, folds the other sections at its level and opens it", () => {
    const folded = toggle(list, new Set([key("A1")]), key("A1"), { alt: true });
    expect([...folded].sort()).toEqual([key("A2"), key("B1")].sort());
  });

  it("with Alt on the only open section at its level, opens the others again", () => {
    const folded = new Set([key("A2"), key("B1"), key("A")]);
    expect([...toggle(list, folded, key("A1"), { alt: true })]).toEqual([key("A")]);
  });

  it("as an accordion, folds only the siblings of the section it opens", () => {
    const folded = toggle(list, new Set([key("A1")]), key("A1"), { accordion: true });
    expect([...folded]).toEqual([key("A2")]);
  });
});

describe("hidden and reveal", () => {
  it("hides a folded section's body, including nested sections, but not its heading", () => {
    const folded = new Set([key("A")]);
    expect(hidden(list, folded, at("# A"))).toBe(false);
    expect(hidden(list, folded, at("a1"))).toBe(true);
    expect(hidden(list, folded, at("# B"))).toBe(false);
  });

  it("opens every fold hiding an offset and keeps the same set when none does", () => {
    const folded = new Set([key("A"), key("A1"), key("B")]);
    expect([...reveal(list, folded, at("a1"))]).toEqual([key("B")]);
    expect(reveal(list, folded, at("# B"))).toBe(folded);
  });

  it("jumping to a section opens it and the sections around it", () => {
    const folded = new Set([key("A"), key("A2"), key("B")]);
    expect([...openTo(list, folded, key("A2"))]).toEqual([key("B")]);
  });
});

describe("focusOn", () => {
  it("folds every other section, keeping the section's parents and its own sections open", () => {
    expect([...focusOn(list, key("A"))].sort()).toEqual([key("B")]);
    expect([...focusOn(list, key("A2"))].sort()).toEqual([key("A1"), key("B")].sort());
  });

  it("folds nothing for a section that is gone", () => {
    expect(focusOn(list, "missing").size).toBe(0);
  });
});
