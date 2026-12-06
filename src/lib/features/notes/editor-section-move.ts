// Reordering sections in the editor: the rail's drag and Alt+Shift+↑ / ↓ with the caret in a
// heading. Each move is one change, so one undo puts it back. The rules live in `section-move.ts`.
import type { EditorView, KeyBinding } from "@codemirror/view";
import { docSections } from "./editor-folds";
import { moveSection, siblingTarget } from "./section-move";

/** Moves section `index` before section `target` (the end at the count); false if it cannot. */
export function moveSectionTo(view: EditorView, index: number, target: number): boolean {
  // Read-only while a paste waits, whose place a move would shift.
  if (view.state.readOnly) return false;
  const list = docSections(view.state);
  const section = list[index];
  if (!section) return false;
  const change = moveSection(view.state.doc.toString(), list, index, target);
  if (!change) return false;
  // The caret stays where it was in the heading, or goes to its start.
  const head = view.state.selection.main.head;
  const offset = head >= section.from && head <= section.headingTo ? head - section.from : 0;
  view.dispatch({
    changes: { from: change.from, to: change.to, insert: change.insert },
    selection: { anchor: change.heading + offset },
    scrollIntoView: true,
    userEvent: "move.section",
  });
  return true;
}

/** Swaps the section whose heading holds the caret with its previous or next sibling. */
function moveBy(down: boolean) {
  return (view: EditorView) => {
    const head = view.state.selection.main.head;
    const list = docSections(view.state);
    const index = list.findIndex((section) => head >= section.from && head <= section.headingTo);
    if (index < 0) return false;
    const target = siblingTarget(list, index, down);
    // Taken in a heading even without a sibling, or the default would copy the heading line.
    if (target !== null) moveSectionTo(view, index, target);
    return true;
  };
}

/** Before CodeMirror's own Alt+Shift+↑ / ↓, which copy the line outside headings. */
export const sectionMoveKeymap: KeyBinding[] = [
  { key: "Shift-Alt-ArrowUp", run: moveBy(false) },
  { key: "Shift-Alt-ArrowDown", run: moveBy(true) },
];
