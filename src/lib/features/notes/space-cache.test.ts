import { describe, expect, it } from "vitest";
import { SpaceCache } from "./space-cache";

describe("SpaceCache", () => {
  // Catches another folder at the same path, such as the empty folder a locked vault leaves at its
  // mount point, or a space trusted again, being shown the notes of the folder before (0009).
  it("gives nothing for another marker id, and forgets what the space held", () => {
    const cache = new SpaceCache<string>(100);
    cache.put({ space: "a", folderId: "one" }, "notes", 10);
    expect(cache.take({ space: "a", folderId: "two" })).toBeNull();
    expect(cache.take({ space: "a", folderId: "one" })).toBeNull();
  });

  it("drops the least recently left spaces beyond the limit, and keeps none larger than it", () => {
    const cache = new SpaceCache<string>(100);
    cache.put({ space: "a", folderId: "1" }, "a", 40);
    cache.put({ space: "b", folderId: "2" }, "b", 40);
    cache.put({ space: "c", folderId: "3" }, "c", 40);
    cache.put({ space: "d", folderId: "4" }, "d", 101);
    expect(cache.keys().map((key) => key.space)).toEqual(["b", "c"]);
  });
});
