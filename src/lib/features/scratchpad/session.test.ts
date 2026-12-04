import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { SaveResult } from "../../ipc";
import { createPadSession, switchPadAfterFlush } from "./session";

type Call = {
  pad: number;
  folder: string;
  text: string;
  base: string;
  resolve: (result: SaveResult) => void;
  reject: (error: unknown) => void;
};
function setup() {
  const calls: Call[] = [];
  const save = (pad: number, folder: string, text: string, base: string) =>
    new Promise<SaveResult>((resolve, reject) =>
      calls.push({ pad, folder, text, base, resolve, reject }),
    );
  // Both files can have identical bytes and therefore identical content hashes.
  const a = createPadSession(1, "primary", "shared-base", save);
  const open = vi.fn(async () => ({ text: "same draft", version: "shared-base", created: 0 }));
  return { a, calls, save, open };
}
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it("finishes an in-flight save on A with A's base before opening B", async () => {
  const { a, calls, open } = setup();
  a.saving.edit("first A edit");
  await vi.advanceTimersByTimeAsync(1000);
  a.saving.edit("latest A edit");
  const switching = switchPadAfterFlush(a, 2, open, () => true);
  expect(open).not.toHaveBeenCalled();
  expect(calls[0]).toMatchObject({
    pad: 1,
    folder: "primary",
    text: "first A edit",
    base: "shared-base",
  });
  calls[0].resolve({ status: "saved", version: "first-A-save" });
  await vi.advanceTimersByTimeAsync(0);
  expect(calls[1]).toMatchObject({ pad: 1, text: "latest A edit", base: "first-A-save" });
  expect(open).not.toHaveBeenCalled();
  calls[1].resolve({ status: "saved", version: "latest-A-save" });
  expect(await switching).toMatchObject({ version: "shared-base" });
  expect(open).toHaveBeenCalledWith(2);
  expect(a.version).toBe("latest-A-save");
});

it("starts B's autosave from B's disk base even when A and B originally matched", async () => {
  const { a, calls, open, save } = setup();
  a.saving.edit("A changed");
  const switching = switchPadAfterFlush(a, 2, open, () => true);
  calls[0].resolve({ status: "saved", version: "A-only-base" });
  const note = await switching;
  if (!note) throw new Error("Expected B to open");
  a.saving.stop();
  const b = createPadSession(2, "primary", note.version, save);
  b.saving.edit("B changed");
  const flushed = b.saving.flush();
  expect(calls[1]).toMatchObject({
    pad: 2,
    folder: "primary",
    text: "B changed",
    base: "shared-base",
  });
  calls[1].resolve({ status: "saved", version: "B-only-base" });
  expect(await flushed).toBe("saved");
  expect(a.version).toBe("A-only-base");
});

it("keeps A's pending text and session when flushing before a switch fails", async () => {
  const { a, calls, open } = setup();
  a.saving.edit("unsaved A");
  const switching = switchPadAfterFlush(a, 2, open, () => true);
  calls[0].reject(new Error("vault unavailable"));
  expect(await switching).toBeNull();
  expect(open).not.toHaveBeenCalled();
  expect(a.saving.unsaved()).toBe("unsaved A");
  expect(a.pad).toBe(1);
  expect(a.version).toBe("shared-base");
});

it("does not open B after a folder change supersedes A's flush", async () => {
  const { a, calls, open } = setup();
  a.saving.edit("A changed");
  let current = true;
  const switching = switchPadAfterFlush(a, 2, open, () => current);
  current = false;
  calls[0].resolve({ status: "saved", version: "A-saved" });
  expect(await switching).toBeNull();
  expect(open).not.toHaveBeenCalled();
});
