import { CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import type { EditorState, TransactionSpec } from "@codemirror/state";
import { expect, test } from "vitest";
import { editorExtensions, editorState } from "../notes/editor";
import { taskCompletion } from "./editor-completion";

const extensions = editorExtensions(
  () => {},
  () => {},
  "Note",
  () => [],
);
const at = (doc: string) => editorState(doc, extensions).update({}).state;
/** Completes where `|` stands in `marked`. */
const complete = (marked: string) => {
  const pos = marked.indexOf("|");
  return taskCompletion(new CompletionContext(at(marked.replace("|", "")), pos, false));
};

test("field names typed as code or frontmatter are not offered fields", () => {
  expect(complete("```\n- [ ] Work du|\n```")).toBeNull();
  expect(complete("- [ ] Work `du|` x")).toBeNull();
  expect(complete("---\n- [ ] Work du|\n---\n")).toBeNull();
  expect(complete("- [ ] Work du|")).not.toBeNull();
});

test("a task nested under a list item is offered fields", () => {
  expect(complete("- Parent\n    - [ ] Child du|")).not.toBeNull();
});

test("a field typed between brackets becomes the whole field, not one inside them", () => {
  const doc = "- [ ] Work [due:: 2026-12-25] [sc]";
  const pos = doc.length - 1;
  const result = complete(`${doc.slice(0, pos)}|]`) as CompletionResult;
  // Only what apply uses of a view: these tests have no DOM.
  const view = {
    state: at(doc) as EditorState,
    dispatch(spec: TransactionSpec) {
      this.state = this.state.update(spec).state;
    },
  };
  const option = result.options[0];
  (option.apply as (...args: unknown[]) => void)(view, option, result.from, pos);
  expect(view.state.doc.toString()).toMatch(
    /^- \[ \] Work \[due:: 2026-12-25\] \[scheduled:: \d{4}-\d{2}-\d{2}\]$/,
  );
});

test("each date is offered once, in calendar order", () => {
  const values = (complete("- [ ] Work sc|") as CompletionResult).options.map(
    ({ detail }) => detail,
  );
  expect(new Set(values).size).toBe(values.length);
  expect([...values].sort()).toEqual(values);
});
