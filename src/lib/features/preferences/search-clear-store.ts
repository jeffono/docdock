import { writable } from "svelte/store";
import { searchEscapeClears, searchSetEscapeClears } from "../../ipc";

export const escapeClearsSearch = writable<boolean | null>(null);
let loaded: Promise<void> | undefined;

export function loadEscapeClearsSearch() {
  loaded ??= searchEscapeClears()
    .then((mode) => escapeClearsSearch.set(mode))
    .catch((error) => {
      loaded = undefined;
      throw error;
    });
  return loaded;
}

export async function setEscapeClearsSearch(mode: boolean) {
  await searchSetEscapeClears(mode);
  escapeClearsSearch.set(mode);
}
