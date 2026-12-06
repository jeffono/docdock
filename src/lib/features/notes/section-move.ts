// Reordering sections: a heading moves with everything under it, keeping its level, so it can
// only land where a section of its level fits. Pure; the editor dispatches the change.
import type { Section } from "./sections";

/**
 * The index after `index` and its subsections: the sections inside its range. A horizontal rule
 * ends a section, so what follows one is never inside it, whatever its level.
 */
export function blockEnd(list: Section[], index: number): number {
  let end = index + 1;
  while (end < list.length && list[end].from < list[index].to) end++;
  return end;
}

/** The section that holds section `index`, or -1 at the top. */
function parentOf(list: Section[], index: number): number {
  for (let k = index - 1; k >= 0; k--) if (blockEnd(list, k) > index) return k;
  return -1;
}

/**
 * Where section `index` may land, as the index of the section it goes before (`list.length` for
 * the end): before a section of its level or above, so it never takes another's subsections,
 * outside its own block and not where it already is.
 */
export function dropTargets(list: Section[], index: number): number[] {
  const end = blockEnd(list, index);
  const targets: number[] = [];
  for (let target = 0; target <= list.length; target++) {
    if (target >= index && target <= end) continue;
    if (target === list.length || list[target].level <= list[index].level) targets.push(target);
  }
  return targets;
}

/** The drop targets that `moveSection` takes in `text`. */
export function validTargets(text: string, list: Section[], index: number): number[] {
  return dropTargets(list, index).filter((target) => moveSection(text, list, index, target));
}

/** The target that swaps section `index` with its previous or next sibling, or `null`. */
export function siblingTarget(list: Section[], index: number, down: boolean): number | null {
  const sibling = (k: number) =>
    list[k].level === list[index].level && parentOf(list, k) === parentOf(list, index);
  if (!down) {
    // The section whose block ends where this one starts, at the same depth.
    for (let k = index - 1; k >= 0; k--) if (blockEnd(list, k) === index && sibling(k)) return k;
    return null;
  }
  const next = blockEnd(list, index);
  if (next >= list.length || !sibling(next)) return null;
  return blockEnd(list, next);
}

export type SectionMove = {
  /** One replacement of `text`, so the move is one undoable edit. */
  from: number;
  to: number;
  insert: string;
  /** Where the moved heading starts afterwards. */
  heading: number;
};

/**
 * Moves section `index` of `text` (sectioned as `list`) with its subsections before section
 * `target`, or to the end at `list.length`. One blank line separates it from its new neighbors;
 * the blank lines that followed it leave with it. `null` when the target is not a valid one.
 */
export function moveSection(
  text: string,
  list: Section[],
  index: number,
  target: number,
): SectionMove | null {
  if (!dropTargets(list, index).includes(target)) return null;
  const section = list[index];
  const nl = text.includes("\r\n") ? "\r\n" : "\n";
  const block = text.slice(section.from, section.to);
  // Through the blank lines after the block, to the start of the next line with content.
  const blank = /^\s*/.exec(text.slice(section.to))?.[0].length ?? 0;
  let after = section.to + blank;
  if (after < text.length) after = text.lastIndexOf("\n", after - 1) + 1;
  const removed = after - section.from;
  let rest = text.slice(0, section.from) + text.slice(after);
  // Only blank lines go: spaces ending a line may be a hard break.
  const trimmed = (value: string) => value.replace(/(\r?\n[ \t]*)+$/, "");
  if (after === text.length) rest = trimmed(rest) + (/\n$/.test(text) && rest.trim() ? nl : "");

  let next: string;
  let heading: number;
  if (target === list.length) {
    const kept = trimmed(rest);
    heading = kept.length + 2 * nl.length;
    next = `${kept}${nl}${nl}${block}${/\n$/.test(text) ? nl : ""}`;
  } else {
    const from = list[target].from;
    const at = from > section.from ? from - removed : from;
    const before = rest.slice(0, at);
    // A blank line before it, or a setext heading would join the paragraph above.
    const lead =
      at === 0 || /\n[ \t]*\r?\n$/.test(before) ? "" : before.endsWith("\n") ? nl : nl + nl;
    heading = at + lead.length;
    next = `${before}${lead}${block}${nl}${nl}${rest.slice(at)}`;
  }

  // A rule left at the very top would open frontmatter and hide what follows it.
  const rule = /^---[ \t]*\r?\n/;
  if (rule.test(next) && !rule.test(text)) return null;

  // The smallest single replacement that turns `text` into `next`.
  let start = 0;
  while (start < text.length && start < next.length && text[start] === next[start]) start++;
  let tail = 0;
  while (
    tail < text.length - start &&
    tail < next.length - start &&
    text[text.length - 1 - tail] === next[next.length - 1 - tail]
  )
    tail++;
  return {
    from: start,
    to: text.length - tail,
    insert: next.slice(start, next.length - tail),
    heading,
  };
}
