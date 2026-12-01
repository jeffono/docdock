import temml from "temml";

const mathNamespace = "http://www.w3.org/1998/Math/MathML";
const mathElements = new Set([
  "math",
  "mi",
  "mn",
  "mo",
  "mtext",
  "mspace",
  "mrow",
  "mfrac",
  "msqrt",
  "mroot",
  "mstyle",
  "mpadded",
  "mphantom",
  "msub",
  "msup",
  "msubsup",
  "munder",
  "mover",
  "munderover",
  "mmultiscripts",
  "mprescripts",
  "none",
  "mtable",
  "mtr",
  "mtd",
  "menclose",
]);
const mathAttributes = new Set([
  "accent",
  "accentunder",
  "columnalign",
  "depth",
  "display",
  "displaystyle",
  "fence",
  "form",
  "height",
  "largeop",
  "linebreak",
  "linethickness",
  "lspace",
  "mathbackground",
  "mathcolor",
  "mathsize",
  "mathvariant",
  "maxsize",
  "minsize",
  "movablelimits",
  "notation",
  "rowspacing",
  "rspace",
  "scriptlevel",
  "separator",
  "stretchy",
  "symmetric",
  "voffset",
  "width",
]);

export function allowedMathElement(namespace: string | null, name: string): boolean {
  return namespace === mathNamespace && mathElements.has(name);
}

export function allowedMathAttribute(name: string): boolean {
  return mathAttributes.has(name);
}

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
    if (!allowedMathElement(node.namespaceURI, node.localName)) return false;
    for (const name of node.getAttributeNames()) {
      if (!allowedMathAttribute(name)) node.removeAttribute(name);
    }
  }
  target.append(...holder.childNodes);
  return true;
}
