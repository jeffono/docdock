import { beforeEach, describe, expect, it, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  notesFolds: vi.fn<(chosen: number, path: string) => Promise<string[]>>(),
  notesSetFolds: vi.fn<(chosen: number, path: string, keys: string[]) => Promise<void>>(),
}));
vi.mock("../../ipc", () => ipc);

const { cachedFolds, foldChoice, loadFolds, saveFolds } = await import("./fold-store");

const text = "# A\na\n# B\nb";
const A = JSON.stringify(["A", 0]);
const B = JSON.stringify(["B", 0]);

beforeEach(() => {
  ipc.notesFolds.mockReset();
  ipc.notesSetFolds.mockReset().mockResolvedValue();
  foldChoice(-1);
  foldChoice(1);
});

describe("fold store", () => {
  it("writes nothing for a note before its stored set was read", () => {
    saveFolds("note.md", new Set([A]));
    expect(ipc.notesSetFolds).not.toHaveBeenCalled();
  });

  it("forgets one folder's folds when another is chosen", async () => {
    ipc.notesFolds.mockResolvedValue([A]);
    await loadFolds("note.md", text);
    foldChoice(2);
    expect(cachedFolds("note.md").size).toBe(0);
    saveFolds("note.md", new Set([B]));
    expect(ipc.notesSetFolds).not.toHaveBeenCalled();
  });

  it("drops a read answered after a folder switch", async () => {
    let answer: (keys: string[]) => void = () => {};
    ipc.notesFolds.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const loading = loadFolds("note.md", text);
    foldChoice(2);
    answer([A, "gone"]);
    expect((await loading).size).toBe(0);
    expect(ipc.notesSetFolds).not.toHaveBeenCalled();
  });
});
