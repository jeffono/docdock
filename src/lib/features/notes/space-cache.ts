import type { CachedSpace } from "../../ipc";

/**
 * What a space showed when it was left, kept so switching back shows it at once (the index is then
 * synced, rereading only notes whose modified time changed). Each entry is bound to the space and to
 * the marker id its folder had (decision 0009): another folder at the same path, or the same space
 * trusted again with another marker, never gets it. The least recently left spaces go once the total
 * size passes `limit`; a space larger than it alone is not kept.
 */
export class SpaceCache<T> {
  /** Least recently left first. */
  #entries: { key: CachedSpace; value: T; size: number }[] = [];
  readonly #limit: number;

  constructor(limit: number) {
    this.#limit = limit;
  }

  /** Keeps `value` for `key`, replacing whatever the space held. */
  put(key: CachedSpace, value: T, size: number) {
    this.drop(key.space);
    if (size > this.#limit) return;
    this.#entries.push({ key, value, size });
    let total = this.#entries.reduce((sum, entry) => sum + entry.size, 0);
    while (total > this.#limit) total -= this.#entries.shift()?.size ?? 0;
  }

  /**
   * Takes out what the space `key.space` held, if it was kept with the marker id `key.folderId`;
   * kept with another, it is dropped. Either way the space holds nothing afterwards.
   */
  take(key: CachedSpace): T | null {
    const at = this.#entries.findIndex((entry) => entry.key.space === key.space);
    if (at < 0) return null;
    const [entry] = this.#entries.splice(at, 1);
    return entry.key.folderId === key.folderId ? entry.value : null;
  }

  /** Drops what the space held; with `folderId`, only if it was kept with that marker id. */
  drop(space: string, folderId?: string) {
    this.#entries = this.#entries.filter(
      (entry) =>
        entry.key.space !== space || (folderId !== undefined && entry.key.folderId !== folderId),
    );
  }

  /** Drops every space but those in `spaces`, as when a space is removed. */
  keepOnly(spaces: Set<string>) {
    this.#entries = this.#entries.filter((entry) => spaces.has(entry.key.space));
  }

  clear() {
    this.#entries = [];
  }

  keys(): CachedSpace[] {
    return this.#entries.map((entry) => entry.key);
  }
}
