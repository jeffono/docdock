import { describe, expect, it } from "vitest";
import { dropTargets, moveSection, siblingTarget } from "./section-move";
import { sections } from "./sections";

const note = [
  "Intro.",
  "",
  "# A",
  "",
  "a text",
  "",
  "## A1",
  "",
  "a1 text",
  "",
  "# B",
  "",
  "b text",
  "",
].join("\n");

/** `text` after moving the section titled `title` before the one titled `before` (or the end). */
function move(text: string, title: string, before: string | null) {
  const list = sections(text);
  const index = list.findIndex((section) => section.title === title);
  const target = before === null ? list.length : list.findIndex((s) => s.title === before);
  const change = moveSection(text, list, index, target);
  if (!change) return null;
  const out = text.slice(0, change.from) + change.insert + text.slice(change.to);
  return { out, heading: out.slice(change.heading, change.heading + title.length + 2) };
}

describe("moveSection", () => {
  // Catches subsections or text left behind, or lost, when a section moves.
  it("moves a section with its subsections after the next one", () => {
    expect(move(note, "A", null)?.out).toBe(
      [
        "Intro.",
        "",
        "# B",
        "",
        "b text",
        "",
        "# A",
        "",
        "a text",
        "",
        "## A1",
        "",
        "a1 text",
        "",
      ].join("\n"),
    );
  });

  it("moves the last section before an earlier one, keeping one blank line each side", () => {
    expect(move(note, "B", "A")).toEqual({
      out: [
        "Intro.",
        "",
        "# B",
        "",
        "b text",
        "",
        "# A",
        "",
        "a text",
        "",
        "## A1",
        "",
        "a1 text",
        "",
      ].join("\n"),
      heading: "# B",
    });
  });

  // Catches a subsection moved under another parent losing its level or its text.
  it("moves a subsection to another parent's end, keeping its level", () => {
    expect(move(note, "A1", null)?.out).toBe(
      [
        "Intro.",
        "",
        "# A",
        "",
        "a text",
        "",
        "# B",
        "",
        "b text",
        "",
        "## A1",
        "",
        "a1 text",
        "",
      ].join("\n"),
    );
  });

  // Catches a setext heading joining the paragraph above it when there was no blank line.
  it("separates the moved section from text right above its new place", () => {
    const text = "# A\na\n# B\nb";
    expect(move(text, "B", "A")?.out).toBe("# B\nb\n\n# A\na");
    const tight = "p\n# A\na\n\nB\n===\nb\n";
    expect(move(tight, "B", "A")?.out).toBe("p\n\nB\n===\nb\n\n# A\na\n");
  });

  it("keeps a horizontal rule that closes a section in its place", () => {
    const text = "p\n\n# A\na\n\n---\n\n# B\nb\n";
    expect(move(text, "A", null)?.out).toBe("p\n\n---\n\n# B\nb\n\n# A\na\n");
  });

  // Catches a rule left on the first line opening frontmatter, which hides the sections after it.
  it("refuses a move that leaves a rule at the top of the note", () => {
    expect(move("# A\na\n\n---\n\n# B\nb\n\n---\n\n# C\nc\n", "A", null)).toBeNull();
  });

  // Catches trailing spaces, a hard line break, trimmed from text that does not move.
  it("keeps the spaces ending the lines it does not move", () => {
    expect(move("# A\na  \n\n# B\nb\n", "B", "A")?.out).toBe("# B\nb\n\n# A\na  \n");
    expect(move("# A\na\n\n# B\nb  \n", "A", null)?.out).toBe("# B\nb  \n\n# A\na\n");
  });

  // Catches a section after a rule counted inside the one the rule closed.
  it("treats what follows a rule as outside the section before it", () => {
    const text = "p\n\n# A\na\n\n---\n\n## B\nb\n";
    expect(move(text, "A", null)?.out).toBe("p\n\n---\n\n## B\nb\n\n# A\na\n");
  });

  it("refuses a target inside its own block or where it already is", () => {
    const list = sections(note);
    expect(moveSection(note, list, 0, 1)).toBeNull();
    expect(moveSection(note, list, 0, 2)).toBeNull();
  });
});

describe("dropTargets", () => {
  // Catches a section landing before a deeper heading, which would adopt that heading's siblings.
  it("offers only places before sections of its level or above", () => {
    const list = sections(note);
    expect(dropTargets(list, 2)).toEqual([0]);
    expect(dropTargets(list, 1)).toEqual([0, 3]);
  });
});

describe("siblingTarget", () => {
  it("swaps with the previous or next section of the same parent only", () => {
    const list = sections(note);
    expect(siblingTarget(list, 0, true)).toBe(3);
    expect(siblingTarget(list, 2, false)).toBe(0);
    expect(siblingTarget(list, 1, false)).toBeNull();
    expect(siblingTarget(list, 1, true)).toBeNull();
  });
});
