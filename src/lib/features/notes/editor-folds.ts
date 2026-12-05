// Section folding in the editor: the reading view's sections through CodeMirror's fold state, with
// the same chevron in the heading's left gutter and Ctrl+Shift+[ / ] at the caret. The rules live in
// `folds.ts`; the folded keys go to `onchange`, which stores them for the note.
import {
  codeFolding,
  foldEffect,
  foldedRanges,
  foldService,
  unfoldEffect,
} from "@codemirror/language";
import {
  type EditorState,
  type Extension,
  Prec,
  RangeSetBuilder,
  type StateEffect,
  type Text,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { foldable, parentOf, sectionAt, toggle } from "./folds";
import { holdPlace } from "./hold-place";
import { type Section, sections } from "./sections";

/** Ctrl+Shift with the key that types `[` folds, with `]` unfolds; with Shift they may be braces. */
const BRACKETS: Record<string, boolean> = { "[": true, "{": true, "]": false, "}": false };

const cache = new WeakMap<Text, Section[]>();
/** The document's sections, computed once per document version. */
export function docSections(state: EditorState): Section[] {
  let found = cache.get(state.doc);
  if (!found) {
    found = sections(state.doc.toString());
    cache.set(state.doc, found);
  }
  return found;
}

/** Keys of the sections folded now: a fold counts by where its heading ends. */
export function foldedKeys(state: EditorState): Set<string> {
  const byEnd = new Map(docSections(state).map((s) => [s.headingTo, s.key]));
  const keys = new Set<string>();
  foldedRanges(state).between(0, state.doc.length, (from) => {
    const key = byEnd.get(from);
    if (key) keys.add(key);
  });
  return keys;
}

/** Effects that turn the folded sections into `keys`. */
function foldTo(state: EditorState, keys: ReadonlySet<string>) {
  const now = foldedKeys(state);
  const effects: StateEffect<{ from: number; to: number }>[] = [];
  for (const s of docSections(state)) {
    const range = { from: s.headingTo, to: s.to };
    if (keys.has(s.key) && !now.has(s.key) && foldable(s)) effects.push(foldEffect.of(range));
    if (!keys.has(s.key) && now.has(s.key)) {
      // The stored fold may have drifted from the section's current end; unfold what is there.
      foldedRanges(state).between(s.headingTo, s.headingTo, (from, to) => {
        if (from === s.headingTo) effects.push(unfoldEffect.of({ from, to }));
      });
    }
  }
  return effects;
}

/**
 * Folds an edit moved off their heading's end, as a line break typed at the end of a folded
 * heading: each goes back to the section whose heading now ends last before it, or opens when
 * that section is folded already. Otherwise the text would stay hidden with no chevron.
 */
export function realign(state: EditorState) {
  const list = docSections(state);
  const ends = new Set(list.map((s) => s.headingTo));
  const effects: StateEffect<{ from: number; to: number }>[] = [];
  const refolded = new Set<number>();
  foldedRanges(state).between(0, state.doc.length, (from, to) => {
    if (ends.has(from)) return;
    effects.push(unfoldEffect.of({ from, to }));
    let owner: Section | undefined;
    for (const s of list) if (s.headingTo < from) owner = s;
    // A caret in the section, as after Enter at the heading's end, keeps it open.
    const caret = state.selection.ranges.some(
      (r) => owner && r.head > owner.headingTo && r.head <= owner.to,
    );
    if (owner && foldable(owner) && !caret && !refolded.has(owner.headingTo)) {
      refolded.add(owner.headingTo);
      effects.push(foldEffect.of({ from: owner.headingTo, to: owner.to }));
    }
  });
  return effects;
}

/** Folds exactly `keys`, as a new set from a click, a command or the store. */
export function applyFolds(view: EditorView, keys: ReadonlySet<string>) {
  const effects = foldTo(view.state, keys);
  if (effects.length) view.dispatch({ effects });
}

class Chevron extends WidgetType {
  constructor(
    readonly key: string,
    readonly folded: boolean,
    readonly label: string,
  ) {
    super();
  }
  eq(other: Chevron) {
    return other.key === this.key && other.folded === this.folded && other.label === this.label;
  }
  toDOM() {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "fold-toggle";
    button.tabIndex = -1;
    button.dataset.foldKey = this.key;
    button.setAttribute("aria-expanded", String(!this.folded));
    button.setAttribute("aria-label", this.label);
    return button;
  }
  ignoreEvent() {
    return false;
  }
}

export type FoldOptions = {
  /** The keys to fold when the editor opens. */
  initial: ReadonlySet<string>;
  /** The folded keys changed, by a click, a command, typing or find. */
  onchange: (keys: Set<string>) => void;
  /** Opening a section folds its siblings. */
  accordion: () => boolean;
  labels: { fold: string; unfold: string };
};

export function sectionFolding(options: FoldOptions): Extension {
  const chevrons = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      keys: Set<string>;
      constructor(view: EditorView) {
        this.keys = foldedKeys(view.state);
        this.decorations = this.build(view);
        // A plugin cannot dispatch while the view is being built.
        if (options.initial.size)
          queueMicrotask(() => {
            if (!this.destroyed) applyFolds(view, options.initial);
          });
      }
      destroyed = false;
      destroy() {
        this.destroyed = true;
      }
      update(update: ViewUpdate) {
        if (update.docChanged) {
          const fixes = realign(update.state);
          if (fixes.length) {
            // The keys stay as they were until the folds are back on their headings.
            queueMicrotask(() => {
              if (!this.destroyed) update.view.dispatch({ effects: realign(update.view.state) });
            });
            this.decorations = this.build(update.view, this.keys);
            return;
          }
        }
        const keys = foldedKeys(update.state);
        const changed = keys.size !== this.keys.size || [...keys].some((k) => !this.keys.has(k));
        // Unchanged document and folds: the chevrons stay; scrolling only adds lines in view.
        if (changed || update.docChanged || update.viewportChanged)
          this.decorations = this.build(update.view, keys);
        if (changed) {
          this.keys = keys;
          options.onchange(keys);
        }
      }
      build(view: EditorView, keys = foldedKeys(view.state)): DecorationSet {
        const builder = new RangeSetBuilder<Decoration>();
        const { from, to } = view.viewport;
        for (const s of docSections(view.state)) {
          if (s.from > to) break;
          if (s.headingTo < from || !foldable(s)) continue;
          const folded = keys.has(s.key);
          const line = view.state.doc.lineAt(s.from);
          const label = `${folded ? options.labels.unfold : options.labels.fold}: ${s.title}`;
          builder.add(
            line.from,
            line.from,
            Decoration.line({ class: folded ? "fold-line fold-line-folded" : "fold-line" }),
          );
          builder.add(
            line.from,
            line.from,
            Decoration.widget({ widget: new Chevron(s.key, folded, label), side: -1 }),
          );
        }
        return builder.finish();
      }
    },
    {
      decorations: (plugin) => plugin.decorations,
      eventHandlers: {
        mousedown(event, view) {
          const button = (event.target as Element).closest<HTMLElement>(".fold-toggle");
          const key = button?.dataset.foldKey;
          if (!button || !key) return false;
          event.preventDefault();
          const line = view.state.doc.lineAt(view.posAtDOM(button));
          holdPlace(
            view.contentDOM,
            () => view.coordsAtPos(line.from, 1)?.top,
            () =>
              applyFolds(
                view,
                toggle(docSections(view.state), foldedKeys(view.state), key, {
                  alt: event.altKey,
                  accordion: options.accordion(),
                }),
              ),
          );
          return true;
        },
      },
    },
  );

  /** Folds or unfolds the innermost section around the caret that can change. */
  const atCaret = (fold: boolean) => (view: EditorView) => {
    const list = docSections(view.state);
    const keys = foldedKeys(view.state);
    let section = sectionAt(list, view.state.selection.main.head);
    while (section && (fold ? keys.has(section.key) || !foldable(section) : !keys.has(section.key)))
      section = parentOf(list, section);
    if (!section) return false;
    // Folding from inside the body puts the caret on the heading, or the fold would undo itself.
    if (fold && view.state.selection.main.head > section.headingTo)
      view.dispatch({ selection: { anchor: section.headingTo } });
    applyFolds(view, toggle(list, keys, section.key, { accordion: options.accordion() }));
    return true;
  };

  return [
    codeFolding({
      placeholderDOM: (_view, onclick) => {
        const ellipsis = document.createElement("span");
        ellipsis.className = "fold-ellipsis";
        ellipsis.textContent = " …";
        ellipsis.onclick = onclick;
        return ellipsis;
      },
    }),
    // Headings fold their sections; everything else falls through to the language's folds.
    Prec.high(
      foldService.of((state, lineStart) => {
        const s = docSections(state).find((section) => section.from === lineStart);
        return s && foldable(s) ? { from: s.headingTo, to: s.to } : null;
      }),
    ),
    chevrons,
    // By the character, not a keymap: CodeMirror matches a shifted symbol by its US key, which on
    // layouts such as ABNT2 is another key, or none. Shift turns the brackets into braces there.
    Prec.high(
      EditorView.domEventHandlers({
        keydown(event, view) {
          if (!event.ctrlKey || !event.shiftKey || event.altKey || event.metaKey) return false;
          const fold = BRACKETS[event.key];
          if (fold === undefined || !atCaret(fold)(view)) return false;
          event.preventDefault();
          return true;
        },
      }),
    ),
  ];
}
