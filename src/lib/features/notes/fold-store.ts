// Folded sections per note, kept in the notes folder's `.docdock/folds.json` and shared by the
// panel's reading view and editor. The cache belongs to one folder choice (`Notes.chosen`): a
// space switch empties it, and Rust refuses reads and writes issued before the switch, so one
// folder's headings never reach another's store. Nothing is written for a note until its stored
// set was read, so a view opened before that cannot replace it with a partial one.
import { notesFolds, notesSetFolds } from "../../ipc";
import { liveKeys, normalize } from "./sections";

let choice = -1;
const known = new Map<string, ReadonlySet<string>>();
const none: ReadonlySet<string> = new Set();

const same = (a: ReadonlySet<string>, b: ReadonlySet<string>) =>
  a.size === b.size && [...a].every((key) => b.has(key));

/** The panel's current folder choice; another one forgets what this window read. */
export function foldChoice(chosen: number) {
  if (chosen === choice) return;
  choice = chosen;
  known.clear();
}

/** What this window last read or wrote for `path` in the current folder. */
export const cachedFolds = (path: string) => known.get(path) ?? none;

/**
 * The note's folded keys still present in `text`; keys whose heading is gone are dropped from the
 * store. An unreadable store, or one read before a folder switch, gives what the cache holds.
 */
export async function loadFolds(path: string, text: string): Promise<ReadonlySet<string>> {
  const chosen = choice;
  let stored: string[];
  try {
    stored = await notesFolds(chosen, path);
  } catch (error) {
    console.error(error);
    return cachedFolds(path);
  }
  if (chosen !== choice) return cachedFolds(path);
  const live = new Set(liveKeys(normalize(text), stored));
  known.set(path, live);
  if (live.size !== stored.length) void write(chosen, path, live);
  return live;
}

/** Stores `keys` as the note's folded sections, once its stored set was read. */
export function saveFolds(path: string, keys: ReadonlySet<string>) {
  const current = known.get(path);
  if (!current || same(current, keys)) return;
  known.set(path, new Set(keys));
  void write(choice, path, keys);
}

async function write(chosen: number, path: string, keys: ReadonlySet<string>) {
  try {
    await notesSetFolds(chosen, path, [...keys]);
  } catch (error) {
    // Fold state is derived: losing a change only shows the section open next time.
    console.error(error);
  }
}
