import { ensureSyntaxTree } from "@codemirror/language";
import { highlightTree } from "@lezer/highlight";
import { expect, test } from "vitest";
import { codeHighlighter, codeLanguage, codeSpans } from "./code-colors";
import { editorExtensions, editorState } from "./editor";
import { mathText, noteParser, toggleTask } from "./markdown";
import { type Content, type Element, noteModel, noteName, sourceRange } from "./render";

const html = (content: Content[]): string =>
  content
    .map((item) => {
      if (typeof item === "string") return item;
      const attrs = Object.entries(item.attrs ?? {})
        .map(([k, v]) => ` ${k}="${v}"`)
        .join("");
      return `<${item.tag}${attrs}>${html(item.children ?? [])}</${item.tag}>`;
    })
    .join("");

test("local attachments use their allowlisted embed kind and decoded path", () => {
  for (const [filename, kind] of [
    ["sound.M4A", "audio"],
    ["video.webm", "video"],
    ["table.CSV", "csv"],
    ["a%20b.PDF", "pdf"],
  ]) {
    const model = noteModel(`![label](../attachments/${filename})`, "sub/note.md");
    expect(model).toMatchObject([
      {
        tag: "p",
        children: [
          {
            embed: {
              kind,
              path: `attachments/${decodeURIComponent(filename)}`,
              label: "label",
            },
          },
        ],
      },
    ]);
  }
});

test("SVG uses an image and side previews show only the labels of other embeds", () => {
  const source = "![](attachments/map.svg)\n![Recording](attachments/recording.mp3)";
  const preview = html(noteModel(source, "note.md", true));
  expect(preview).toContain('<img src="http://note-asset.localhost/attachments/map.svg"');
  expect(preview).toContain("Recording");
  expect(preview).not.toContain("recording.mp3");
});

test("remote and escaping attachment destinations stay text", () => {
  for (const url of ["https://example.test/remote.mp4", "../outside.pdf", "%2fabsolute.csv"]) {
    expect(html(noteModel(`![label](${url})`, "note.md"))).toBe("<p>label</p>");
  }
});

test("a media line does not take neighboring pictures out of their image grid", () => {
  const source = "![](a.png)\n![](b.svg)\n![](sound.mp3)";
  expect(noteModel(source, "note.md")).toMatchObject([
    {
      attrs: { class: "image-split" },
      children: [{ attrs: { class: "image-grid" } }, { children: [{ embed: { kind: "audio" } }] }],
    },
  ]);
});

test("highlighted code preserves hostile text using only fixed-class spans", async () => {
  await codeLanguage("html")?.load();
  const source = '<script>alert(1)</script><img src=x onerror="alert(1)"> &amp;';
  const model = noteModel(`\x60\x60\x60html\n${source}\n\x60\x60\x60`, "a.md");
  const text = (items: Content[]): string =>
    items
      .map((item) => {
        if (typeof item === "string") return item;
        expect(["pre", "code", "span"]).toContain(item.tag);
        if (item.tag === "span")
          expect(item.attrs).toEqual({
            class: expect.stringMatching(
              /^code-(comment|keyword|string|constant|function|type|tag)$/,
            ),
          });
        else expect(item.attrs).toEqual({});
        return text(item.children ?? []);
      })
      .join("");
  expect(text(model)).toBe(source);
});

test("unknown and unlabeled fences remain plain without interpreting their contents", () => {
  for (const info of ["", "unknown", 'html" onclick="alert(1)', "__proto__"]) {
    expect(
      noteModel(`\x60\x60\x60${info}\n<img src=x onerror=alert(1)>\n\x60\x60\x60`, "a.md"),
    ).toEqual([
      {
        tag: "pre",
        attrs: {},
        children: [{ tag: "code", attrs: {}, children: ["<img src=x onerror=alert(1)>"] }],
      },
    ]);
  }
});

test("editor fences and reading use identical language spans without coloring surrounding Markdown", async () => {
  await codeLanguage("TS extra metadata")?.load();
  const code = 'const count: number = 42; // keep\nconst label = "ok";';
  const prefix = "# Plain heading\n\n\x60\x60\x60ts\n";
  const state = editorState(
    `${prefix}${code}\n\x60\x60\x60`,
    editorExtensions(
      () => {},
      () => {},
      "Note",
    ),
  );
  const tree = ensureSyntaxTree(state, state.doc.length, 1000);
  expect(tree).not.toBeNull();
  const spans: ReturnType<typeof codeSpans> = [];
  if (tree)
    highlightTree(tree, codeHighlighter, (from, to, className) =>
      spans.push({ from: from - prefix.length, to: to - prefix.length, className }),
    );
  const reading = codeSpans(code, "typescript");
  expect(reading.length).toBeGreaterThan(0);
  expect(spans).toEqual(reading);
});

test("untrusted markup stays text and only safe destinations become links or images", () => {
  const out = html(
    noteModel(
      [
        '<script>alert(1)</script><img src=x onerror="alert(1)">',
        "",
        "[a](javascript:alert(1)) [b](https://x.com) [c](other.md) <http://y.z> [d](#sec)",
        "",
        "![e](../../out.png) ![f](https://x.com/a.png) ![g](img/a%20b.png)",
      ].join("\n"),
      "sub/note.md",
    ),
  );
  expect(out).toContain(
    '<p class="raw"><script>alert(1)</script><img src=x onerror="alert(1)"></p>',
  );
  expect(out).toContain(
    '<p>a <a href="https://x.com">b</a> <a href="#" data-note-link="other.md">c</a> <a href="http://y.z">http://y.z</a> <a href="#sec">d</a></p>',
  );
  expect(out).toContain(
    '<p>e f <img src="http://note-asset.localhost/sub/img/a%20b.png" alt="g" loading="lazy" data-image="sub/img/a b.png"></img></p>',
  );
});

test("a single image stays in its paragraph and loads lazily", () => {
  expect(html(noteModel("![River](river.png)", "sub/note.md"))).toBe(
    '<p><img src="http://note-asset.localhost/sub/river.png" alt="River" loading="lazy" data-image="sub/river.png"></img></p>',
  );
});

test.each([" ", "\n", "  \n", "\\\n", " <br> ", "<br />", "&nbsp;"])(
  "local images separated by %j render as thumbnail buttons",
  (separator) => {
    const first = '![River](river.png "Wide view")';
    const second = "![](../img/blue%20sky.png)";
    const third = '![](field.png "")';
    const paragraph = [first, second, third].join(separator);
    expect(html(noteModel(paragraph, "sub/note.md"))).toBe(
      '<div class="image-grid">' +
        '<button type="button" class="image-thumb" data-image="sub/river.png" aria-label="River">' +
        '<img src="http://note-asset.localhost/sub/river.png" alt="River" loading="lazy" data-image="sub/river.png" title="Wide view"></img></button>' +
        '<button type="button" class="image-thumb" data-image="img/blue sky.png" aria-label="blue sky.png">' +
        '<img src="http://note-asset.localhost/img/blue%20sky.png" alt="" loading="lazy" data-image="img/blue sky.png"></img></button>' +
        '<button type="button" class="image-thumb" data-image="sub/field.png" aria-label="field.png">' +
        '<img src="http://note-asset.localhost/sub/field.png" alt="" loading="lazy" data-image="sub/field.png" title=""></img></button>' +
        "</div>",
    );
  },
);

test("image grid and thumbnail source ranges point into the original note", () => {
  const prefix = "---\ntags: [photos]\n---\n\n";
  const first = "![](river.png)<br />";
  const second = "![](field.png)";
  const source = prefix + first + second;
  const grid = noteModel(source, "sub/note.md")[1] as Element;
  const thumb = grid.children?.[1] as Element;
  const range = { from: prefix.length + first.length, to: source.length };
  expect(sourceRange(grid)).toEqual({ from: prefix.length, to: source.length });
  expect(sourceRange(thumb)).toEqual(range);
  expect(sourceRange(thumb.children?.[0] as Element)).toEqual(range);
});

test.each([
  ["captions", "captions"],
  ["![Remote](https://example.com/remote.png)", "Remote"],
  ["![](../../outside.png)", ""],
  ["[![Linked](local.png)](javascript:alert)", 'alt="Linked"'],
  ['<br onclick="alert(1)">', '<br onclick="alert(1)">'],
])("images next to %s stay in a regular paragraph", (middle, visible) => {
  const rendered = html(noteModel(`![](a.png) ${middle} ![](b.png)`, "sub/note.md"));
  expect(rendered).toMatch(/^<p>.*<\/p>$/);
  expect(rendered).toContain(visible);
  expect(rendered).not.toContain("image-grid");
});

test.each(["img/a.png", "https://x.com/b.png"])(
  "content without a note path shows only the alt text for %s",
  (path) => expect(html(noteModel(`![image](${path})`, null))).toBe("<p>image</p>"),
);

test("alerts follow the GFM marker rule", () => {
  const out = html(noteModel("> [!warning]\n> Careful.\n\n> [!NOTE] Title\n> Plain.", "a.md"));
  expect(out).toBe(
    '<blockquote class="markdown-alert-warning"><p>Careful.</p></blockquote>' +
      "<blockquote><p>[!NOTE] Title\nPlain.</p></blockquote>",
  );
});

test("footnotes link only when defined", () => {
  const out = html(noteModel("Text[^1] and [^missing].\n\n[^1]: The **note**.", "a.md"));
  expect(out).toContain('<p>Text<a class="footnote-ref" href="#fn-1">1</a> and [^missing].</p>');
  expect(out).toContain(
    '<div class="footnote" id="note-fn-1"><span class="footnote-label">1</span> The <strong>note</strong>.</div>',
  );
});

test("the task offset points past frontmatter and quote prefixes into the original note", () => {
  const source = "---\r\ntitle: Test\n---\r\n\r> [!NOTE]-\r\n> - [ ] task\n";
  const note = noteModel(source, "a.md");
  const detail = note[1] as Element;
  expect(detail.attrs?.open).toBe(false);
  expect(detail.children?.[0]).toMatchObject({ tag: "summary", children: ["NOTE"] });
  const list = detail.children?.[1] as Element;
  const item = list.children?.[0] as Element;
  const task = item.children?.[0] as Element;
  expect(task.tag).toBe("input");
  expect(toggleTask(source, sourceRange(task)?.from ?? -1)).toBe(source.replace("[ ]", "[x]"));
});

test("only a fold marker takes a callout title", () => {
  expect(noteModel("> [!TIP]+ Read me\n> body", "a.md")[0]).toMatchObject({
    tag: "details",
    children: [{ tag: "summary", children: ["Read me"] }, { tag: "p" }],
  });
  expect(noteModel("> [!TIP] Read me\n> body", "a.md")[0]).toMatchObject({ tag: "blockquote" });
});

test.each(["$5 and $10", "$5 and$10", "$ x$", "$x $", String.raw`\$x$`])(
  "dollars in %s remain ordinary text",
  (source) => expect(noteParser.parse(source).toString()).not.toContain("InlineMath"),
);

test("an equation in a quote excludes the Markdown container marks", () => {
  const source = String.raw`> $$
> x^2
> + \frac{1}{2}
> $$`;
  const math = noteParser.parse(source).topNode.getChild("Blockquote")?.getChild("DisplayMath");
  expect(math && mathText(math, (from, to) => source.slice(from, to)).trim()).toBe(
    String.raw`x^2
+ \frac{1}{2}`,
  );
});

test("an unclosed math fence in a nested list leaves sibling tasks intact", () => {
  const source = "- a\n  - b\n    $$\n    x\n  - [ ] c\n- [ ] d";
  const tasks: string[] = [];
  noteParser.parse(source).iterate({
    enter(node) {
      if (node.name === "Task") tasks.push(source.slice(node.from, node.to));
    },
  });
  expect(tasks).toEqual(["[ ] c", "[ ] d"]);
});

test("highlight keeps hostile markup as text in the reading model", () => {
  const mark = '<img src=x onerror="alert(1)">';
  expect(noteModel(`==${mark}==`, "a.md")).toEqual([
    { tag: "p", attrs: {}, children: [{ tag: "mark", attrs: {}, children: [mark] }] },
  ]);
});

test("math keeps hostile markup as text in the reading model", () => {
  const formula = String.raw`$\text{<script>alert(1)</script>}$`;
  expect(noteModel(formula, "a.md")).toEqual([
    { tag: "p", attrs: {}, children: [{ tag: "span", attrs: {}, children: [formula] }] },
  ]);
});

test("frontmatter becomes the header and is never rendered as Markdown", () => {
  const out = html(noteModel("---\r\ntitle: Hi\r\ntags: [a, b]\r\n---\r\n# Body", "a.md"));
  expect(out).toBe(
    '<header class="note-header"><h1>Hi</h1><div class="tags"><span>a</span><span>b</span></div></header><h1>Body</h1>',
  );
});

test("adversarial and edge input renders without hanging, crashing or losing text", () => {
  const started = performance.now();
  noteModel("[^".repeat(32000), "a.md");
  expect(performance.now() - started).toBeLessThan(2000);
  expect(html(noteModel(`${"> ".repeat(3000)}x`, "a.md"))).toContain("x");
  expect(html(noteModel("Text[^a].\n\n[^a]: hello\ncontinued", "a.md"))).toContain(
    '<div class="footnote" id="note-fn-a"><span class="footnote-label">a</span> hello\ncontinued</div>',
  );
  expect(html(noteModel("  ```\n > literal\n  ```\n\n> ```\n>  two\n> ```", "a.md"))).toBe(
    "<pre><code>> literal</code></pre><blockquote><pre><code> two</code></pre></blockquote>",
  );
  expect(
    html(noteModel("[x](https://e.com/?a=1&amp;b=2) [y][]\n\n[y]: https://y.com", "a.md")),
  ).toBe('<p><a href="https://e.com/?a=1&b=2">x</a> <a href="https://y.com">y</a></p>');
  expect(html(noteModel("![i](a&#32;b.png)", "a.md"))).toContain(
    'src="http://note-asset.localhost/a%20b.png"',
  );
});

// Bug: an untitled note left with text would keep its Untitled name, or take markup as its name.
test("an untitled note is named by its frontmatter title, else its top heading, else its first words", () => {
  expect(noteName("---\ntitle: 'Plan: Q3'\n---\n# Other")).toEqual({
    title: "Plan: Q3",
    frontmatter: true,
  });
  expect(noteName("---\ntags: [a]\n---\n\n# **Bold** idea\n\ntext")).toEqual({
    title: "Bold idea",
    frontmatter: false,
  });
  expect(noteName("Intro\n\n# Later")?.title).toBe("Intro Later");
  expect(noteName("- one\n- [two](https://e.com)\n\n> three")?.title).toBe("one two three");
});

test("an untitled note's name from its words is cut at a word near 30 characters", () => {
  const long = "word ".repeat(30);
  expect(noteName(long)?.title).toBe("word ".repeat(6).trim());
  expect(noteName("x".repeat(80))?.title).toBe("x".repeat(30));
  // Bug: a cut through an emoji left half of it, which Rust rejects as a path.
  expect(noteName(`${"a".repeat(29)}😀xx`)?.title).toBe(`${"a".repeat(29)}😀`);
  expect(noteName("---\ntags: [a]\n---\n\n![](a.png)\n")).toBeNull();
});

test("thumbnail labels do not name the note or hide its first heading", () => {
  const images = "![River](river.png)\n![](field.png)";
  expect(noteName(images)).toBeNull();
  expect(noteName(`${images}\n\n# Weekend walk\n\nSunny day`)?.title).toBe("Weekend walk");
});

// Text written between images splits their grid instead of turning every image back to full size.
test("text between image lines splits a grid, and a lone image stays in its text", () => {
  const model = noteModel(
    "![](a.png)\n![](b.png)\nBetween\n![](c.png)\n![](d.png)\n\n![](e.png)\n![](f.png)\nAfter\n![](g.png)",
    "note.md",
  );
  const kinds = (element: Content) =>
    typeof element === "string"
      ? "text"
      : (element.children ?? []).map((child) =>
          typeof child === "string" ? "text" : (child.attrs?.class ?? child.tag),
        );
  expect(kinds(model[0])).toEqual(["image-grid", "p", "image-grid"]);
  expect(kinds(model[1])).toEqual(["image-grid", "p"]);
  expect(html([model[1]])).toContain("After");
  expect(html([model[1]])).toContain("g.png");
});
