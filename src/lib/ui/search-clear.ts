/** Call after any completion/menu has had the chance to consume Escape. */
export function clearsSearch(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "isComposing">,
  text: string,
  escapeClears: boolean | null,
): boolean {
  if (event.isComposing || event.altKey || event.shiftKey || event.metaKey) return false;
  return event.ctrlKey
    ? event.key === "Backspace"
    : event.key === "Escape" && escapeClears === true && text.length > 0;
}

/** Outside the search field, text editing and overlays always keep their keys. */
export function clearsSearchOutsideField(
  event: Parameters<typeof clearsSearch>[0],
  context: { browser: boolean; overlayOpen: boolean; editable: boolean },
): boolean {
  return (
    !context.browser &&
    !context.overlayOpen &&
    !context.editable &&
    event.ctrlKey &&
    clearsSearch(event, "", false)
  );
}

/** Inspect every node so editors inside shadow roots keep word deletion. */
export function searchClearInEditable(event: Event): boolean {
  return event
    .composedPath()
    .some(
      (node) =>
        node instanceof HTMLElement &&
        (node.isContentEditable || node.matches("input, textarea, select, .cm-editor")),
    );
}
