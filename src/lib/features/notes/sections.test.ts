import { expect, test } from "vitest";
import { liveKeys, sections } from "./sections";

test("a section contains deeper headings and ends before its next peer or ancestor", () => {
  const text = "# Main\n## First\n### Child\nBody\n\n## Second\nTail\n\n# Next";
  expect(sections(text).map(({ level, from, to }) => [level, text.slice(from, to)])).toEqual([
    [1, "# Main\n## First\n### Child\nBody\n\n## Second\nTail"],
    [2, "## First\n### Child\nBody"],
    [3, "### Child\nBody"],
    [2, "## Second\nTail"],
    [1, "# Next"],
  ]);
});

test("an indented ATX heading starts at its line and drops only its heading markers", () => {
  const text = "  ## Issue\t #42  ###  \n\n  \t";
  expect(sections(text)).toMatchObject([
    {
      level: 2,
      title: "Issue #42",
      from: 0,
      headingTo: text.indexOf("\n"),
      to: text.indexOf("\n"),
    },
  ]);
});

test("a multiline Setext heading includes the underline in its heading range", () => {
  const text = "  First   line\nsecond line\n-----\n\nBody\n";
  expect(sections(text)).toMatchObject([
    {
      level: 2,
      title: "First line second line",
      from: 0,
      headingTo: text.indexOf("\n\n"),
      to: text.lastIndexOf("\n"),
    },
  ]);
});

test.each(["---", "***", "___"])("%s closes every open section and stays outside them", (rule) => {
  const text = `# Parent\n## Child\nBody  \n \t\n  ${rule}\nLoose\n### After`;
  expect(sections(text)).toMatchObject([
    { to: text.indexOf("\n \t") },
    { to: text.indexOf("\n \t") },
    { from: text.indexOf("### After"), key: '["After",0]' },
  ]);
});

test("heading and break syntax inside a code fence stays in the section's content", () => {
  const text = "# Main\n\n```md\n# Code\n---\n```\n\nBody";
  expect(sections(text)).toMatchObject([{ title: "Main", to: text.length }]);
});

test("headings and breaks inside lists and blockquotes stay in the section's content", () => {
  const text = "# Main\n\n- # List\n\n  ---\n\n> # Quote\n> ***\n\nBody";
  expect(sections(text)).toMatchObject([{ title: "Main", to: text.length }]);
});

test("headings in frontmatter are skipped and offsets still refer to the whole note", () => {
  const text = "\uFEFF---\r\n# YAML comment\ntitle: Metadata\r---\r\n# Body\nText";
  expect(sections(text)).toMatchObject([
    {
      title: "Body",
      from: text.indexOf("# Body"),
      headingTo: text.lastIndexOf("\n"),
      to: text.length,
    },
  ]);
});

test("ranges preserve CRLF, LF and lone CR offsets", () => {
  const text = "Intro\r\n\n# One\r\nCafé  \r\n\t\n## Two\rMore\r\n";
  expect(sections(text).map(({ from, headingTo, to }) => [from, headingTo, to])).toEqual([
    [text.indexOf("# One"), text.indexOf("\r\nCafé"), text.lastIndexOf("\r\n")],
    [text.indexOf("## Two"), text.indexOf("\rMore"), text.lastIndexOf("\r\n")],
  ]);
});

test("content before the first heading stays outside any section", () => {
  const text = "Intro\n\n***\n\nMore intro\n\n# One";
  expect(sections(text)).toMatchObject([{ from: text.indexOf("# One") }]);
});

test("inserting a different section before a heading preserves its key", () => {
  const text = "# Parent\n## Keep";
  expect(sections(`# Inserted\n${text}`).at(-1)?.key).toBe(sections(text).at(-1)?.key);
});

test("renaming a sibling preserves the heading's key", () => {
  const key = (sibling: string) => sections(`# Parent\n## ${sibling}\n## Keep`).at(-1)?.key;
  expect(key("Renamed")).toBe(key("Sibling"));
});

test("renaming a heading changes its key", () => {
  expect(sections("# Renamed")[0].key).not.toBe(sections("# Original")[0].key);
});

test("renaming an ancestor changes the heading's key", () => {
  const key = (parent: string) => sections(`# ${parent}\n## Child`)[1].key;
  expect(key("Renamed")).not.toBe(key("Parent"));
});

test("duplicate paths get successive occurrences even across repeated ancestors", () => {
  const text = "# Parent\n## Same\n## Same\n\n***\n\n# Parent\n## Same";
  expect(sections(text).map(({ key }) => JSON.parse(key))).toEqual([
    ["Parent", 0],
    ["Parent", "Same", 0],
    ["Parent", "Same", 1],
    ["Parent", 1],
    ["Parent", "Same", 2],
  ]);
});

test("liveKeys drops keys whose headings are gone and keeps the supplied order", () => {
  const text = "# One\n# Removed\n# Two";
  const [one, removed, two] = sections(text).map(({ key }) => key);
  expect(liveKeys("# One\n# Two", new Set([two, removed, one]))).toEqual([two, one]);
});
