import type { Referrer } from "../../ipc";
import { inboundLinks, type LinkMove } from "./links";

/**
 * A link rewrite a move made in another note (decision 0018): its text before and the text written,
 * at `path`. Kept only in the move's notice, for its Undo.
 */
export type InboundRewrite = { path: string; before: string; after: string };

/** The name `notesReferrers` looks for: the moved note's file name, or the moved folder's own. */
export const movedName = (move: LinkMove) => move.from.slice(move.from.lastIndexOf("/") + 1);

/**
 * The referrers whose links `move` changes. Notes `moved` names, those the move itself took, are left
 * to `movedLinks`; a text the move leaves as it is is not answered, so it can be dropped at once.
 */
export function inboundChanges(
  referrers: Referrer[],
  move: LinkMove,
  moved: (path: string) => boolean,
): Referrer[] {
  return referrers.filter(
    ({ path, text }) => !moved(path) && inboundLinks(text, path, [move]) !== text,
  );
}

/**
 * The text that takes back `rewrite`, made for `move`, in its note now holding `text`, once Undo put
 * the moved item at `back`: the path it left, or a free name there. While the note still holds what
 * the move wrote, its exact text from before, pointed at `back` when that is a free name; otherwise
 * its current text with the move reversed, keeping any later edit.
 */
export function revertedInbound(
  text: string,
  rewrite: InboundRewrite,
  move: LinkMove,
  back: string,
): string {
  const folder = move.folder;
  if (text !== rewrite.after)
    return inboundLinks(text, rewrite.path, [{ from: move.to, to: back, folder }]);
  if (back === move.from) return rewrite.before;
  return inboundLinks(rewrite.before, rewrite.path, [{ from: move.from, to: back, folder }]);
}
