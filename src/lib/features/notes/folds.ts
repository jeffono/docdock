// Fold rules shared by the reading view, the editor and the rail: which sections a fold set hides
// and how a toggle, an Alt+click or the accordion preference changes that set. Pure; the views and
// the `.docdock/folds.json` store apply the results.
import type { Section } from "./sections";

/** Whether a section has anything to hide below its heading. */
export const foldable = (section: Section) => section.to > section.headingTo;

/** Folded sections that are not themselves inside another folded section, in document order. */
export function outerFolds(sections: Section[], folded: ReadonlySet<string>): Section[] {
  const out: Section[] = [];
  for (const section of sections) {
    if (!folded.has(section.key) || !foldable(section)) continue;
    const last = out.at(-1);
    if (last && section.from <= last.to) continue;
    out.push(section);
  }
  return out;
}

/** Whether `offset` lies in text a fold hides (after a folded heading, within its section). */
export function hidden(sections: Section[], folded: ReadonlySet<string>, offset: number) {
  return outerFolds(sections, folded).some((s) => offset > s.headingTo && offset <= s.to);
}

/** The section whose heading or body holds `offset`, innermost first. */
export function sectionAt(sections: Section[], offset: number): Section | undefined {
  let found: Section | undefined;
  for (const section of sections) {
    if (section.from > offset) break;
    if (offset <= Math.max(section.to, section.headingTo)) found = section;
  }
  return found;
}

/** The section directly holding `section`, if any. */
export function parentOf(sections: Section[], section: Section): Section | undefined {
  let parent: Section | undefined;
  for (const p of sections)
    if (p.level < section.level && p.from < section.from && section.from <= p.to) parent = p;
  return parent;
}

/** Sections sharing `section`'s level and parent, itself included. */
function siblings(sections: Section[], section: Section): Section[] {
  const own = parentOf(sections, section);
  return sections.filter((s) => s.level === section.level && parentOf(sections, s) === own);
}

/**
 * The fold set after clicking a heading's chevron. A plain click toggles it; Alt folds every other
 * section at its level and opens it, or opens them again when it is the only one open there.
 * `accordion` (auto-collapse) folds its siblings when it opens.
 */
export function toggle(
  sections: Section[],
  folded: ReadonlySet<string>,
  key: string,
  { alt = false, accordion = false } = {},
): Set<string> {
  const next = new Set(folded);
  const section = sections.find((s) => s.key === key);
  if (!section) return next;
  if (alt) {
    const others = sections.filter(
      (s) => s.level === section.level && s.key !== key && foldable(s),
    );
    // Already the only one open at its level: Alt opens the others again.
    const alone = !folded.has(key) && others.length > 0 && others.every((s) => folded.has(s.key));
    for (const s of others) {
      if (alone) next.delete(s.key);
      else next.add(s.key);
    }
    next.delete(key);
    return next;
  }
  if (next.delete(key)) {
    if (accordion)
      for (const s of siblings(sections, section))
        if (s !== section && foldable(s)) next.add(s.key);
    return next;
  }
  if (foldable(section)) next.add(key);
  return next;
}

/**
 * The fold set with whatever hides `offset` opened, for find, links to a heading, a double click
 * that starts editing and task focus. Unchanged (the same set) when nothing hides it.
 */
export function reveal(
  sections: Section[],
  folded: ReadonlySet<string>,
  offset: number,
): ReadonlySet<string> {
  const covering = sections.filter(
    (s) => folded.has(s.key) && offset > s.headingTo && offset <= s.to,
  );
  if (!covering.length) return folded;
  const next = new Set(folded);
  for (const s of covering) next.delete(s.key);
  return next;
}

/** The fold set after jumping to a section from the rail or a heading menu: it and its parents open. */
export function openTo(
  sections: Section[],
  folded: ReadonlySet<string>,
  key: string,
): ReadonlySet<string> {
  const section = sections.find((s) => s.key === key);
  if (!section) return folded;
  const next = reveal(sections, folded, section.from);
  if (!next.has(key)) return next;
  const open = new Set(next);
  open.delete(key);
  return open;
}

/**
 * The fold set a section's post-it opens with: every other section folded, while the section, its
 * parents and the sections inside it stay open. Empty when the section is gone.
 */
export function focusOn(sections: Section[], key: string): Set<string> {
  const section = sections.find((s) => s.key === key);
  const folded = new Set<string>();
  if (!section) return folded;
  const around = (s: Section) =>
    s.from <= section.from && section.from <= s.to && s.level <= section.level;
  for (const s of sections) {
    const inside = s.from >= section.from && s.from <= section.to;
    if (around(s) || inside || !foldable(s)) continue;
    // Only the outermost: a section inside a folded one stays as the reader left it.
    const parent = parentOf(sections, s);
    if (!parent || around(parent)) folded.add(s.key);
  }
  return folded;
}
