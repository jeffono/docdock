// Host side of plugin frames in app windows. Plugin code never runs here: each fence gets a
// sandboxed, opaque-origin iframe from the plugin scheme, and only checked messages cross. The
// fence's code block waits hidden for the frame's first answer, shows if none comes in time, gives
// way once the frame has drawn and stays for good if it fails.
// See docs/decisions/0019-plugins.md.
import { t } from "../i18n";
import { CONTRACT, frameMessage, frameUrl, type HostMessage, type Manifest } from "./contract";

/** Renderers one note may start; later fences stay code. Each frame loads its plugin anew. */
export const MAX_FRAMES = 20;
/** How long a fence's code waits hidden for its frame before showing; Mermaid loads in less. */
const PATIENCE_MS = 1500;

type Frame = { iframe: HTMLIFrameElement; block: HTMLElement; patience: number };
type FenceFrame = (plugin: Manifest, source: string, block: HTMLElement) => HTMLElement;
// Keyed by the frame's window, which only its mounted iframe holds: a frame that leaves the note
// (a discarded render, a closed card, a locked folder) takes its code block and source with it,
// with no cleanup step that could be missed.
const frames = new WeakMap<object, Frame>();
let listening = false;

function receive(event: MessageEvent) {
  // Opaque frames post as origin `null`; which frame sent it is told only by its window.
  if (event.origin !== "null" || !event.source) return;
  const frame = frames.get(event.source);
  if (!frame) return;
  const message = frameMessage(event.data);
  if (message) clearTimeout(frame.patience);
  if (message?.type === "size") {
    frame.iframe.style.blockSize = `${message.height}px`;
    frame.block.hidden = true;
  } else if (message?.type === "error") {
    frames.delete(event.source);
    frame.iframe.remove();
    frame.block.hidden = false;
  }
}

/** `block`, the fence's code block, wrapped with a frame that replaces it once drawn. */
function fenceFrame(plugin: Manifest, source: string, block: HTMLElement): HTMLElement {
  if (!listening) {
    addEventListener("message", receive);
    listening = true;
  }
  const iframe = document.createElement("iframe");
  // Set before the frame navigates: sandbox flags apply from its first document.
  iframe.setAttribute("sandbox", "allow-scripts");
  iframe.referrerPolicy = "no-referrer";
  iframe.title = t("embed.diagram");
  iframe.tabIndex = -1;
  // No flash of code before the drawing: the code shows only if the frame is slow or fails.
  block.hidden = true;
  const frame: Frame = {
    iframe,
    block,
    patience: window.setTimeout(() => {
      block.hidden = false;
      iframe.style.blockSize = "";
    }, PATIENCE_MS),
  };
  iframe.addEventListener("load", () => {
    // A frame has a window only while mounted, and a new one each time it is mounted again.
    const target = iframe.contentWindow;
    if (!target) return;
    frames.set(target, frame);
    const message: HostMessage = { v: CONTRACT, type: "render", source };
    // An opaque origin cannot be named as a target; the frame is checked by its window instead.
    target.postMessage(message, "*");
  });
  iframe.src = frameUrl(plugin);
  const wrapper = document.createElement("div");
  wrapper.className = "fence-frame";
  wrapper.append(block, iframe);
  return wrapper;
}

/**
 * A redrawn note's frames start at the heights the previous ones had drawn, in order, so the note
 * does not jump while they draw again.
 */
export function keepFrameHeights(previous: ParentNode, next: ParentNode) {
  const heights = Array.from(
    previous.querySelectorAll<HTMLIFrameElement>(".fence-frame > iframe"),
    (iframe) => iframe.style.blockSize,
  );
  next.querySelectorAll<HTMLIFrameElement>(".fence-frame > iframe").forEach((iframe, index) => {
    if (heights[index]) iframe.style.blockSize = heights[index];
  });
}

/** `frame` for the first `limit` fences of one rendered note; later ones keep their code block. */
export function firstFrames(limit: number, frame: FenceFrame): FenceFrame {
  let left = limit;
  return (plugin, source, block) => (left-- > 0 ? frame(plugin, source, block) : block);
}

/** Frames for one rendered note's fences, at most `MAX_FRAMES`. */
export const fenceFrames = (): FenceFrame => firstFrames(MAX_FRAMES, fenceFrame);
