import { describe, expect, it } from "vitest";
import { type EditEvent, type EditState, type Effect, reading, step } from "./edit-state";

/** Runs `events` from `state`, answering the state reached and every effect asked on the way. */
function run(state: EditState, ...events: EditEvent[]) {
  const effects: Effect[] = [];
  for (const event of events) {
    const next = step(state, event);
    state = next.state;
    effects.push(...next.effects);
  }
  return { state, effects };
}

const editing = run(reading, { type: "begin" }, { type: "granted", parked: false }).state;
const conflict = run(editing, { type: "conflict" }).state;
const parked = run(editing, { type: "parked", dirty: true }).state;
const types = (effects: Effect[]) => effects.map((effect) => effect.type);
/** Effects that drop the editor's text or let the window go. */
const losing = ["unmount", "end", "close", "panel"];

describe("post-it edit state", () => {
  // Catches Esc leaving an edit whose save found the note changed, dropping the user's text.
  it("stays in the editor when leaving meets a conflict", () => {
    const { state, effects } = run(
      editing,
      { type: "leave", after: "read" },
      { type: "flushed", result: "conflict" },
      { type: "leave", after: "read" },
    );
    expect(state.mode).toBe("conflict");
    expect(types(effects).filter((type) => losing.includes(type))).toEqual([]);
  });

  // Catches an exit or folder change going on while the post-it still holds unsaved text.
  it("answers a finish during a conflict as not saved", () => {
    const { state, effects } = run(conflict, { type: "finish", request: 4 });
    expect(effects).toEqual([{ type: "answer", request: 4, saved: false }]);
    expect(state.mode).toBe("conflict");
  });

  // Catches a finish answered as saved when its save failed, ending an edit with text unsaved.
  it("answers a finish with its save's outcome", () => {
    const saved = run(
      editing,
      { type: "finish", request: 2 },
      { type: "flushed", result: "saved" },
    );
    expect(saved.effects).toContainEqual({ type: "answer", request: 2, saved: true });
    expect(types(saved.effects)).not.toContain("end");
    const failed = run(
      editing,
      { type: "finish", request: 3 },
      { type: "flushed", result: "error" },
    );
    expect(failed.effects).toContainEqual({ type: "answer", request: 3, saved: false });
    expect(failed.state.mode).toBe("editing");
  });

  // Catches a change on disk overwriting what the user typed and has not saved yet.
  it("never replaces unsaved text with the note on disk", () => {
    expect(run(editing, { type: "disk", dirty: true }).effects).toEqual([]);
    expect(run(editing, { type: "disk", dirty: false }).effects).toEqual([
      { type: "reload", force: false },
    ]);
  });

  // Catches a rename during a conflict either resuming over a real change elsewhere or staying
  // stuck after a spurious one.
  it("resumes a conflict only while the note keeps the version saves are based on", () => {
    const changed = run(conflict, { type: "disk", dirty: true }, { type: "checked", same: false });
    expect(types(changed.effects)).toEqual(["check"]);
    expect(changed.state.mode).toBe("conflict");
    const same = run(conflict, { type: "disk", dirty: true }, { type: "checked", same: true });
    expect(types(same.effects)).toEqual(["check", "resume"]);
    expect(same.state.mode).toBe("editing");
  });

  // Catches a parked post-it saving into a folder that is gone, or dropping its text.
  it("keeps a parked edit's text and never saves it", () => {
    const { state, effects } = run(
      parked,
      { type: "blur" },
      { type: "leave", after: "read" },
      { type: "leave", after: "close" },
      { type: "finish", request: 5 },
      { type: "disk", dirty: true },
    );
    expect(state.mode).toBe("parked");
    expect(types(effects)).toEqual(["answer"]);
    expect(effects[0]).toEqual({ type: "answer", request: 5, saved: false });
  });

  // Catches a parked post-it with nothing to save waiting forever for its folder.
  it("ends a clean parked edit at once", () => {
    const { effects } = run(editing, { type: "parked", dirty: false });
    expect(types(effects)).toEqual(["unmount", "end"]);
  });

  // Catches a close from outside (Alt+F4, the tray) closing a post-it whose save conflicted.
  it("stays open when asked to close during a conflict", () => {
    const { state, effects } = run(conflict, { type: "leave", after: "close" });
    expect(state.mode).toBe("conflict");
    expect(effects).toEqual([]);
    const closing = run(
      editing,
      { type: "leave", after: "close" },
      { type: "flushed", result: "saved" },
    );
    expect(types(closing.effects)).toEqual(["flush", "unmount", "close"]);
  });

  // Catches a vault locking while an edit began mounting the editor with the note's text.
  it("ends an edit granted after its folder went without showing it", () => {
    const { state, effects } = run(
      reading,
      { type: "begin" },
      { type: "parked", dirty: false },
      { type: "granted", parked: true },
    );
    expect(state.mode).toBe("read");
    expect(types(effects)).toEqual(["begin", "end"]);
  });

  // Catches a choice in a conflict that failed to land leaving the editor typing into nothing.
  it("stays in a conflict until the user's choice lands", () => {
    const chosen = run(conflict, { type: "resolve", keep: true });
    expect(chosen.state.mode).toBe("conflict");
    expect(chosen.effects).toEqual([{ type: "keep" }]);
    expect(run(chosen.state, { type: "resolved" }).state.mode).toBe("editing");
  });

  // Catches an exit or folder choice that finishes an edit on its way to the panel opening it there.
  it("drops the panel from a leave that Rust asks to finish", () => {
    const { effects } = run(
      editing,
      { type: "leave", after: "panel" },
      { type: "finish", request: 6 },
      { type: "flushed", result: "saved" },
    );
    expect(types(effects)).toEqual(["flush", "unmount", "answer"]);
  });

  // Catches Esc during a close's save cancelling the close.
  it("keeps a close asked while leaving", () => {
    const { effects } = run(
      editing,
      { type: "leave", after: "close" },
      { type: "leave", after: "read" },
      { type: "leave", after: "panel" },
      { type: "flushed", result: "saved" },
    );
    expect(types(effects)).toEqual(["flush", "unmount", "close"]);
  });
});

for (const event of [
  { type: "leave", after: "read" },
  { type: "finish", request: 7 },
] as const) {
  it(`ignores a blur flush resolving after ${event.type} starts`, () => {
    const leaving = step(editing, event).state;
    const stale = step(leaving, { type: "flushed", result: "saved", leaving: false });
    expect(stale).toEqual({ state: leaving, effects: [] });
    const done = step(stale.state, { type: "flushed", result: "saved", leaving: true });
    expect(done.state.mode).toBe("read");
    expect(types(done.effects)).toContain("unmount");
  });
}
