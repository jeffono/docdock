import { writable } from "svelte/store";
import { type Spaces, spacesList } from "../../ipc";

/** Shared by the Notes switcher and Preferences, which change it. */
export const spaces = writable<Spaces>({ spaces: [], active: null, primary: null });
export async function loadSpaces() {
  spaces.set(await spacesList());
}
