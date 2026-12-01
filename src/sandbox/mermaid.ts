// The Mermaid plugin frame. It runs only in an opaque-origin sandbox served by the plugin scheme,
// loading nothing but its own files (no fetches, frames or local assets), and never in an app window's own document. It draws the
// fence its parent sends and reports only its height, or that it failed.
// See docs/decisions/0019-plugins.md.
import "./frame.css";
import {
  CONTRACT,
  type FrameMessage,
  hostMessage,
  hostOrigin,
  MAX_SOURCE,
} from "../lib/plugins/contract";

const diagram = document.getElementById("diagram") as HTMLElement;
const dark = matchMedia("(prefers-color-scheme: dark)");
// Named by the plugin scheme's own response (`plugins.rs`), never learned from the embedder.
const host = hostOrigin(
  document.querySelector('meta[name="docdock-host"]')?.getAttribute("content"),
);
let source: string | undefined;
let run = 0;

function report(message: FrameMessage) {
  if (host) parent.postMessage(message, host);
}

/** A token's color as `#rrggbb`, which Mermaid's theme needs, in the scheme now in use. */
function colors(names: Record<string, string>): Record<string, string> {
  const probe = document.createElement("span");
  document.body.append(probe);
  const out: Record<string, string> = {};
  for (const [key, token] of Object.entries(names)) {
    probe.style.color = `var(${token})`;
    const channels = getComputedStyle(probe).color.match(/\d+(?:\.\d+)?/g) ?? [];
    out[key] = `#${channels
      .slice(0, 3)
      .map((channel) => Math.round(Number(channel)).toString(16).padStart(2, "0"))
      .join("")}`;
  }
  probe.remove();
  return out;
}

/** Neutral tokens only: the accent marks selection and links, never content. */
function theme() {
  const body = getComputedStyle(document.body);
  return {
    darkMode: dark.matches,
    fontFamily: body.fontFamily,
    fontSize: body.fontSize,
    // No shadows or gradients in the identity.
    dropShadow: "none",
    useGradient: false,
    ...colors({
      background: "--color-surface",
      primaryColor: "--color-bg",
      primaryTextColor: "--color-fg",
      primaryBorderColor: "--color-muted",
      secondaryColor: "--color-selected",
      tertiaryColor: "--color-surface",
      lineColor: "--color-muted",
      textColor: "--color-fg",
      edgeLabelBackground: "--color-surface",
      clusterBkg: "--color-surface",
      clusterBorder: "--color-line",
      noteBkgColor: "--color-warning-bg",
      noteBorderColor: "--color-warning-line",
      noteTextColor: "--color-fg",
      errorBkgColor: "--color-surface",
      errorTextColor: "--color-danger",
    }),
  };
}

/**
 * Draws at its natural size, where text matches the note's, centered; a wider diagram shrinks to
 * the note's width (`frame.css`) and none is ever enlarged.
 */
function naturalSize(svg: SVGSVGElement) {
  const width = svg.viewBox.baseVal?.width;
  svg.removeAttribute("width");
  svg.removeAttribute("height");
  svg.style.removeProperty("max-width");
  if (width) svg.style.inlineSize = `${width}px`;
}

async function draw() {
  if (source === undefined) return;
  const current = ++run;
  try {
    const { default: mermaid } = await import("mermaid");
    const variables = theme();
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: "base",
      darkMode: variables.darkMode,
      fontFamily: variables.fontFamily,
      // Diagrams such as sequences size their text from this, not from the theme.
      fontSize: Number.parseFloat(variables.fontSize),
      themeVariables: variables,
      maxTextSize: MAX_SOURCE,
      suppressErrorRendering: true,
    });
    await mermaid.parse(source);
    const { svg } = await mermaid.render(`diagram-${current}`, source);
    if (current !== run) return;
    // Mermaid's strict mode sanitizes its own output; this document holds nothing else.
    diagram.innerHTML = svg;
    const drawn = diagram.querySelector("svg");
    if (drawn) naturalSize(drawn);
    report({ v: CONTRACT, type: "size", height: diagram.getBoundingClientRect().height });
  } catch {
    if (current !== run) return;
    diagram.replaceChildren();
    report({ v: CONTRACT, type: "error" });
  }
}

addEventListener("message", (event) => {
  if (event.source !== parent || !host || event.origin !== host) return;
  const message = hostMessage(event.data);
  if (!message) return;
  source = message.source;
  void draw();
});
dark.addEventListener("change", () => void draw());
// Strict mode keeps `click … href` links; the frame never follows one.
document.addEventListener("click", (event) => event.preventDefault(), true);
// The panel's width changes the drawing's scale, and so its height.
new ResizeObserver(() => {
  if (diagram.firstChild)
    report({ v: CONTRACT, type: "size", height: diagram.getBoundingClientRect().height });
}).observe(diagram);
