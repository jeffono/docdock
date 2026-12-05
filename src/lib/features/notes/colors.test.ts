import { describe, expect, it } from "vitest";
import { closingBracket, counterpart, htmlColor, spanAttributes } from "./colors";
import { noteParser } from "./markdown";

/** The colored nodes in `text`, as `name:text`. */
function spans(text: string) {
  const out: string[] = [];
  noteParser.parse(text).iterate({
    enter(node) {
      if (node.name === "ColorSpan" || node.name === "HtmlColor")
        out.push(`${node.name}:${text.slice(node.from, node.to)}`);
    },
  });
  return out;
}

/** The names of the nodes inside the first colored span of `text`. */
function inside(text: string) {
  const names: string[] = [];
  const node = noteParser.parse(text).topNode.firstChild?.firstChild;
  for (let child = node?.firstChild; child; child = child.nextSibling) names.push(child.name);
  return names;
}

describe("color spans", () => {
  it("reads text and background classes", () => {
    expect(spanAttributes("{.red .bg-yellow} after")).toEqual({
      colors: { text: "red", background: "yellow" },
      length: 17,
    });
  });

  // Catches Pandoc attributes the decision leaves as written turning into colors.
  it("is not a color span with any other attribute", () => {
    expect(spanAttributes("{#id .red}")).toBeNull();
    expect(spanAttributes("{.red key=value}")).toBeNull();
    expect(spanAttributes("{.red .blue}")).toBeNull();
    expect(spanAttributes("{.Red}")).toBeNull();
    expect(spanAttributes("{}")).toBeNull();
  });

  it("parses a span with links and emphasis inside", () => {
    const text = "Say [**bold** and [a link](https://x.test)]{.red} now";
    expect(spans(text)).toEqual(["ColorSpan:[**bold** and [a link](https://x.test)]{.red}"]);
    expect(inside(text)).toEqual(["ColorMark", "StrongEmphasis", "Link", "ColorMark"]);
  });

  // Catches an escaped or code bracket closing the span early.
  it("skips escaped brackets and code spans when closing", () => {
    expect(closingBracket("[a \\] `]` b]{.red}")).toBe(11);
  });

  // Catches a shorter backtick run inside a longer one closing the code span early.
  it("closes code spans only with a run of the same length", () => {
    const text = "[a `foo``` ]{.red} bar` end]{.blue}";
    expect(spans(text)).toEqual([`ColorSpan:${text}`]);
  });

  // Catches a bracket in an inner link's destination unbalancing the span.
  it("skips an inner link's destination", () => {
    const text = "[a [link](https://x.test/[) b]{.red}";
    expect(spans(text)).toEqual([`ColorSpan:${text}`]);
  });

  it("leaves a link and a plain bracket alone", () => {
    expect(spans("[link](https://x.test) and [text] {.red}")).toEqual([]);
  });

  // Catches footnote references `[^1]` turning into spans when followed by attributes.
  it("leaves footnote references to footnotes", () => {
    expect(spans("[^1]{.red}")).toEqual([]);
  });
});

describe("Obsidian HTML colors", () => {
  it("reads the exact span and mark forms", () => {
    expect(spans('a <span style="color:#FF0000">red</span> b')).toEqual([
      'HtmlColor:<span style="color:#FF0000">red</span>',
    ]);
    expect(htmlColor('<mark style="background:#ff0">x</mark>')?.colors).toEqual({
      background: "#ff0",
    });
  });

  it("closes at the matching tag when nested", () => {
    const text = '<mark style="background:#ff0"><mark>a</mark> b</mark> c';
    expect(htmlColor(text)?.end).toBe(text.indexOf(" c"));
  });

  // Catches general inline HTML, which stays inert, becoming styled.
  it("leaves any other style or tag as written", () => {
    expect(htmlColor('<span style="color:red">x</span>')).toBeNull();
    expect(htmlColor('<span style="color:#f00; font-size:40px">x</span>')).toBeNull();
    expect(htmlColor('<span class="x" style="color:#f00">x</span>')).toBeNull();
    expect(htmlColor('<span style="color:#f00">never closed')).toBeNull();
  });
});

describe("counterpart", () => {
  const hue = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
    return Math.atan2(Math.sqrt(3) * (g - b), 2 * r - g - b);
  };

  // Catches the derived color going the wrong way, or drifting to another hue.
  it("turns a dark text color light and a light one dark, keeping its hue", () => {
    const light = counterpart("#0969da");
    expect(light).toMatch(/^#[0-9a-f]{6}$/);
    expect(Number.parseInt(light.slice(1, 3), 16)).toBeGreaterThan(0x60);
    expect(Math.abs(hue(light) - hue("#0969da"))).toBeLessThan(0.15);
    expect(Number.parseInt(counterpart("#79c0ff").slice(5, 7), 16)).toBeLessThan(0xd0);
  });

  // Catches out-of-gamut channels producing invalid hex values.
  it("gives a valid color for the extremes", () => {
    for (const color of ["#000000", "#ffffff", "#ff0000", "#00ff00"])
      expect(counterpart(color)).toMatch(/^#[0-9a-f]{6}$/);
  });
});

describe("rendering color spans", () => {
  // Catches spaces at a span's edges being trimmed as if they were a paragraph's.
  it("keeps the spaces inside a span", async () => {
    const { noteModel } = await import("./render");
    const text = (items: unknown[]): string =>
      items
        .map((item) =>
          typeof item === "string" ? item : text((item as { children?: unknown[] }).children ?? []),
        )
        .join("");
    expect(text(noteModel("[hello ]{.red}world", null))).toBe("hello world");
  });
});
