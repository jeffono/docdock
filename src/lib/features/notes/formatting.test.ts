import { EditorState } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { expect, test } from "vitest";
import {
  blockDigit,
  formattingKeymap,
  formattingShortcuts,
  joinLines,
  toggleInline,
} from "./formatting";

const headingKey = {
  code: "Digit1",
  ctrlKey: true,
  altKey: true,
  shiftKey: false,
  metaKey: false,
  isComposing: false,
  getModifierState: () => false,
};

test.each([1, 2, 3, 4, 5, 6])("AltGr+%s stays text rather than a heading", (level) => {
  expect(
    blockDigit({
      ...headingKey,
      code: `Digit${level}`,
      getModifierState: (key) => key === "AltGraph",
    }),
  ).toBeNull();
});

test("block commands have no CodeMirror binding that could match AltGr directly", () => {
  expect(formattingKeymap.some(({ key }) => /^Ctrl-(?:Alt-)?\d$/.test(key ?? ""))).toBe(false);
});

// Catches block commands drifting back to mixed modifiers, or a digit taken twice.
test("every block command takes Ctrl+Alt with its own digit", () => {
  const digits = formattingShortcuts
    .filter(
      ({ level, description }) => level !== undefined || /bullet|number|task/.test(description),
    )
    .map(({ key }) => key);
  expect(digits.sort()).toEqual(Array.from({ length: 10 }, (_, d) => `Ctrl-Alt-${d}`));
});

test.each(["Digit", "Numpad"])("real Ctrl+Alt+%s0…9 reads its digit", (prefix) => {
  const all = Array.from({ length: 10 }, (_, d) => d);
  expect(all.map((n) => blockDigit({ ...headingKey, code: `${prefix}${n}` }))).toEqual(all);
});

test.each(["**", "*", "~~", "`"])(
  "inline %s toggle removes only matching pairs and preserves surrounding user text",
  (marker) => {
    const plain = "before text after";
    const wrapped = `before ${marker}text${marker} after`;
    const apply = (text: string, from: number, to: number) => {
      const edit = toggleInline(text, from, to, marker);
      return EditorState.create({ doc: text }).update({
        changes: edit.changes,
        selection: { anchor: edit.anchor, head: edit.head },
      }).state;
    };
    const added = apply(plain, 7, 11);
    expect(added.doc.toString()).toBe(wrapped);
    expect(added.sliceDoc(added.selection.main.from, added.selection.main.to)).toBe("text");
    expect(apply(wrapped, 7, 11 + marker.length * 2).doc.toString()).toBe(plain);
    expect(apply(wrapped, 7 + marker.length, 11 + marker.length).doc.toString()).toBe(plain);
    const empty = apply(plain, 7, 7);
    expect(empty.doc.toString()).toBe(`before ${marker}${marker}text after`);
    expect(empty.selection.main.head).toBe(7 + marker.length);
    expect(
      apply(
        empty.doc.toString(),
        empty.selection.main.head,
        empty.selection.main.head,
      ).doc.toString(),
    ).toBe(plain);
    const unmatched = `before ${marker}text after`;
    expect(apply(unmatched, 7 + marker.length, 11 + marker.length).doc.toString()).toBe(
      `before ${marker}${marker}text${marker} after`,
    );
    const multiline = "before first\nsecond after";
    expect(apply(multiline, 7, 19).doc.toString()).toBe(
      `before ${marker}first\nsecond${marker} after`,
    );
  },
);

// Catches content loss or leftover Markdown prefixes when joining editor lines.
test.each(["- ", "* ", "+ ", "1. ", "2) ", "- [ ] ", "* [x] ", "[X] ", "> ", ">   "])(
  "join removes the following line's %s prefix and indentation",
  (prefix) => {
    expect(joinLines(`first\n  ${prefix}second\nlast`, 2, 2)).toEqual({
      from: 0,
      to: 14 + prefix.length,
      insert: "first second",
    });
  },
);
test("join spans all selected lines and leaves surrounding lines untouched", () => {
  const text = "before\nfirst\n- second\n> third\nafter";
  const change = joinLines(text, 9, 26);
  expect(EditorState.create({ doc: text }).update({ changes: change }).state.doc.toString()).toBe(
    "before\nfirst second third\nafter",
  );
});
// Catches Ctrl+J joining, and stripping, a line just below a selection of whole lines.
test("join ignores the line where a multi-line selection ends at its start", () => {
  expect(joinLines("first\nsecond\n- third", 0, 13)).toEqual({
    from: 0,
    to: 12,
    insert: "first second",
  });
});
test.each([
  ["\n  next", "next"],
  ["first \n next", "first next"],
  ["first\n next", "first next"],
  ["last", "last"],
])("join spacing preserves existing whitespace in %j", (text, insert) => {
  expect(joinLines(text, 0, 0).insert).toBe(insert);
});

// Catches the cursor staying before a new heading's or list's marker, where typing breaks it.
test.each([
  ["", 0, "## "],
  ["title", 0, "## title"],
])("a heading on %j with the cursor at %i leaves it after the marker", (doc, at, result) => {
  let state = EditorState.create({ doc, selection: { anchor: at } });
  const view = {
    get state() {
      return state;
    },
    dispatch: (spec: Parameters<EditorState["update"]>[0]) => {
      state = state.update(spec).state;
    },
  } as unknown as EditorView;
  formattingShortcuts.find((shortcut) => shortcut.level === 2)?.run?.(view);
  expect(state.doc.toString()).toBe(result);
  expect(state.selection.main.head).toBe(3);
});
