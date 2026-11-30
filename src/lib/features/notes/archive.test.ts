import { expect, test } from "vitest";
import { archivePath, isArchived, isArchiveFolder, unarchivePath } from "./archive";
import { movedLinks } from "./links";

test("only the root _archived folder counts, ignoring case", () => {
  expect(isArchived("_ARCHIVED/a/n.md")).toBe(true);
  expect(isArchived("_archived.md")).toBe(false);
  expect(isArchived("a/_archived/n.md")).toBe(false);
  expect(isArchived("_archived-old/n.md")).toBe(false);
  expect(isArchiveFolder("_Archived")).toBe(true);
  expect(isArchiveFolder("_archived/a")).toBe(true);
  expect(isArchiveFolder("a/_archived")).toBe(false);
});

test("archiving and unarchiving keep the subfolders", () => {
  expect(archivePath("a/b/n.md", [])).toBe("_archived/a/b/n.md");
  expect(unarchivePath("_archived/a/b/n.md", [])).toBe("a/b/n.md");
  expect(archivePath("n.md", [])).toBe("_archived/n.md");
  expect(unarchivePath("_ARCHIVED/n.md", [])).toBe("n.md");
});

test("archiving follows the archive folder's spelling and takes a free name", () => {
  expect(archivePath("a/n.md", ["_Archived/x.md", "_archived/A/N.md"])).toBe("_Archived/a/n 2.md");
  expect(unarchivePath("_archived/a/n.md", ["a/n.md"])).toBe("a/n 2.md");
  expect(unarchivePath("_archived/_pinned.md", [])).toBe("_pinned 2.md");
});

test("relative links survive an archive and its undo", () => {
  const text = "![m](../attachments/m.png) [o](other.md) [w](https://e.com/x)";
  const archived = archivePath("a/n.md", []);
  const moved = movedLinks(text, "a/n.md", archived);
  expect(moved).toBe("![m](../../attachments/m.png) [o](../../a/other.md) [w](https://e.com/x)");
  expect(movedLinks(moved, archived, unarchivePath(archived, []))).toBe(text);
});
