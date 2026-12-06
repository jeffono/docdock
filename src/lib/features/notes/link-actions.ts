import type { LinkDestination } from "../../ipc";

type LinkGesture = Pick<MouseEvent, "type" | "button" | "shiftKey" | "ctrlKey" | "altKey">;

/** Accept only explicit web and email URLs, without resolving against a base. */
export function systemLink(href: string): URL | null {
  // Reject control characters and backslashes before the URL parser can normalize them.
  if (!/^(https?:\/\/|mailto:)/i.test(href) || /[\\\p{Cc}]/u.test(href)) return null;
  try {
    return new URL(href);
  } catch {
    return null;
  }
}

/**
 * Which destination a pointer gesture on a link asks for: the preferred one, the other one, or none
 * (not a link activation, left to the page or the editor). Middle-button presses count, so the caller
 * can stop autoscroll; only the release opens.
 */
export function linkAction(event: LinkGesture, reading: boolean): "preferred" | "other" | null {
  const press = event.type === "mousedown";
  if (event.button === 1 && (press || event.type === "auxclick")) return "other";
  if (event.button !== 0 || (!press && event.type !== "click")) return null;
  if (reading) return event.shiftKey || event.ctrlKey ? "other" : "preferred";
  // Alt+click (including with Shift held) is reserved for adding editor cursors.
  if (event.altKey) return null;
  if (event.shiftKey) return "other";
  return event.ctrlKey ? "preferred" : null;
}

/** Where a web or email link opens: email always in its handler, web links where `choice` says. */
export function linkDestination(
  url: URL,
  choice: "preferred" | "other",
  preferred: LinkDestination,
): LinkDestination {
  if (url.protocol === "mailto:") return "system";
  if (choice === "preferred") return preferred;
  return preferred === "system" ? "builtIn" : "system";
}

/** The destinations a link menu offers for `url`, the preferred one first. */
export function menuDestinations(url: URL, preferred: LinkDestination): LinkDestination[] {
  if (url.protocol === "mailto:") return ["system"];
  return preferred === "system" ? ["system", "builtIn"] : ["builtIn", "system"];
}

export function linkMenuKey(event: KeyboardEvent): boolean {
  return (
    event.key === "ContextMenu" ||
    (event.key === "F10" && event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey)
  );
}
