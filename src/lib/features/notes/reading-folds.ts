// Section folding in a rendered note (expanded card, post-it): a chevron in each foldable heading's
// left gutter and the blocks a fold hides. The rules live in `folds.ts`; this only marks the DOM.
import { foldable, outerFolds } from "./folds";
import { builtFrom, sourceRange } from "./render";
import type { Section } from "./sections";

const HEADING = /^H[1-6]$/;

/** Where a top-level block starts in the note; a plugin frame wraps the code block it was built from. */
function blockStart(node: Element): number | undefined {
  const own = builtFrom(node);
  if (own) return sourceRange(own)?.from;
  for (const inner of node.querySelectorAll("*")) {
    const item = builtFrom(inner);
    if (item) return sourceRange(item)?.from;
  }
  return undefined;
}

/**
 * Marks `body`'s blocks for `folded`: hidden blocks get `fold-hidden`, foldable headings a
 * `fold-toggle` button (no text, so copying and finding never see it) and folded ones `folded`.
 * Idempotent, so it runs after every render and every change of the fold set.
 */
export function markFolds(
  body: HTMLElement,
  sections: Section[],
  folded: ReadonlySet<string>,
  labels: { fold: string; unfold: string },
) {
  // Blocks and sections both come in document order: one pass pairs them, so a long note costs
  // its length, not its length times its headings.
  const hiding = outerFolds(sections, folded);
  let fold = 0;
  let next = 0;
  for (const block of body.children) {
    const start = blockStart(block);
    if (start === undefined) continue;
    while (fold < hiding.length && hiding[fold].to < start) fold++;
    const hide = fold < hiding.length && start > hiding[fold].headingTo;
    block.classList.toggle("fold-hidden", hide);
    if (!HEADING.test(block.tagName)) continue;
    // An indented heading's block starts at its marker, after the line start the section counts from.
    while (next < sections.length && sections[next].headingTo < start) next++;
    const candidate = sections[next];
    const section = candidate && candidate.from <= start ? candidate : undefined;
    if (section) (block as HTMLElement).dataset.section = section.key;
    let button = block.querySelector<HTMLButtonElement>(":scope > .fold-toggle");
    if (!section || !foldable(section)) {
      button?.remove();
      block.classList.remove("folded");
      continue;
    }
    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.className = "fold-toggle";
      button.tabIndex = -1;
      block.prepend(button);
    }
    const isFolded = folded.has(section.key);
    button.dataset.foldKey = section.key;
    button.setAttribute("aria-expanded", String(!isFolded));
    button.setAttribute(
      "aria-label",
      `${isFolded ? labels.unfold : labels.fold}: ${section.title}`,
    );
    block.classList.toggle("folded", isFolded);
  }
}

/** The fold key and modifier of a click on a heading's chevron, or null for any other click. */
export function foldClick(event: MouseEvent): { key: string; alt: boolean } | null {
  const button = (event.target as Element | null)?.closest?.<HTMLElement>(".fold-toggle");
  const key = button?.dataset.foldKey;
  return key ? { key, alt: event.altKey } : null;
}

/** The event a view listens for to unfold whatever hides its target. */
export const REVEAL = "foldreveal";

/** Asks the reading view holding `target` to unfold it, before scrolling to or focusing it. */
export function revealTarget(target: Element) {
  target.dispatchEvent(new Event(REVEAL, { bubbles: true }));
}

/** Where the top-level block holding `target` starts, when a fold hides it. */
export function foldedBlockStart(body: HTMLElement, target: Element): number | undefined {
  let block: Element | null = target;
  while (block && block.parentElement !== body) block = block.parentElement;
  return block?.classList.contains("fold-hidden") ? blockStart(block) : undefined;
}

/** The heading the reader is in: the last shown one at or above `top` (a viewport y), if any. */
export function currentHeading(body: HTMLElement, top: number): string | undefined {
  let current: string | undefined;
  for (const heading of body.querySelectorAll<HTMLElement>(":scope > [data-section]")) {
    const box = heading.getClientRects()[0];
    if (!box) continue;
    if (box.top > top) break;
    current = heading.dataset.section;
  }
  return current;
}

/** The rendered heading of a section. */
export function headingOf(body: HTMLElement, key: string): HTMLElement | undefined {
  for (const heading of body.querySelectorAll<HTMLElement>(":scope > [data-section]"))
    if (heading.dataset.section === key) return heading;
  return undefined;
}
