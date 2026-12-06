import { markdown } from "@codemirror/lang-markdown";
import { EditorState } from "@codemirror/state";
import { expect, it } from "vitest";
import { editorLinkAt } from "./editor-links";
import { notePath } from "./live-formatting";
import { markdownExtensions } from "./markdown";

function link(text: string, cursor: string, note: string | null = null) {
  const state = EditorState.create({
    doc: text,
    extensions: [markdown({ extensions: markdownExtensions }), notePath.of(note)],
  });
  return editorLinkAt(state, text.indexOf(cursor), 1);
}

function at(text: string, cursor: string, note: string | null = null) {
  const found = link(text, cursor, note);
  return found && "url" in found ? found.url.href : null;
}

it("finds an inline link inside a formatted label", () => {
  expect(at("[**label**](https://example.com)", "label")).toBe("https://example.com/");
});

it("resolves a reference link using its definition", () => {
  expect(at("[label][ref]\n\n[ref]: https://example.com", "label")).toBe("https://example.com/");
});

it("recognizes an autolink", () => {
  expect(at("<https://example.com>", "example")).toBe("https://example.com/");
});

it("recognizes a bare URL", () => {
  expect(at("See https://example.com.", "example")).toBe("https://example.com/");
});

it.each([
  "[label](../other.md)",
  "[label](file:///C:/notes/private.md)",
  "[label](javascript:alert%281%29)",
  "![label](https://example.com/image.png)",
  "`[label](https://example.com)`",
])("does not activate %s", (text) => expect(link(text, "label")).toBeNull());

it("finds a note link in an editor that names its note", () => {
  expect(link("[label](../other%20note.md)", "label", "folder/note.md")).toEqual({
    note: "../other%20note.md",
  });
});

it.each(["[label](../../outside.md)", "[label](file:///C:/notes/other.md)", "[label](other.txt)"])(
  "does not follow %s as a note link",
  (text) => expect(link(text, "label", "folder/note.md")).toBeNull(),
);
