// Plugin contract v0: internal and experimental, it may change without notice. Shared by the host in
// app windows and by the sandboxed frames, so both sides check the same shapes.
// See docs/decisions/0019-plugins.md.

export const CONTRACT = 0;
/** Where plugin frames are served: the only `frame-src` in the app's policy. */
const PLUGIN_ORIGIN = "http://docdock-plugin.localhost";
/** Longer fences stay code blocks. Mermaid's own default limit. */
export const MAX_SOURCE = 50_000;
/** A frame never grows the note past this: a taller drawing counts as one that cannot be drawn. */
export const MAX_HEIGHT = 4096;

export type Manifest = {
  id: string;
  contract: typeof CONTRACT;
  /** Its frame document under `sandbox/`. */
  entry: string;
  /** Code-fence languages it renders, lowercase. */
  fences: readonly string[];
  /** Effects Rust would mediate for it. v0 defines none. */
  permissions: readonly never[];
};

/** Built in only: v0 loads no plugin from anywhere else. */
const BUILT_IN: readonly Manifest[] = [
  {
    id: "mermaid",
    contract: CONTRACT,
    entry: "mermaid.html",
    fences: ["mermaid"],
    permissions: [],
  },
];

/** The plugin that renders a fence, by the first word of its info string, ignoring case. */
export function fenceRenderer(info: string): Manifest | undefined {
  const language = info.trim().split(/\s/, 1)[0].toLowerCase();
  return BUILT_IN.find((plugin) => plugin.fences.includes(language));
}

export function frameUrl(plugin: Manifest): string {
  return `${PLUGIN_ORIGIN}/sandbox/${plugin.entry}`;
}

/**
 * The origin a frame talks to, from the `docdock-host` meta the plugin scheme adds to its document,
 * when it names a plain origin; anything else leaves the frame with no host, so it never answers.
 */
export function hostOrigin(named: string | null | undefined): string | null {
  if (!named) return null;
  try {
    const origin = new URL(named).origin;
    return origin === named && origin !== "null" ? origin : null;
  } catch {
    return null;
  }
}

/** Host to frame: the fence to draw, sent once the frame loads. */
export type HostMessage = { v: typeof CONTRACT; type: "render"; source: string };
/** Frame to host: its content's height whenever it changes, or that it cannot render. */
export type FrameMessage =
  | { v: typeof CONTRACT; type: "size"; height: number }
  | { v: typeof CONTRACT; type: "error" };

const isRecord = (data: unknown): data is Record<string, unknown> =>
  typeof data === "object" && data !== null && !Array.isArray(data);

/** What a frame accepts from its host, rebuilt from known fields; anything else is null. */
export function hostMessage(data: unknown): HostMessage | null {
  if (!isRecord(data) || data.v !== CONTRACT || data.type !== "render") return null;
  if (typeof data.source !== "string" || data.source.length > MAX_SOURCE) return null;
  return { v: CONTRACT, type: "render", source: data.source };
}

/**
 * What the host accepts from a frame, rebuilt from known fields; anything else is null. A drawing
 * taller than `MAX_HEIGHT` would show clipped, so it reads as an error and the code stays.
 */
export function frameMessage(data: unknown): FrameMessage | null {
  if (!isRecord(data) || data.v !== CONTRACT) return null;
  if (data.type === "error") return { v: CONTRACT, type: "error" };
  const height = data.height;
  if (data.type !== "size" || typeof height !== "number" || !Number.isFinite(height) || height < 0)
    return null;
  if (height > MAX_HEIGHT) return { v: CONTRACT, type: "error" };
  return { v: CONTRACT, type: "size", height: Math.ceil(height) };
}
