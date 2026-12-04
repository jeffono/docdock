// Folded sections per note, kept in the notes folder's `.docdock/folds.json` and shared by the
// reading view and the editor. Each window caches what it read last, so a view can start folded
// while the store answers; the store stays the truth across windows.
import { notesFolds, notesSetFolds } from "../../ipc";
import { liveKeys, normalize } from "./sections";

const known = new Map<string, ReadonlySet<string>>();
const none: ReadonlySet<string> = new Set();

const same = (a: ReadonlySet<string>, b: ReadonlySet<string>) =>
  a.size === b.size && [...a].every((key) => b.has(key));

/** What this window last read or wrote for `path`. */
export const cachedFolds = (path: string) => known.get(path) ?? none;

/**
 * The note's folded keys still present in `text`; keys whose heading is gone are dropped from the
 * store. An unreadable store folds nothing.
 */
export async function loadFolds(path: string, text: string): Promise<ReadonlySet<string>> {
  let stored: string[];
  try {
    stored = await notesFolds(path);
  } catch (error) {
    console.error(error);
    return cachedFolds(path);
  }
  const live = new Set(liveKeys(normalize(text), stored));
  known.set(path, live);
  if (live.size !== stored.length) void write(path, live);
  return live;
}

/** Stores `keys` as the note's folded sections; nothing is written when they did not change. */
export function saveFolds(path: string, keys: ReadonlySet<string>) {
  if (same(cachedFolds(path), keys)) return;
  known.set(path, new Set(keys));
  void write(path, keys);
}

async function write(path: string, keys: ReadonlySet<string>) {
  try {
    await notesSetFolds(path, [...keys]);
  } catch (error) {
    // Fold state is derived: losing a change only shows the section open next time.
    console.error(error);
  }
}
