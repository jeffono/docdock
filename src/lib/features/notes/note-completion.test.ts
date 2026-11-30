import { CompletionContext } from "@codemirror/autocomplete";
import { expect, test } from "vitest";
import { editorExtensions, editorState } from "./editor";
import { notePath } from "./links";
import { notePath as editorPath } from "./live-formatting";
import { noteCompletion } from "./note-completion";
import { noteModel } from "./render";

test.each([
  ["next.MD", "a/b/next.MD"],
  ["../../next.md", "next.md"],
  ["../Caf%C3%A9%20%23%25.md#section", "a/Café #%.md"],
  ["./nested/note%2Emd", "a/b/nested/note.md"],
])("resolves %s from a nested note", (href, path) => {
  expect(notePath(href, "a/b/source.md")).toBe(path);
});

test.each([
  "../../../outside.md",
  "%2e%2e/%2e%2e/%2e%2e/outside.md",
  "/root.md",
  "//host/note.md",
  "https://host/note.md",
  "C%3A/note.md",
  "folder%5Cnote.md",
  "folder%2Fnote.md",
  "note%00.md",
  "bad%FF.md",
  "note.md?query",
  "#note.md",
  "note.md/",
  "note.md/.",
  "file.txt",
])("rejects %s as a note destination", (href) => {
  expect(notePath(href, "a/b/source.md")).toBeNull();
});

test("completion replaces both pairs of brackets with a Markdown link that round-trips", () => {
  const source = "work/2026/source.md";
  const target = "Work/Plans/Café [draft] #20%.MD";
  const title = "Café [draft] *2*";
  const state = editorState("See [[cafe]] here", [
    ...editorExtensions(
      () => {},
      () => {},
      "Note",
    ),
    editorPath.of(source),
  ]);
  const pos = "See [[cafe".length;
  const result = noteCompletion(() => [{ path: target, title }])(
    new CompletionContext(state, pos, false),
  );
  expect(result?.options[0].label).toBe(title);
  expect(result?.from).toBe(4);
  expect(result?.to).toBe(pos + 2);
  const insert = result?.options[0].apply;
  const href = "../Plans/Caf%C3%A9%20%5Bdraft%5D%20%2320%25.MD";
  expect(insert).toBe(`[Café \\[draft\\] \\*2\\*](${href})`);
  expect(notePath(href, source)?.toLowerCase()).toBe(target.toLowerCase());
  expect(noteModel(String(insert), source)).toEqual([
    {
      tag: "p",
      attrs: {},
      children: [{ tag: "a", attrs: { href: "#", "data-note-link": href }, children: [title] }],
    },
  ]);
});
