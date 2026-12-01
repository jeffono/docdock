import { expect, test } from "vitest";
import { imagePath, imageUrl, retitle, toggleTask } from "./markdown";

test("a task only changes its marker in the original text", () => {
  const before = "\uFEFF---\r\ntitle: Café 📌\n---\r\n\r> - [ ] retain [x]\n> - [X] next\r\n";
  const normalized = before.replace(/\r\n?/g, "\n");
  const first = normalized.indexOf("[ ]");
  const second = normalized.indexOf("[X]");
  expect(toggleTask(before, first)).toBe(before.replace("[ ]", "[x]"));
  expect(toggleTask(before, second)).toBe(before.replace("[X]", "[ ]"));
  expect(toggleTask(before, first + 1)).toBeNull();
});

test("image paths expose the decoded vault-relative filename", () => {
  expect(imagePath("../img//./a%20%23%2520.png", "sub/note.md")).toBe("img/a #%20.png");
  expect(imagePath("..", "sub/note.md")).toBeNull();
});

test("editor image paths follow Rust decoding, traversal and encoding rules", () => {
  expect(imageUrl("../images/a%20b!'().png", "sub/note.md")).toBe(
    "http://note-asset.localhost/images/a%20b%21%27%28%29.png",
  );
  expect(imageUrl("100%.png", "note.md")).toBe("http://note-asset.localhost/100%25.png");
  expect(
    imageUrl("attachments/Page%20%28%2520%29%20%26%20fragment%20%231.png", "sub/note.md"),
  ).toBe(
    "http://note-asset.localhost/sub/attachments/Page%20%28%2520%29%20%26%20fragment%20%231.png",
  );
  expect(imageUrl("%252e%252e/x.png", "note.md")).toBe(
    "http://note-asset.localhost/%252e%252e/x.png",
  );
  for (const src of [
    "../../x.png",
    "%2e%2e/x.png",
    "%2Fabsolute.png",
    "x%3ay.png",
    "a%5cb.png",
    "x%3fq",
    "x.png?q",
    "x.png#f",
    "%FF",
    "https://example.com/x.png",
    "",
  ])
    expect(imageUrl(src, "sub/note.md")).toBe(
      src === "%2e%2e/x.png" ? "http://note-asset.localhost/x.png" : null,
    );
});

test("retitle changes only the title line and keeps its terminator", () => {
  const text = "---\r\ntags: [a]\r\ntitle: Old # note\r\n---\r\ntitle: body\r\n";
  expect(retitle(text, "New")).toBe("---\r\ntags: [a]\r\ntitle: New\r\n---\r\ntitle: body\r\n");
});

test("retitle quotes a title that would read back differently or as another type", () => {
  const text = "---\ntitle: Old\n---\n";
  expect(retitle(text, "A: b # c")).toBe('---\ntitle: "A: b # c"\n---\n');
  expect(retitle(text, "2024")).toBe('---\ntitle: "2024"\n---\n');
});

// Bug: a title the file name cannot hold ("Plano: Q3", or a taken name) would be lost.
test("retitle can create the title, in the block or in a new one, keeping line endings", () => {
  expect(retitle("Body\r\n", "Plano: Q3", true)).toBe(
    '---\r\ntitle: "Plano: Q3"\r\n---\r\nBody\r\n',
  );
  expect(retitle("", "A", true)).toBe("---\ntitle: A\n---\n");
  expect(retitle("---\r\ntags: [a]\r\n---\r\n", "A", true)).toBe(
    "---\r\ntitle: A\r\ntags: [a]\r\n---\r\n",
  );
  expect(retitle("---\ntitle: Plano: Q3\n---\n", "Plano: Q3", true)).toBe(
    '---\ntitle: "Plano: Q3"\n---\n',
  );
});

// Bug: replacing only the `title:` line left a list or block scalar under the new value.
test("retitle replaces a whole structured title and keeps a byte order mark first", () => {
  expect(retitle("---\ntitle:\n  - Old\n  - Two\n\ntags: [a]\n---\n", "A", true)).toBe(
    "---\ntitle: A\n\ntags: [a]\n---\n",
  );
  expect(retitle("---\r\ntitle: |\r\n  Old\r\n---\r\n", "A", true)).toBe(
    "---\r\ntitle: A\r\n---\r\n",
  );
  expect(retitle("﻿Body", "A", true)).toBe("﻿---\ntitle: A\n---\nBody");
});

test("retitle leaves notes whose card shows the file name", () => {
  expect(retitle("# Heading\n", "New")).toBeNull();
  expect(retitle("---\ntitle: [list]\n---\n", "New")).toBeNull();
});
