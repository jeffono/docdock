// Task field suggestions in the note editor, as Obsidian Tasks offers them: only on task lines, for a
// word that starts a field's name (in English or the interface language) or on Ctrl+Space. The
// field is written in the format chosen in Preferences, or the one the line already uses.
import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { Facet } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { get } from "svelte/store";
import { type Field, fieldLabel, fields, localized, presentFields, valueLabel } from "./labels";
import { taskPreferences } from "./preferences-store";
import { localDay } from "./source";
import { fieldText, matchSuggestions, taskSuggestions } from "./suggestions";
import { parseTasks } from "./tasks";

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

export function taskCompletion(context: CompletionContext): CompletionResult | null {
  const { state, pos } = context;
  if (state.readOnly) return null;
  const line = state.doc.lineAt(pos);
  const task = parseTasks(line.text)[0];
  if (!task) return null;
  // Only after the checkbox, in the task's text.
  if (pos - line.from <= line.text.indexOf("]")) return null;
  const word = context.matchBefore(/[\p{L}\p{N}+:-]*$/u);
  const typed = word?.text ?? "";
  const field = fieldFor(typed);
  if (!field && !context.explicit) return null;
  const today = localDay();
  const format = task.format ?? get(taskPreferences)?.format ?? "emoji";
  const suggestions = matchSuggestions(
    localized(taskSuggestions(today), today),
    field ?? typed,
    presentFields(task),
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
      apply(view: EditorView, _completion, from: number, to: number) {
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

/** Whether `text` is a task line, for commands offered only there. */
export const isTaskLine = (text: string) => parseTasks(text).length > 0;
