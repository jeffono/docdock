import { describe, expect, it } from "vitest";
import { inboundLinks, movedLinks, notePath, revertedLinks } from "./links";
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

describe("inboundLinks", () => {
  const rename = [{ from: "a.md", to: "b.md" }];

  it("follows a rename in the same folder", () => {
    expect(inboundLinks("[a](a.md)", "n.md", rename)).toBe("[a](b.md)");
  });

  it("points at a note moved to another depth from the linking note's folder", () => {
    expect(inboundLinks("[a](../a.md)", "x/n.md", [{ from: "a.md", to: "p/q/a.md" }])).toBe(
      "[a](../p/q/a.md)",
    );
    expect(inboundLinks("[a](y/a.md)", "x/n.md", [{ from: "x/y/a.md", to: "a.md" }])).toBe(
      "[a](../a.md)",
    );
  });

  it("follows a folder move to notes and images anywhere below it", () => {
    const move = [{ from: "sub", to: "arch/sub 2", folder: true }];
    expect(
      inboundLinks("[d](../sub/deep/d.md) ![](../sub/attachments/i.png)", "o/n.md", move),
    ).toBe("[d](../arch/sub%202/deep/d.md) ![](../arch/sub%202/attachments/i.png)");
  });

  it("keeps the encoding of names the move kept and encodes new ones", () => {
    expect(inboundLinks("[c](Caf%C3%A9.md)", "n.md", [{ from: "Café.md", to: "x/Café.md" }])).toBe(
      "[c](x/Caf%C3%A9.md)",
    );
    expect(
      inboundLinks("[m](my%20note.md)", "n.md", [{ from: "my note.md", to: "my #2.md" }]),
    ).toBe("[m](my%20%232.md)");
  });

  it("keeps angle brackets", () => {
    expect(
      inboundLinks("[m](<my note.md>)", "n.md", [{ from: "my note.md", to: "s/my note.md" }]),
    ).toBe("[m](<s/my note.md>)");
  });

  it("keeps fragments and titles, in reference definitions too", () => {
    expect(inboundLinks("[a](a.md#part \"T\")\n\n[r]: a.md 'U'\n", "n.md", rename)).toBe(
      "[a](b.md#part \"T\")\n\n[r]: b.md 'U'\n",
    );
  });

  it("matches moves ignoring case", () => {
    expect(inboundLinks("[a](A.MD)", "n.md", rename)).toBe("[a](b.md)");
    expect(inboundLinks("[x](SUB/x.md)", "n.md", [{ from: "sub", to: "Sub2", folder: true }])).toBe(
      "[x](Sub2/x.md)",
    );
  });

  it("returns the same text when no destination resolves to a moved path", () => {
    const text = "[o](other.md) [p](a.md.bak) [q](sub/a.md) [w](subway/x.md)";
    const moves = [...rename, { from: "sub", to: "s", folder: true }];
    expect(inboundLinks(text, "x/n.md", moves)).toBe(text);
    expect(inboundLinks("[w](subway/x.md)", "n.md", moves)).toBe("[w](subway/x.md)");
  });

  it("leaves web, absolute, anchor, code, frontmatter and raw HTML links alone", () => {
    const text =
      '﻿---\r\nsee: [f](a.md)\r\n---\r\n[w](https://x.org/a.md) [s](/a.md) [h](#a.md) `[c](a.md)`\r\n\r\n```\r\n[e](a.md)\r\n```\r\n<a href="a.md">x</a>\r\n';
    expect(inboundLinks(text, "n.md", rename)).toBe(text);
  });

  it("follows a note named like a web address, as the reader does", () => {
    expect(inboundLinks("[w](www.x.md)", "n.md", [{ from: "www.x.md", to: "s/www.x.md" }])).toBe(
      "[w](s/www.x.md)",
    );
  });

  it("leaves a link with an encoded slash, which the reader does not follow as a note", () => {
    const text = "[s](sub%2Fa.md)";
    expect(inboundLinks(text, "n.md", [{ from: "sub", to: "s", folder: true }])).toBe(text);
  });

  it("leaves a link the reader opens as a web address", () => {
    const text = "[site](www.example.com/docs)";
    const move = [{ from: "www.example.com", to: "w", folder: true }];
    expect(inboundLinks(text, "n.md", move)).toBe(text);
  });

  it("follows an image with an encoded slash where the reader finds it", () => {
    expect(
      inboundLinks("![](sub%2Ffoto.png)", "n.md", [{ from: "sub", to: "s", folder: true }]),
    ).toBe("![](s/foto.png)");
  });

  it("reads a reference definition as an image where imagePath resolves it", () => {
    const move = [{ from: "sub", to: "s", folder: true }];
    expect(inboundLinks("![i][r]\n\n[r]: sub%2Ffoto.png\n", "n.md", move)).toBe(
      "![i][r]\n\n[r]: s/foto.png\n",
    );
    expect(inboundLinks("[a][r]\n\n[r]: sub/a.md#x\n", "n.md", move)).toBe(
      "[a][r]\n\n[r]: s/a.md#x\n",
    );
  });

  it("gives the text back when undone with the moves reversed", () => {
    const text =
      "[a](../a.md#x) ![](../sub/attachments/p%20q.png)\r\n\r\n[r]: <../sub/deep/d.md> 'T'\r\n";
    const moves = [
      { from: "a.md", to: "z/Á.md" },
      { from: "sub", to: "x/sub", folder: true },
    ];
    const back = moves.map(({ from, to, folder }) => ({ from: to, to: from, folder })).reverse();
    const moved = inboundLinks(text, "o/n.md", moves);
    expect(moved).not.toBe(text);
    expect(inboundLinks(moved, "o/n.md", back)).toBe(text);
  });
});
