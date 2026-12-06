import { get, writable } from "svelte/store";
import { type LinkDestination, linksDestination, linksSetDestination } from "../../ipc";

/** Where a plain click opens a web link in the panel's notes; null until loaded. */
export const linkDestination = writable<LinkDestination | null>(null);
let loaded: Promise<void> | undefined;

export function loadLinkDestination() {
  loaded ??= linksDestination()
    .then((destination) => linkDestination.set(destination))
    .catch((error) => {
      loaded = undefined;
      throw error;
    });
  return loaded;
}

/** The preferred destination, loading it on the first link opened. */
export async function preferredDestination(): Promise<LinkDestination> {
  await loadLinkDestination();
  return get(linkDestination) ?? "system";
}

export async function setLinkDestination(destination: LinkDestination) {
  await linksSetDestination(destination);
  linkDestination.set(destination);
}
