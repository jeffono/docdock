// Cross-space search (decision 0017): Rust reads the other spaces once, here the active space's query
// rules match them, and only lightweight matches stay; the texts are dropped with the answer.
import type { OtherSpaces, SkippedSpace } from "../../ipc";
import { type Read, type SearchIndex, type Snippet, search, syncIndex } from "./search";

/** All that is kept of a note of another space: never its text. */
export type OtherMatch = {
  spaceId: string;
  spaceName: string;
  path: string;
  title: string;
  snippet: Snippet | null;
  modified: number;
};
export type OtherGroup = { spaceId: string; spaceName: string; matches: OtherMatch[] };
/** The matches of `query` in the other spaces, grouped by space in their order. */
export type OtherResults = { query: string; groups: OtherGroup[]; skipped: SkippedSpace[] };

/**
 * Matches `query` over the other spaces' notes in `answer` exactly as the active space's search
 * would (`syncIndex`, `search`), keeping only spaces with matches. Archived notes match only for
 * `is:archived`, as the footer that shows them stays with the active space.
 */
export async function matchOtherSpaces(
  answer: OtherSpaces,
  query: string,
  now: Date = new Date(),
): Promise<OtherResults> {
  const groups: OtherGroup[] = [];
  for (const { spaceId, spaceName, notes } of answer.spaces) {
    const texts = new Map<string, Read>();
    for (const { path, text, modified } of notes)
      if (text !== null) texts.set(path, { path, text, modified });
    const index: SearchIndex = new Map();
    await syncIndex(
      index,
      notes.map(({ path, name, modified, created }) => ({ path, name, modified, created })),
      async (paths) => paths.flatMap((path) => texts.get(path) ?? []),
    );
    const matches = search(index, query, now).hits.map(({ path, title, snippet, modified }) => ({
      spaceId,
      spaceName,
      path,
      title,
      snippet,
      modified,
    }));
    if (matches.length) groups.push({ spaceId, spaceName, matches });
  }
  const skipped = answer.skipped.map(({ spaceId, spaceName, reason }) => ({
    spaceId,
    spaceName,
    reason,
  }));
  return { query, groups, skipped };
}

/** The list key of a match; a newline never appears in a note path. */
export const otherKey = (match: Pick<OtherMatch, "spaceId" | "path">) =>
  `other:${match.spaceId}\n${match.path}`;

/**
 * Opens `match` where it lives: through `switchSpace`, the guarded switch, which answers whether its
 * space is now the active one; only then `open` shows the note, in that space.
 */
export async function openOtherMatch(
  match: OtherMatch,
  switchSpace: (id: string) => Promise<boolean>,
  open: (path: string) => Promise<void>,
): Promise<boolean> {
  if (!(await switchSpace(match.spaceId))) return false;
  await open(match.path);
  return true;
}
