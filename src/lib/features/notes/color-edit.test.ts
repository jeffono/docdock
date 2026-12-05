import { describe, expect, it } from "vitest";
import { type ColorChange, colorEdit } from "./color-edit";
import { noteParser } from "./markdown";

const options = { html: false, hex: (name: string) => ({ red: "#cf222e" })[name] };

/** `doc` after applying `change` to the text between the two `|` markers. */
function apply(marked: string, change: ColorChange, html = false) {
  const from = marked.indexOf("|");
  const to = marked.indexOf("|", from + 1) - 1;
  const doc = marked.replaceAll("|", "");
  const edit = colorEdit(doc, noteParser.parse(doc), from, to, change, { ...options, html });
  if (!edit) return null;
  const out = doc.slice(0, edit.from) + edit.insert + doc.slice(edit.to);
  return { out, selected: out.slice(edit.anchor, edit.head) };
}

describe("colorEdit", () => {
  it("wraps the selection in a span and selects its text", () => {
    expect(apply("a |word| b", { text: "red" })).toEqual({
      out: "a [word]{.red} b",
      selected: "word",
    });
  });

  // Catches a second color nesting a new span instead of joining the one the text already is.
  it("adds a background to the span the selection already is", () => {
    expect(apply("a [|word|]{.red} b", { background: "yellow" })?.out).toBe(
      "a [word]{.red .bg-yellow} b",
    );
  });

  it("unwraps a span that loses its last color", () => {
    expect(apply("a [|word|]{.bg-yellow} b", { text: null, background: null })).toEqual({
      out: "a word b",
      selected: "word",
    });
  });

  it("changes the span holding the cursor", () => {
    expect(apply("[wo||rd]{.red}", { text: "blue" })?.out).toBe("[word]{.blue}");
  });

  // Catches the cursor landing outside an empty span, so typing would not be colored.
  it("inserts an empty span at a cursor outside spans, the cursor inside", () => {
    expect(apply("a ||", { text: "red" }, true)).toEqual({
      out: 'a <span style="color:#cf222e"></span>',
      selected: "",
    });
    const doc = "a ";
    const edit = colorEdit(doc, noteParser.parse(doc), 2, 2, { text: "red" }, options);
    expect(edit).toMatchObject({ insert: "[]{.red}", anchor: 3, head: 3 });
  });

  it("changes nothing when removing a color from plain text", () => {
    expect(apply("a |word| b", { text: null })).toBeNull();
  });

  it("writes Obsidian's HTML form when chosen", () => {
    expect(apply("a |word| b", { text: "red" }, true)).toEqual({
      out: 'a <span style="color:#cf222e">word</span> b',
      selected: "word",
    });
  });

  // Catches "Remove color" leaving the background tag Obsidian nests around a text color.
  it("removes every HTML tag that colors the same text", () => {
    const html = 'a <mark style="background:#ff0"><span style="color:#f00">|word|</span></mark> b';
    expect(apply(html, { text: null, background: null })?.out).toBe("a word b");
  });

  // Catches an HTML span read from Obsidian being rewritten in the other form.
  it("keeps an HTML span in its own form", () => {
    const html = 'a <span style="color:#ff0000">|word|</span> b';
    expect(apply(html, { background: "red" })?.out).toBe(
      'a <mark style="background:#cf222e"><span style="color:#ff0000">word</span></mark> b',
    );
  });
});
