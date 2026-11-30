import { describe, expect, it } from "vitest";
import { inboundChanges, revertedInbound } from "./inbound";

const referrer = (path: string, text: string) => ({ path, text, version: "v" });

describe("inboundChanges", () => {
  const move = { from: "a/Old.md", to: "b/New.md" };

  it("leaves the notes the move itself took to movedLinks", () => {
    const moved = (path: string) => path === "b/New.md";
    expect(inboundChanges([referrer("b/New.md", "[me](../a/Old.md)")], move, moved)).toEqual([]);
  });

  it("answers only the referrers whose text changes, with the version read", () => {
    const found = [referrer("a/x.md", "[o](Old.md)"), referrer("a/y.md", "Old.md, no link")];
    expect(inboundChanges(found, move, () => false)).toEqual([
      { path: "a/x.md", before: "[o](Old.md)", after: "[o](../b/New.md)", version: "v" },
    ]);
  });
});

describe("revertedInbound", () => {
  const move = { from: "a/Old.md", to: "b/New.md" };
  const rewrite = {
    path: "x.md",
    before: "[o]( a/Old.md )",
    after: "[o]( b/New.md )",
    version: "v",
  };

  it("puts the exact text back while the note still holds what the move wrote", () => {
    expect(revertedInbound(rewrite.after, rewrite, move, "a/Old.md")).toBe(rewrite.before);
  });

  it("points the text from before at the free name Undo took", () => {
    expect(revertedInbound(rewrite.after, rewrite, move, "a/Old 2.md")).toBe("[o]( a/Old%202.md )");
  });

  it("reverses the move in a note edited since, keeping the edit", () => {
    const edited = "Later. [o](b/New.md) [p](b/New.md#part)";
    expect(revertedInbound(edited, rewrite, move, "a/Old.md")).toBe(
      "Later. [o](a/Old.md) [p](a/Old.md#part)",
    );
  });

  it("reverses a folder move below the folder", () => {
    const folder = { from: "a", to: "z/a", folder: true };
    const moved = { path: "x.md", before: "[n](a/n.md)", after: "[n](z/a/n.md)", version: "v" };
    expect(revertedInbound("Edited [n](z/a/n.md)", moved, folder, "a")).toBe("Edited [n](a/n.md)");
  });
});
