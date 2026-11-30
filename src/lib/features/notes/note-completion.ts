import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { ensureSyntaxTree } from "@codemirror/language";
import type { SyntaxNode } from "@lezer/common";
import { noteBodyStart } from "./count";
import { noteLink } from "./links";
import { frontmatterEnabled, notePath } from "./live-formatting";

export type LinkChoice = { path: string; title: string };

const normalize = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const excluded = new Set([
  "FencedCode",
  "CodeBlock",
  "InlineCode",
  "URL",
  "Link",
  "Image",
  "Autolink",
  "LinkReference",
]);

export function noteCompletion(choices: () => LinkChoice[]) {
  function complete({ state, pos }: CompletionContext): CompletionResult | null {
    const source = state.facet(notePath);
    if (!source || state.readOnly) return null;
    const line = state.doc.lineAt(pos);
    const before = state.sliceDoc(line.from, pos);
    const match = /(?<![[\\!])\[\[([^[\]]*)$/.exec(before);
    if (!match) return null;
    const from = line.from + match.index;
    if (state.facet(frontmatterEnabled) && from < noteBodyStart(state.doc)) return null;
    const tree = ensureSyntaxTree(state, pos);
    if (!tree) return null;
    for (let node: SyntaxNode | null = tree.resolveInner(from, 1); node; node = node.parent) {
      if (excluded.has(node.name)) return null;
    }
    // CodeMirror may have closed one or both opening brackets.
    const closing = state.sliceDoc(pos, line.to).match(/^\]{1,2}/);
    const query = normalize(match[1].trim());
    const options = choices()
      .filter(
        ({ title, path }) => normalize(title).includes(query) || normalize(path).includes(query),
      )
      .map(({ title, path }) => ({
        label: title,
        detail: path,
        type: "command",
        apply: noteLink(title, source, path),
      }));
    return options.length
      ? {
          from,
          to: pos + (closing?.[0].length ?? 0),
          options,
          filter: false,
          update: (_result, _from, _to, next) => complete(next),
        }
      : null;
  }
  return complete;
}
