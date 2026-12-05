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
  for (let box = inside.parentElement; box; box = box.parentElement) {
    if (box.scrollHeight <= box.clientHeight) continue;
    if (!/auto|scroll/.test(getComputedStyle(box).overflowY)) continue;
    box.scrollTop += after - before;
    return;
  }
}
