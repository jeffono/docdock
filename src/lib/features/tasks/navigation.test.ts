import { describe, expect, it } from "vitest";
import { jumpGroup, navigateTasks, reconcileTaskSelection, type TaskRow } from "./navigation";

const rows: TaskRow[] = [
  { id: "a", group: "a", kind: "group" },
  { id: "a:1", taskId: "1", group: "a", kind: "task" },
  { id: "a:2", taskId: "2", group: "a", kind: "task" },
  { id: "b", group: "b", kind: "group" },
  { id: "b:3", taskId: "3", group: "b", kind: "task" },
];
const navigate = (index: number, key: string) => navigateTasks(rows, index, key, new Set(), 2);

describe("task tree navigation", () => {
  it("moves through tasks and group headers without skipping a boundary", () => {
    expect(navigate(2, "ArrowDown")).toEqual({ index: 3 });
    expect(navigate(3, "ArrowUp")).toEqual({ index: 2 });
  });
  it("returns to quick-add above the first row or on Escape", () => {
    expect(navigate(0, "ArrowUp")).toEqual({ index: -1 });
    expect(navigate(4, "Escape")).toEqual({ index: -1 });
  });
  it("stops at the final row", () => {
    expect(navigate(4, "ArrowDown")).toEqual({ index: 4 });
  });
  it("moves to the first and last visible rows", () => {
    expect(navigate(2, "Home")).toEqual({ index: 0 });
    expect(navigate(2, "End")).toEqual({ index: 4 });
  });
  it("moves a visible page and clamps to its boundaries", () => {
    expect(navigate(1, "PageDown")).toEqual({ index: 3 });
    expect(navigate(1, "PageUp")).toEqual({ index: 0 });
    expect(navigate(3, "PageDown")).toEqual({ index: 4 });
  });
  it("selects the task's own header on Left", () => {
    expect(navigate(4, "ArrowLeft")).toEqual({ index: 3 });
  });
  it("collapses an open header on Left", () => {
    expect(navigate(0, "ArrowLeft")).toEqual({ index: 0, collapse: true });
  });
  it("expands a collapsed header before entering its children", () => {
    const visible = [rows[0], rows[3], rows[4]];
    expect(navigateTasks(visible, 0, "ArrowRight", new Set(["a"]), 2)).toEqual({
      index: 0,
      collapse: false,
    });
    expect(navigate(0, "ArrowRight")).toEqual({ index: 1 });
  });
  it("does not cross into the next group from an empty header", () => {
    expect(navigateTasks([rows[0], rows[3]], 0, "ArrowRight", new Set(), 2)).toEqual({ index: 0 });
  });
  it("handles an empty list without selecting a nonexistent row", () => {
    expect(navigateTasks([], 0, "ArrowDown", new Set(), 2)).toBeNull();
    expect(navigateTasks([], 0, "Escape", new Set(), 2)).toEqual({ index: -1 });
  });
  it("leaves unrecognized shortcuts to their owner", () => {
    expect(navigate(2, "Tab")).toBeNull();
  });
});

describe("task selection after refresh", () => {
  it("keeps the same row when ordering changes", () => {
    expect(reconcileTaskSelection([rows[3], rows[4], ...rows.slice(0, 3)], rows[2], 2)).toBe(4);
  });
  it("follows a completed task into another group", () => {
    const completed = { ...rows[1], id: "done:1", group: "done" };
    expect(
      reconcileTaskSelection(
        [rows[0], rows[2], { id: "done", group: "done", kind: "group" }, completed],
        rows[1],
        1,
      ),
    ).toBe(3);
  });
  it("returns to the parent when the selected task is hidden", () => {
    expect(reconcileTaskSelection([rows[0], rows[3]], rows[2], 2)).toBe(0);
  });
  it("uses a nearby remaining row when the entire group disappears", () => {
    expect(reconcileTaskSelection([rows[3], rows[4]], rows[2], 2)).toBe(1);
  });
  it("clears selection when no rows remain", () => {
    expect(reconcileTaskSelection([], rows[1], 1)).toBe(-1);
  });
});

describe("Ctrl+arrow group jumps", () => {
  it("lands on the first task of the next or previous group, clamped at the ends", () => {
    expect(jumpGroup(rows, 2, 1, new Set())).toBe(4);
    expect(jumpGroup(rows, 4, -1, new Set())).toBe(1);
    expect(jumpGroup(rows, 4, 1, new Set())).toBe(4);
  });
  it("enters an open header's own group and stops on a collapsed header", () => {
    expect(jumpGroup(rows, 0, 1, new Set())).toBe(1);
    const folded: TaskRow[] = [...rows.slice(0, 3), rows[3]];
    expect(jumpGroup(folded, 1, 1, new Set(["b"]))).toBe(3);
  });
});
