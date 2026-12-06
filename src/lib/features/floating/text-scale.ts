// Text size steps of a post-it, from Ctrl+wheel or its keys. Rust clamps again.

export const MIN_TEXT_SCALE = 0.5;
export const MAX_TEXT_SCALE = 3;
/** One wheel notch: a tenth of the panel's size. */
const STEP = 0.1;

/** `current` one step larger (`up`) or smaller, on the step grid and within bounds. */
export function stepTextScale(current: number, up: boolean): number {
  const steps = Math.round(current / STEP) + (up ? 1 : -1);
  const next = Math.round(steps * STEP * 100) / 100;
  return Math.min(MAX_TEXT_SCALE, Math.max(MIN_TEXT_SCALE, next));
}

export type ZoomKey = "in" | "out" | "reset";

type Keys = Pick<KeyboardEvent, "ctrlKey" | "altKey" | "metaKey" | "isComposing" | "key">;

/**
 * The browsers' text size keys: Ctrl with = or + (Shift included, as + takes it on many layouts,
 * ABNT2 among them), − or 0, the keypad's included. Ctrl and Alt together are AltGr: never a zoom.
 * In an editor Ctrl+0 stays its own (paragraph); the size indicator's click resets there.
 */
export function zoomKey(event: Keys, inEditor: boolean): ZoomKey | undefined {
  if (!event.ctrlKey || event.altKey || event.metaKey || event.isComposing) return undefined;
  if (event.key === "=" || event.key === "+") return "in";
  if (event.key === "-") return "out";
  if (event.key === "0" && !inEditor) return "reset";
  return undefined;
}

/** The event comes from a CodeMirror editor, its shadow root included. */
export const fromEditor = (event: Event) =>
  event
    .composedPath()
    .some((node) => node instanceof Element && node.classList.contains("cm-editor"));
