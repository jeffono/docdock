import temml from "temml";

/** Temml builds detached DOM via text nodes, element APIs and CSSOM. Only MathML survives. */
export function renderMath(
  target: HTMLElement,
  { tex, displayMode }: { tex: string; displayMode: boolean },
): boolean {
  if (!tex.trim()) return false;
  const holder = target.ownerDocument.createElement("div");
  try {
    temml.render(tex, holder, {
      displayMode,
      throwOnError: true,
      trust: false,
      maxExpand: 1000,
      maxSize: [30, 30],
    });
  } catch {
    return false;
  }
  for (const node of holder.querySelectorAll("*")) {
    // Temml can emit equation references as HTML links independently of its trust option.
    if (
      node.namespaceURI !== "http://www.w3.org/1998/Math/MathML" ||
      node.localName === "maction" ||
      node.getAttributeNames().some((name) => /^(?:href|xlink:href|src|on)/i.test(name))
    )
      return false;
    node.removeAttribute("style");
    node.removeAttribute("id");
  }
  target.append(...holder.childNodes);
  return true;
}
