// The color picker (decision 0021): text and background swatches from the palette and "Remove
// color", opened from the formatting bar or "/color". It applies to the selection, the span the
// cursor is in, or starts an empty span at the cursor; each choice is one undoable edit.
import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { Prec, StateEffect, StateField } from "@codemirror/state";
import { EditorView, showTooltip, type Tooltip } from "@codemirror/view";
import { t } from "../../i18n";
import { type ColorChange, colorEdit } from "./color-edit";
import { colorClass, currentPalette, writesHtml } from "./color-sheet";
import type { EditorCommand } from "./command";

const openPicker = StateEffect.define<number | null>();
const keyHandlers = new WeakMap<EditorView, (event: KeyboardEvent) => boolean>();

/** Applies `change` where the picker opened, as one undoable edit. */
function apply(view: EditorView, change: ColorChange) {
  const { state } = view;
  const { from, to } = state.selection.main;
  const tree = ensureSyntaxTree(state, state.doc.length, 200) ?? syntaxTree(state);
  const edit = colorEdit(state.doc.toString(), tree, from, to, change, {
    html: writesHtml(),
    hex: (name) => currentPalette().find((color) => color.name === name)?.light,
  });
  view.dispatch({
    effects: openPicker.of(null),
    ...(edit && {
      changes: { from: edit.from, to: edit.to, insert: edit.insert },
      selection: { anchor: edit.anchor, head: edit.head },
      userEvent: "input.color",
      scrollIntoView: true,
    }),
  });
  view.focus();
}

let pickers = 0;
function createPicker(view: EditorView) {
  pickers++;
  const dom = document.createElement("div");
  dom.className = "color-picker";
  dom.setAttribute("role", "menu");
  dom.setAttribute("aria-label", t("color.menu"));
  // Keep editor focus and selection while using pointer controls.
  dom.addEventListener("mousedown", (event) => event.preventDefault());
  const items: HTMLButtonElement[] = [];
  const item = (label: string, change: ColorChange, swatch?: string) => {
    const button = document.createElement("button");
    button.type = "button";
    button.tabIndex = -1;
    button.id = `color-picker-${pickers}-${items.length}`;
    button.setAttribute("role", "menuitem");
    button.setAttribute("aria-label", label);
    button.title = label;
    if (swatch !== undefined) {
      button.className = `swatch ${swatch}`;
      button.textContent = "A";
    } else button.textContent = label;
    button.onclick = () => apply(view, change);
    items.push(button);
    return button;
  };
  const row = (heading: string, kind: "text" | "background") => {
    const title = document.createElement("div");
    title.className = "color-heading";
    title.textContent = heading;
    const swatches = document.createElement("div");
    swatches.className = "swatches";
    for (const color of currentPalette()) {
      const label = t(kind === "text" ? "color.text" : "color.background", { name: color.name });
      swatches.append(item(label, { [kind]: color.name }, colorClass({ [kind]: color.name })));
    }
    dom.append(title, swatches);
  };
  row(t("color.textHeading"), "text");
  row(t("color.backgroundHeading"), "background");
  const remove = item(t("color.remove"), { text: null, background: null });
  remove.className = "remove";
  dom.append(remove);

  let active = 0;
  const activate = (index: number) => {
    items[active]?.removeAttribute("data-active");
    active = (index + items.length) % items.length;
    items[active].setAttribute("data-active", "");
    view.contentDOM.setAttribute("aria-activedescendant", items[active].id);
  };
  // Rows of text and background swatches, then "Remove color".
  const perRow = currentPalette().length;
  const vertical = (down: boolean) => {
    if (active >= 2 * perRow) return down ? 0 : perRow;
    if (down) return active < perRow ? active + perRow : 2 * perRow;
    return active < perRow ? 2 * perRow : active - perRow;
  };
  keyHandlers.set(view, (event) => {
    const step: Record<string, number> = {
      ArrowRight: active + 1,
      ArrowLeft: active - 1,
      ArrowDown: vertical(true),
      ArrowUp: vertical(false),
    };
    if (event.key in step) activate(step[event.key]);
    else if (event.key === "Enter" || event.key === " ") items[active].click();
    else if (event.key === "Escape") view.dispatch({ effects: openPicker.of(null) });
    else return false;
    event.preventDefault();
    event.stopPropagation();
    return true;
  });
  activate(0);
  return {
    dom,
    destroy() {
      keyHandlers.delete(view);
      view.contentDOM.removeAttribute("aria-activedescendant");
    },
  };
}

const pickerField = StateField.define<Tooltip | null>({
  create: () => null,
  update(value, transaction) {
    for (const effect of transaction.effects)
      if (effect.is(openPicker))
        return effect.value === null
          ? null
          : { pos: effect.value, above: false, create: createPicker };
    // Any edit or move elsewhere closes it.
    return value && (transaction.docChanged || transaction.selection) ? null : value;
  },
  provide: (field) => showTooltip.from(field),
});

/** Opens the picker below the selection, or at the cursor. */
export const openColorPicker: EditorCommand = (view, edit = view) => {
  if (edit.state.readOnly) return false;
  edit.dispatch({ effects: openPicker.of(edit.state.selection.main.from) });
  return true;
};

export function colorPicker() {
  return [
    pickerField,
    // The open picker handles keys before completion, find, or leaving the editor.
    Prec.highest(
      EditorView.domEventHandlers({
        keydown: (event, view) => keyHandlers.get(view)?.(event) ?? false,
        blur: (_event, view) => {
          if (view.state.field(pickerField)) view.dispatch({ effects: openPicker.of(null) });
        },
      }),
    ),
  ];
}
