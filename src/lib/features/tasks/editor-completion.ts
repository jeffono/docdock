// Task field suggestions in the note editor, as Obsidian Tasks offers them: only on task lines, for a
// word that starts a field's name (in English or the interface language) or on Ctrl+Space. The
// field is written in the format chosen in Preferences, or the one the line already uses.
import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { ensureSyntaxTree } from "@codemirror/language";
import { type EditorState, Facet } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { get } from "svelte/store";
import { type Field, fieldLabel, fields, localized, presentFields, valueLabel } from "./labels";
import { taskPreferences } from "./preferences-store";
import { localDay } from "./source";
import { fieldText, matchSuggestions, offered, taskSuggestions } from "./suggestions";
import { parseTasks, type Task } from "./tasks";

const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** The field whose name, English or translated, the typed word starts. */
function fieldFor(word: string): Field | null {
  const typed = fold(word);
  if (typed.length < 2) return null;
  return (
    fields.find((field) => field.startsWith(typed) || fold(fieldLabel(field)).startsWith(typed)) ??
    (typed.length >= 3 && "every".startsWith(typed) ? "repeat" : null)
  );
}

const code = new Set(["FencedCode", "CodeBlock", "InlineCode"]);

/**
 * The task on `pos`'s line, read in the whole note so nested lists, fences and frontmatter count as
 * the Tasks tab reads them; null when `pos` is in code.
 */
export function taskAt(state: EditorState, pos: number): Task | null {
  const line = state.doc.lineAt(pos);
  if (!/\[.\]/.test(line.text)) return null;
  const task = parseTasks(state.doc.toString()).find(({ line: n }) => n === line.number - 1);
  if (!task) return null;
  const tree = ensureSyntaxTree(state, pos);
  for (let node = tree?.resolveInner(pos, -1) ?? null; node; node = node.parent)
    if (code.has(node.name)) return null;
  return task;
}

export function taskCompletion(context: CompletionContext): CompletionResult | null {
  const { state, pos } = context;
  if (state.readOnly) return null;
  const line = state.doc.lineAt(pos);
  // Only after the checkbox, in the task's text.
  if (pos - line.from <= line.text.indexOf("]")) return null;
  const word = context.matchBefore(/[\p{L}\p{N}+:-]*$/u);
  const typed = word?.text ?? "";
  const field = fieldFor(typed);
  if (!field && !context.explicit) return null;
  const task = taskAt(state, pos);
  if (!task) return null;
  const today = localDay();
  const format = task.format ?? get(taskPreferences)?.format ?? "emoji";
  const suggestions = offered(
    matchSuggestions(localized(taskSuggestions(today), today), field ?? typed, presentFields(task)),
  );
  if (!suggestions.length) return null;
  return {
    from: word?.from ?? pos,
    filter: false,
    options: suggestions.map((suggestion, index) => ({
      label: `${fieldLabel(suggestion.field)} · ${valueLabel(suggestion, today)}`,
      detail: fieldText(suggestion, format),
      type: "command",
      boost: -index,
      apply(view: EditorView, _completion, start: number, end: number) {
        // A word typed inside brackets, often closed by the editor, becomes the whole field.
        const open = /[[(][\t ]*$/.exec(view.state.sliceDoc(line.from, start));
        const close = open && /^[\t ]*[\])]/.exec(view.state.sliceDoc(end, line.to));
        const paired = close && "[(".indexOf(open[0][0]) === "])".indexOf(close[0].trim());
        const from = paired ? start - open[0].length : start;
        const to = paired ? end + close[0].length : end;
        const before = from > line.from && !/\s/.test(view.state.sliceDoc(from - 1, from));
        const after = /^\S/.test(view.state.sliceDoc(to, to + 1));
        const insert = `${before ? " " : ""}${fieldText(suggestion, format)}${after ? " " : ""}`;
        view.dispatch({
          changes: { from, to, insert },
          selection: { anchor: from + insert.length },
          userEvent: "input.complete",
        });
      },
    })),
  };
}

/** Opens the task dialog for the cursor's line; only editors that host one provide it. */
export const taskDetails = Facet.define<
  (view: EditorView) => void,
  ((view: EditorView) => void) | null
>({ combine: (values) => values[0] ?? null });
