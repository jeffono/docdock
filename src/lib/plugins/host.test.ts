import { expect, test } from "vitest";
import { fenceRenderer } from "./contract";
import { firstFrames } from "./host";

// Catches a note with thousands of short fences starting a renderer for each, all at once.
test("a note frames only its first fences and keeps the rest as code", () => {
  const plugin = fenceRenderer("mermaid");
  if (!plugin) throw new Error("no Mermaid plugin");
  const framed = { id: "frame" } as unknown as HTMLElement;
  const frame = firstFrames(2, () => framed);
  const blocks = Array.from({ length: 4 }, (_, id) => ({ id }) as unknown as HTMLElement);
  const out = blocks.map((block) => frame(plugin, "graph TD", block));
  expect(out).toEqual([framed, framed, blocks[2], blocks[3]]);
});
