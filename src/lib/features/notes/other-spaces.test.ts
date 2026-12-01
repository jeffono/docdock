import { describe, expect, it, vi } from "vitest";
import type { OtherNote, OtherSpaces } from "../../ipc";
import { matchOtherSpaces, type OtherMatch, openOtherMatch } from "./other-spaces";

const note = (path: string, text: string | null): OtherNote => ({
  path,
  name: path.replace(/^.*\//, "").replace(/\.md$/, ""),
  modified: 1,
  created: 1,
  text,
});
const SECRET = "the rest of this note must never be kept";
const answer = (): OtherSpaces => ({
  spaces: [
    {
      spaceId: "work",
      spaceName: "Work",
      notes: [
        note(
          "plans/q3.md",
          `---\ntitle: Quarter plan\ntags: [budget]\n---\nThe roadmap ${"x ".repeat(100)}${SECRET}`,
        ),
        note("other.md", "nothing here"),
        note("_archived/old.md", "roadmap from before"),
        note("roadmap.md", null),
      ],
    },
    { spaceId: "home", spaceName: "Home", notes: [note("list.md", "groceries")] },
  ],
  skipped: [{ spaceId: "vault", spaceName: "Vault", reason: "unavailable" }],
});

describe("matchOtherSpaces", () => {
  // Catches a second, drifting set of rules: tags, frontmatter titles, archive and unread notes
  // must match exactly as in the active space.
  it("matches other spaces with the active space's query rules", async () => {
    const results = await matchOtherSpaces(answer(), "roadmap");
    expect(results.groups.map((group) => group.spaceName)).toEqual(["Work"]);
    expect(results.groups[0].matches.map((match) => match.path)).toEqual([
      "roadmap.md",
      "plans/q3.md",
    ]);
    const tagged = await matchOtherSpaces(answer(), "#budget");
    expect(tagged.groups[0].matches.map((match) => [match.path, match.title])).toEqual([
      ["plans/q3.md", "Quarter plan"],
    ]);
    const archived = await matchOtherSpaces(answer(), "is:archived roadmap");
    expect(archived.groups[0].matches.map((match) => match.path)).toEqual(["_archived/old.md"]);
  });

  // Catches the texts of another space staying in memory after a search (0017).
  it("keeps only lightweight matches, never the texts", async () => {
    const results = await matchOtherSpaces(answer(), "roadmap");
    const match = results.groups[0].matches.find((found) => found.path === "plans/q3.md");
    expect(Object.keys(match ?? {}).sort()).toEqual(
      ["modified", "path", "snippet", "spaceId", "spaceName", "title"].sort(),
    );
    expect(JSON.stringify(results)).not.toContain(SECRET);
    expect(results.skipped).toEqual([
      { spaceId: "vault", spaceName: "Vault", reason: "unavailable" },
    ]);
  });
});

describe("openOtherMatch", () => {
  const match: OtherMatch = {
    spaceId: "work",
    spaceName: "Work",
    path: "plans/q3.md",
    title: "Quarter plan",
    snippet: null,
    modified: 1,
  };

  // Catches the note opening in the space before the switch, where its path names another note.
  it("switches to the match's space, then opens the note there", async () => {
    const calls: string[] = [];
    const opened = await openOtherMatch(
      match,
      async (id) => {
        calls.push(`switch ${id}`);
        return true;
      },
      async (path) => {
        calls.push(`open ${path}`);
      },
    );
    expect(opened).toBe(true);
    expect(calls).toEqual(["switch work", "open plans/q3.md"]);
  });

  it("opens nothing when the switch did not happen", async () => {
    const open = vi.fn(async () => {});
    expect(await openOtherMatch(match, async () => false, open)).toBe(false);
    expect(open).not.toHaveBeenCalled();
  });
});
