/**
 * Runs `change`, then scrolls the nearest scrolling ancestor of `inside` so whatever `top` measures
 * stays where it was on screen: Alt folding or opening the sections above a heading keeps the
 * reader's place.
 */
export function holdPlace(inside: Element, top: () => number | undefined, change: () => void) {
  const before = top();
  change();
  const after = top();
  if (before === undefined || after === undefined || after === before) return;
  // Out of the editor's shadow root too: the panel editor scrolls with the note list.
  const up = (node: Element) => {
    const root = node.getRootNode();
    return node.parentElement ?? (root instanceof ShadowRoot ? root.host : null);
  };
  for (let box = up(inside); box; box = up(box)) {
    if (box.scrollHeight <= box.clientHeight) continue;
    if (!/auto|scroll/.test(getComputedStyle(box).overflowY)) continue;
    box.scrollTop += after - before;
    return;
  }
}
