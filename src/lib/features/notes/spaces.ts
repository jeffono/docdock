import type { Spaces } from "../../ipc";

/** The switcher shows only when there is another space to switch to. */
export function switcherShown(spaces: Spaces): boolean {
  return spaces.spaces.length >= 2;
}

/** Ctrl+Shift+K opens the switcher. */
export function opensSwitcher(event: KeyboardEvent): boolean {
  return (
    event.ctrlKey &&
    event.shiftKey &&
    !event.altKey &&
    !event.metaKey &&
    event.key.toLowerCase() === "k"
  );
}

/**
 * The space Alt+1…9 switches to: the one at that position, by the physical digit key so layouts
 * that type digits with Shift work too. `null` for any other key, a position with no space, the
 * active space, or a single space.
 */
export function spaceAtKey(
  event: Pick<KeyboardEvent, "altKey" | "ctrlKey" | "shiftKey" | "metaKey" | "code">,
  spaces: Spaces,
): string | null {
  if (!event.altKey || event.ctrlKey || event.shiftKey || event.metaKey) return null;
  const digit = /^Digit([1-9])$/.exec(event.code);
  if (!digit || !switcherShown(spaces)) return null;
  const id = spaces.spaces[Number(digit[1]) - 1]?.id ?? null;
  return id === spaces.active ? null : id;
}

export type PrimaryChange =
  | { kind: "none" | "change" }
  /** `unavailable`: the spaces of the two whose folder cannot be read, which the question names. */
  | { kind: "ask"; unavailable: string[] };

/**
 * How making `target` the primary space goes: `none` when it already is, `ask` when the current
 * primary or the target may hold a Scratchpad file (each keeps its own, and the Scratchpad shows the
 * target's), `change` otherwise. `hasScratchpad` answers null for a folder it cannot read.
 */
export async function primaryChange(
  spaces: Spaces,
  target: string,
  hasScratchpad: (id: string) => Promise<boolean | null>,
): Promise<PrimaryChange> {
  if (spaces.primary === target) return { kind: "none" };
  const ids = spaces.primary ? [spaces.primary, target] : [target];
  const found = await Promise.all(ids.map(hasScratchpad));
  if (!found.some((has) => has !== false)) return { kind: "change" };
  return { kind: "ask", unavailable: ids.filter((_, at) => found[at] === null) };
}
