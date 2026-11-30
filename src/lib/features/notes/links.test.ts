import { describe, expect, it } from "vitest";
import { movedLinks, notePath, revertedLinks } from "./links";
import { imageUrl } from "./markdown";

describe("movedLinks", () => {
  it("points relative links at the same files from a deeper or shallower folder", () => {
    expect(movedLinks("![](attachments/a.png)", "n.md", "x/y/n.md")).toBe(
      "![](../../attachments/a.png)",
    );
    expect(movedLinks("[o](../other.md)", "x/n.md", "n.md")).toBe("[o](other.md)");
    expect(movedLinks("[o](../b/o.md)", "a/n.md", "b/n.md")).toBe("[o](o.md)");
  });

  it("keeps encoded spaces, angle brackets, titles and fragments", () => {
    expect(movedLinks('![x](my%20pic.png "Title")', "n.md", "a/n.md")).toBe(
      '![x](../my%20pic.png "Title")',
    );
    expect(movedLinks("![x](<my pic.png>)", "n.md", "a/n.md")).toBe("![x](<../my pic.png>)");
    expect(movedLinks("[h](other.md#part)", "n.md", "a/n.md")).toBe("[h](../other.md#part)");
  });

  it("follows reference definitions", () => {
    expect(movedLinks("[x][r]\n\n[r]: img.png 'T'\n", "n.md", "a/n.md")).toBe(
      "[x][r]\n\n[r]: ../img.png 'T'\n",
    );
  });

  it("leaves web, email, anchor, absolute and escaping targets alone", () => {
    const text =
      "[a](https://x.org/p) [b](mailto:a@b.c) [c](#top) [d](www.x.org) [e](/abs.md) [f](../../out.md) [g](C:/x.md)";
    expect(movedLinks(text, "a/n.md", "n.md")).toBe(text);
    expect(movedLinks(text, "n.md", "a/n.md")).toBe(text);
  });

  it("leaves code, the frontmatter, raw HTML and every other byte alone", () => {
    const text =
      '---\r\ntitle: [x](y.md)\r\n---\r\n`[a](b.png)`\r\n\r\n```\r\n![](c.png)\r\n```\r\n<img src="d.png">\r\n\r\n![](e.png)\r\n';
    expect(movedLinks(text, "n.md", "a/n.md")).toBe(text.replace("![](e.png)", "![](../e.png)"));
  });

  it("keeps a moved note's images resolving to the same file", () => {
    const text = "![](attachments/pasted%201.png) ![](../shared/b.png)";
    const moved = movedLinks(text, "a/b/n.md", "c/n.md");
    const sources = (t: string) => [...t.matchAll(/\]\(([^)]+)\)/g)].map((m) => m[1]);
    expect(sources(moved).map((src) => imageUrl(src, "c/n.md"))).toEqual(
      sources(text).map((src) => imageUrl(src, "a/b/n.md")),
    );
  });
});

describe("movedLinks spelling", () => {
  it("keeps each segment as written, so escapes still read the same", () => {
    const cases = ["a%26amp;b.png", "a&amp;b.png", "a%23b.png", "a%3Fb.png", "x/a%2525.png"];
    for (const target of cases)
      expect(movedLinks(`![](${target})`, "n.md", "sub/n.md")).toBe(`![](../${target})`);
  });

  it("encodes the folder names it adds where Markdown or a URL would read them otherwise", () => {
    expect(movedLinks("![](a.png)", "R&D #1 (x)/n.md", "n.md")).toBe(
      "![](R%26D%20%231%20%28x%29/a.png)",
    );
  });

  it("leaves a frontmatter after a byte order mark alone", () => {
    const text = '\uFEFF---\ntitle: "[x](a.md)"\n---\n[y](b.md)\n';
    expect(movedLinks(text, "n.md", "s/n.md")).toBe(text.replace("(b.md)", "(../b.md)"));
  });
});

describe("movedLinks with its folder", () => {
  const folder = { from: "a/b", to: "x/b 2" };

  it("keeps links inside the moved folder, and repoints those through its old name", () => {
    const text = "[c](c.md) ![](attachments/i.png) [d](sub/d.md) [self](../b/c.md)";
    expect(movedLinks(text, "a/b/n.md", "x/b 2/n.md", folder)).toBe(
      "[c](c.md) ![](attachments/i.png) [d](sub/d.md) [self](c.md)",
    );
    expect(movedLinks("[up](../c.md)", "a/b/sub/n.md", "x/b 2/sub/n.md", folder)).toBe(
      "[up](../c.md)",
    );
  });

  it("points links that leave the folder at the same files from its new place", () => {
    const text = "[o](../o.md) ![](../../attachments/i.png) [bb](../bb/n.md)";
    expect(movedLinks(text, "a/b/n.md", "x/b 2/n.md", folder)).toBe(
      "[o](../../a/o.md) ![](../../attachments/i.png) [bb](../../a/bb/n.md)",
    );
  });

  it("matches the folder ignoring case", () => {
    expect(movedLinks("[c](../../B/c.md)", "a/b/sub/n.md", "x/b 2/sub/n.md", folder)).toBe(
      "[c](../c.md)",
    );
  });
});

describe("revertedLinks", () => {
  // Moving back recomputes "./a.png" as "a.png": only the text kept from before spells it as written.
  const before = "![](./a.png) [o](../o.md)";
  const moved = movedLinks(before, "x/n.md", "y/z/n.md");
  const rewrite = { before, after: moved, path: "x/n.md" };

  it("restores the exact text from before the move while the note holds what the move wrote", () => {
    expect(movedLinks(moved, "y/z/n.md", "x/n.md")).not.toBe(before);
    expect(revertedLinks(moved, rewrite, "y/z/n.md", "x/n.md")).toBe(before);
  });

  it("recomputes the links of a note edited since, keeping the edit", () => {
    const edited = `${moved}\nAdded later.`;
    expect(revertedLinks(edited, rewrite, "y/z/n.md", "x/n.md")).toBe(
      "![](a.png) [o](../o.md)\nAdded later.",
    );
  });

  it("points the text from before at the folder's free name when its own was taken", () => {
    const before = "[c](../b/c.md) [o](../o.md)";
    const moved = movedLinks(before, "a/b/n.md", "x/b/n.md", { from: "a/b", to: "x/b" });
    const rewrite = { before, after: moved, path: "a/b/n.md", folder: "a/b" };
    const back = { from: "x/b", to: "a/b 2" };
    expect(revertedLinks(moved, rewrite, "x/b/n.md", "a/b 2/n.md", back)).toBe(
      "[c](c.md) [o](../o.md)",
    );
  });
});

describe("notePath", () => {
  it.each([
    ["next.MD", "a/b/next.MD"],
    ["../../next.md", "next.md"],
    ["../Caf%C3%A9%20%23%25.md#section", "a/Café #%.md"],
    ["./nested/note%2Emd", "a/b/nested/note.md"],
  ])("resolves %s from a nested note", (href, path) => {
    expect(notePath(href, "a/b/source.md")).toBe(path);
  });

  it.each([
    "../../../outside.md",
    "%2e%2e/%2e%2e/%2e%2e/outside.md",
    "/root.md",
    "//host/note.md",
    "https://host/note.md",
    "C%3A/note.md",
    "folder%5Cnote.md",
    "folder%2Fnote.md",
    "note%00.md",
    "bad%FF.md",
    "note.md?query",
    "#note.md",
    "note.md/",
    "note.md/.",
    "file.txt",
  ])("rejects %s as a note destination", (href) => {
    expect(notePath(href, "a/b/source.md")).toBeNull();
  });
});
