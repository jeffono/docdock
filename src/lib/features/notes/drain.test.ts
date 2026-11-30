import { describe, expect, it } from "vitest";
import { createWork } from "./drain";

const later = () => {
  let settle = (_: unknown) => {};
  let fail = (_: unknown) => {};
  const promise = new Promise((resolve, reject) => {
    settle = resolve;
    fail = reject;
  });
  return { promise, settle, fail };
};

describe("createWork", () => {
  it("drains only once running work, and work it started, settled", async () => {
    const work = createWork();
    const first = later();
    const second = later();
    let drained = false;
    void work.run(async () => {
      await first.promise;
      void work.run(() => second.promise);
    });
    const draining = work.drain().then(() => {
      drained = true;
    });
    first.settle(undefined);
    await Promise.resolve();
    await Promise.resolve();
    expect(drained).toBe(false);
    second.fail(new Error("refused"));
    await draining;
    expect(drained).toBe(true);
  });

  it("drains at once with nothing running", async () => {
    await createWork().drain();
  });
});
