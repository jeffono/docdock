import { codeFolding, foldEffect, foldedRanges } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { realign } from "./editor-folds";

const ranges = (state: EditorState) => {
  const out: [number, number][] = [];
  foldedRanges(state).between(0, state.doc.length, (from, to) => {
    out.push([from, to]);
  });
  return out;
};

describe("realign", () => {
  it("puts a fold back on its heading after a line break typed at the heading's end", () => {
    const doc = "# Heading\nbody\n# Next\nmore";
    let state = EditorState.create({ doc, extensions: codeFolding() });
    state = state.update({ effects: foldEffect.of({ from: 9, to: 14 }) }).state;
    // CodeMirror maps the fold's start past the inserted line break, away from the heading.
    state = state.update({ changes: { from: 9, insert: "\n" } }).state;
    expect(ranges(state)).toEqual([[10, 15]]);
    state = state.update({ effects: realign(state) }).state;
    expect(ranges(state)).toEqual([[9, 15]]);
  });

  it("leaves the section open when the caret is inside it, as after Enter at the heading's end", () => {
    const doc = "# Heading\nbody\n# Next\nmore";
    let state = EditorState.create({ doc, extensions: codeFolding() });
    state = state.update({ effects: foldEffect.of({ from: 9, to: 14 }) }).state;
    state = state.update({ changes: { from: 9, insert: "\n" }, selection: { anchor: 10 } }).state;
    state = state.update({ effects: realign(state) }).state;
    expect(ranges(state)).toEqual([]);
  });
});
