// Host side of plugin frames in app windows. Plugin code never runs here: each fence gets a
// sandboxed, opaque-origin iframe from the plugin scheme, and only checked messages cross. The
// fence's code block stays until its frame has drawn, and for good if it fails.
// See docs/decisions/0019-plugins.md.
import { t } from "../i18n";
import { CONTRACT, frameMessage, frameUrl, type HostMessage, type Manifest } from "./contract";

type Frame = { iframe: HTMLIFrameElement; block: HTMLElement };
const frames = new Set<Frame>();
let listening = false;

function receive(event: MessageEvent) {
  // Opaque frames post as origin `null`; which frame sent it is told only by its window.
  if (event.origin !== "null") return;
  for (const frame of frames) {
    if (!frame.iframe.isConnected) {
      frames.delete(frame);
      continue;
    }
    if (frame.iframe.contentWindow !== event.source) continue;
    const message = frameMessage(event.data);
    if (message?.type === "size") {
      frame.iframe.style.blockSize = `${message.height}px`;
      frame.block.hidden = true;
    } else if (message?.type === "error") {
      frames.delete(frame);
      frame.iframe.remove();
      frame.block.hidden = false;
    }
    return;
  }
}

/** `block`, the fence's code block, wrapped with a frame that replaces it once drawn. */
export function fenceFrame(plugin: Manifest, source: string, block: HTMLElement): HTMLElement {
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
  iframe.addEventListener("load", () => {
    const message: HostMessage = { v: CONTRACT, type: "render", source };
    // An opaque origin cannot be named as a target; the frame is checked by its window instead.
    iframe.contentWindow?.postMessage(message, "*");
  });
  iframe.src = frameUrl(plugin);
  frames.add({ iframe, block });
  const wrapper = document.createElement("div");
  wrapper.className = "fence-frame";
  wrapper.append(block, iframe);
  return wrapper;
}
