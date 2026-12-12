import { EditorSelection } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { checkImageSize } from "./drop";
import { noteParser } from "./markdown";

function imageAtEdge(line: string, side: -1 | 1): boolean {
  const pos = side === -1 ? line.length : 0;
  const mark = noteParser.parse(line).resolve(pos, side);
  const image = mark.parent;
  if (mark.name !== "LinkMark" || image?.name !== "Image") return false;
  // The third mark opens an inline destination. Reference images lack that mark.
  const destination = image.getChildren("LinkMark")[2];
  return destination !== undefined && line[destination.from] === "(";
}

/** Format attachments using the line fragments immediately before and after the selection. */
export function imageInsertion(before: string, after: string, attachments: readonly string[]) {
  if (!attachments.length) return { insert: "", cursorOffset: 0 };
  const left = before.trimEnd();
  const right = after.trimStart();
  const prefix = left.endsWith(")") && imageAtEdge(left, -1) ? "\n" : "";
  const suffix = right.startsWith("![") && imageAtEdge(right, 1) ? "\n" : "";
  const images = attachments.map((path) => `![](${path})`).join("\n");
  const inserted = prefix + images;
  return { insert: inserted + suffix, cursorOffset: inserted.length };
}

/** The image a paste carries, or nothing: CodeMirror pastes text, even beside an image. */
export function pastedImage(data: DataTransfer | null): File | null {
  if (!data || data.types.includes("text/plain")) return null;
  return (
    Array.from(data.items)
      .find((item) => item.kind === "file")
      ?.getAsFile() ?? null
  );
}

/** The images among dropped files, by type or, without one, by extension. */
export function droppedImages(files: FileList): File[] {
  return Array.from(files).filter(
    (file) =>
      file.type.startsWith("image/") || (!file.type && /\.(gif|jpe?g|png|webp)$/i.test(file.name)),
  );
}

/** Inserts links to `attachments` at `selection`, the one the paste or drop happened at. */
export function insertAttachments(
  editor: EditorView,
  selection: EditorSelection,
  attachments: readonly string[],
) {
  editor.dispatch({ selection });
  const { state } = editor;
  editor.dispatch(
    state.changeByRange(({ from, to }) => {
      const before = state.sliceDoc(state.doc.lineAt(from).from, from);
      const after = state.sliceDoc(to, state.doc.lineAt(to).to);
      const { insert, cursorOffset } = imageInsertion(before, after, attachments);
      return { changes: { from, to, insert }, range: EditorSelection.cursor(from + cursorOffset) };
    }),
  );
}

/**
 * Writes each image through `attach`, in order, while `open` holds: once the editor closes nothing
 * more is written, not even an image whose bytes were being read, since its surface may show
 * another note by then. An image over the size limit fails before it is read. Null when it closed.
 */
export async function writeImages(
  files: readonly File[],
  attach: (bytes: Uint8Array) => Promise<string>,
  open: () => boolean,
): Promise<{ links: string[]; failures: unknown[] } | null> {
  const links: string[] = [];
  const failures: unknown[] = [];
  for (const file of files) {
    try {
      checkImageSize(file);
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (!open()) return null;
      links.push(await attach(bytes));
    } catch (cause) {
      failures.push(cause);
    }
    // What was written stays for the unused images cleanup.
    if (!open()) return null;
  }
  return { links, failures };
}
