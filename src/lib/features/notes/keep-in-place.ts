import type { EditorView } from "@codemirror/view";

/** `node` or its nearest ancestor that scrolls vertically, across the editor's shadow root. */
function scroller(node: Node): Element | null {
  for (let current: Node | null = node; current; ) {
    if (current instanceof ShadowRoot) {
      current = current.host;
      continue;
    }
    if (
      current instanceof Element &&
      current.scrollHeight > current.clientHeight &&
      /^(auto|scroll)$/.test(getComputedStyle(current).overflowY)
    )
      return current;
    current = current.parentNode;
  }
  return null;
}

/**
 * Once the editor has laid out its next update, scrolls so that `pos` is drawn at viewport height
 * `top` again, where the user last saw it. An editor that grows with its text never anchors its own
 * scroll, so the list around it scrolls; one that fills a fixed height, as in a post-it, scrolls
 * itself.
 */
export function keepInPlace(view: EditorView, pos: number, top: number) {
  view.requestMeasure({
    read(view) {
      const now = view.coordsAtPos(Math.min(pos, view.state.doc.length))?.top;
      const element = scroller(view.scrollDOM);
      if (now === undefined || !element) return null;
      // Coordinates are drawn pixels; scrollTop counts the element's own, which CSS zoom (the
      // post-it's text size) scales apart.
      const height = element instanceof HTMLElement ? element.offsetHeight : 0;
      const scale = element.getBoundingClientRect().height / height || 1;
      return { element, by: (now - top) / scale };
    },
    write(measured) {
      if (measured && Math.abs(measured.by) >= 1) measured.element.scrollTop += measured.by;
    },
  });
}
