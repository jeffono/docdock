// Where archiving and unarchiving take a note (decision 0016). Pure: Rust checks the paths again.
import { folderOf } from "./grouping";
import { movedPath } from "./list";

/** The root folder of archived notes, compared ignoring case as Windows does. */
export const ARCHIVE = "_archived";

const root = (path: string) => path.slice(0, path.indexOf("/") + 1).toLowerCase();

/** The note or folder lies below `_archived/` at the root. */
export const isArchived = (path: string) => root(path) === `${ARCHIVE}/`;

/** `_archived` itself or a folder below it, which the generic Move leaves to Archive and Unarchive. */
export const isArchiveFolder = (folder: string) =>
  folder.toLowerCase() === ARCHIVE || isArchived(folder);

/**
 * Where archiving takes `path`: the same folders below `_archived/` (`a/b/n.md` to
 * `_archived/a/b/n.md`), spelled as the archive folder already is, with " 2" and so on when the name
 * is taken there. `paths` are every note's path.
 */
export function archivePath(path: string, paths: Iterable<string>): string {
  const all = [...paths];
  const archive = all.find(isArchived)?.split("/")[0] ?? ARCHIVE;
  return movedPath(path, folderOf(`${archive}/${path}`), all);
}

/** Where unarchiving takes `path`: the same folders without `_archived/`, a free name there. */
export function unarchivePath(path: string, paths: Iterable<string>): string {
  return movedPath(path, folderOf(path.slice(path.indexOf("/") + 1)), paths);
}
