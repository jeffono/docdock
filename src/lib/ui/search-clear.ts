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
