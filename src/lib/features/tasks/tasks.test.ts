import { describe, expect, it } from "vitest";
import {
  canComplete,
  completeTask,
  groupBy,
  groupTasks,
  inlineTags,
  parseTasks,
  quickAdd,
  serializeFields,
  updateTask,
} from "./tasks";

describe("parseTasks", () => {
  it("retains bullet indentation, checkbox status and zero-based mixed-ending line numbers", () => {
    const tasks = parseTasks(
      "- Parent\r\n\t12) [X] Finished\n  * [-] Cancelled\r\n+ [ ] Open\n> - [ ] Quoted",
    );
    expect(
      tasks.map(({ line, indent, marker, status, description }) => ({
        line,
        indent,
        marker,
        status,
        description,
      })),
    ).toEqual([
      { line: 1, indent: "\t", marker: "[X]", status: "done", description: "Finished" },
      { line: 2, indent: "  ", marker: "[-]", status: "other", description: "Cancelled" },
      { line: 3, indent: "", marker: "[ ]", status: "open", description: "Open" },
    ]);
  });

  it("ignores leading YAML frontmatter", () => {
    expect(
      parseTasks("---\n- [ ] Metadata\n---\n- [ ] Real").map((task) => task.description),
    ).toEqual(["Real"]);
  });

  it("ignores both fence kinds until a matching fence of sufficient length closes", () => {
    const note =
      "````md\n- [ ] Hidden\n```\n- [ ] Still hidden\n````\n~~~\n- [ ] Also hidden\n```\n~~~\n- [ ] Visible";
    expect(parseTasks(note).map((task) => task.description)).toEqual(["Visible"]);
  });

  it.each(["    ", "\t"])("ignores %j-indented code outside a list", (indent) => {
    expect(
      parseTasks(`Example:\n\n${indent}- [ ] Never run\n- [ ] Real`).map(
        (task) => task.description,
      ),
    ).toEqual(["Real"]);
  });

  it("ignores an indented task after a non-list paragraph ends the preceding list", () => {
    expect(
      parseTasks("- [ ] Real\nExample:\n    - [ ] Code").map((task) => task.description),
    ).toEqual(["Real"]);
  });

  it("keeps nested tasks under task and ordinary list items, including loose lists", () => {
    expect(
      parseTasks("- [ ] Parent\n    - [ ] Child\n1. Ordinary parent\n\n\t- [ ] Nested").map(
        (task) => task.description,
      ),
    ).toEqual(["Parent", "Child", "Nested"]);
  });

  it("ignores code indented four columns beyond a list's content", () => {
    expect(parseTasks("- [ ] Parent\n\n      - [ ] Code").map((task) => task.description)).toEqual([
      "Parent",
    ]);
  });

  it("reads every emoji field including optional variation selectors", () => {
    const [task] = parseTasks(
      "- [ ] Work 🔺️ 🔁️ every monday, friday ➕️ 2024-01-01 🛫️ 2024-01-02 ⏳️ 2024-01-03 📅️ 2024-01-04 ✅️ 2024-01-05",
    );
    expect(task).toMatchObject({
      description: "Work",
      priority: "highest",
      recurrence: "every monday, friday",
      created: "2024-01-01",
      start: "2024-01-02",
      scheduled: "2024-01-03",
      due: "2024-01-04",
      done: "2024-01-05",
    });
  });

  it("keeps invalid dates and prose following a valid date in the description", () => {
    const [task] = parseTasks("- [ ] Text 📅 2023-02-29 ⏳ 2024-02-29 trailing words");
    expect(task.description).toBe("Text 📅 2023-02-29  trailing words");
    expect(task.due).toBeUndefined();
    expect(task.scheduled).toBe("2024-02-29");
  });

  it("reads duplicate fields from the end", () => {
    expect(parseTasks("- [ ] Work 📅 2024-01-01 📅 2024-02-01")[0].due).toBe("2024-02-01");
  });
});

describe("Dataview fields", () => {
  it("round-trips an empty task without leaving a separator behind", () => {
    const done = completeTask("- [ ]", 0, "2024-01-01", "dataview");
    expect(done).toBe("- [x] [completion:: 2024-01-01]");
    expect(completeTask(done ?? "", 0, "2024-01-01")).toBe("- [ ]");
  });

  it("reads matching bracket kinds, all supported keys, and leaves cancellation as text", () => {
    const [task] = parseTasks(
      "- [ ] Work (priority:: highest) [repeat:: every week] (created:: 2024-01-01) [start:: 2024-01-02] (scheduled:: 2024-01-03) [due:: 2024-01-04] (completion:: 2024-01-05) [cancelled:: 2024-01-06]",
    );
    expect(task).toMatchObject({
      format: "dataview",
      priority: "highest",
      recurrence: "every week",
      created: "2024-01-01",
      start: "2024-01-02",
      scheduled: "2024-01-03",
      due: "2024-01-04",
      done: "2024-01-05",
    });
    expect(task.description.trim()).toBe("Work        [cancelled:: 2024-01-06]");
  });

  it("leaves malformed brackets and invalid fields as literal text", () => {
    const source = "Work [due:: 2024-02-30] (start:: 2024-01-01] [priority:: urgent]";
    expect(parseTasks(`- [ ] ${source}`)[0]).toMatchObject({
      description: source,
      format: undefined,
      priority: "none",
    });
  });

  it("uses the first valid field's format and the last duplicate value on mixed lines", () => {
    const [task] = parseTasks(
      "- [ ] Work [due:: 2024-01-01] 🔁 every week (scheduled:: 2024-01-02) 📅 2024-01-03",
    );
    expect(task).toMatchObject({
      format: "dataview",
      recurrence: "every week",
      scheduled: "2024-01-02",
      due: "2024-01-03",
    });
    expect(parseTasks("- [ ] Work ⏫ (due:: 2024-01-01)")[0].format).toBe("emoji");
  });

  it("completes and reopens a CRLF Dataview line without changing any other bytes", () => {
    const source = "before\r\n  2) [ ] Do  this (due:: 2024-03-01)\r\nlast\n";
    const done =
      "before\r\n  2) [x] Do  this (due:: 2024-03-01) [completion:: 2024-02-29]\r\nlast\n";
    expect(completeTask(source, 1, "2024-02-29")).toBe(done);
    expect(completeTask(done, 1, "2024-03-01")).toBe(source);
  });

  it("removes completion dates in both syntaxes when reopening", () => {
    expect(
      completeTask(
        "- [X] Work ✅ 2024-01-01 (completion:: 2024-01-02) [completion:: 2024-01-03]",
        0,
        "2024-01-04",
      ),
    ).toBe("- [ ] Work");
  });

  it("uses the selected format only on a line with no fields", () => {
    expect(completeTask("- [ ] Work", 0, "2024-01-01", "dataview")).toBe(
      "- [x] Work [completion:: 2024-01-01]",
    );
    expect(completeTask("- [ ] Work 📅 2024-01-01", 0, "2024-01-01", "dataview")).toBe(
      "- [x] Work 📅 2024-01-01 ✅ 2024-01-01",
    );
  });

  it("advances Dataview recurrence with date offsets and keeps surrounding bytes", () => {
    const source =
      "before\r\n  3. [ ] Work [repeat:: every month] (created:: 2024-01-01) [start:: 2024-01-29] (due:: 2024-01-31)\r\nlast";
    const result = completeTask(source, 1, "2024-02-01");
    expect(result).toBe(
      "before\r\n  3. [ ] Work [repeat:: every month] [created:: 2024-02-01] [start:: 2024-02-27] [due:: 2024-02-29]\r\n  3. [x] Work [repeat:: every month] (created:: 2024-01-01) [start:: 2024-01-29] (due:: 2024-01-31) [completion:: 2024-02-01]\r\nlast",
    );
  });

  it("preserves unmodelled fields and writes the next occurrence in the first field's format", () => {
    const result = completeTask(
      "- [ ] Work (repeat:: every day) 📅️ 2024-01-01 [cancelled:: 2023-01-01] [custom:: keep]",
      0,
      "2024-01-01",
    );
    expect(result?.split("\n")[0]).toBe(
      "- [ ] Work [cancelled:: 2023-01-01] [custom:: keep] [repeat:: every day] [due:: 2024-01-02]",
    );
  });

  it("serializes every supported field in canonical order with single spaces", () => {
    const fields = {
      priority: "low" as const,
      recurrence: "every week",
      created: "2024-01-01",
      start: "2024-01-02",
      scheduled: "2024-01-03",
      due: "2024-01-04",
      done: "2024-01-05",
    };
    const serialized = serializeFields(fields, "dataview");
    expect(serialized).toBe(
      "[priority:: low] [repeat:: every week] [created:: 2024-01-01] [start:: 2024-01-02] [scheduled:: 2024-01-03] [due:: 2024-01-04] [completion:: 2024-01-05]",
    );
    expect(parseTasks(`- [ ] Work ${serialized}`)[0]).toMatchObject(fields);
  });
});

describe("updateTask", () => {
  it("changes only supplied fields on one line, preserving marker, indent and surrounding bytes", () => {
    const source = "before\r\n  + [-]\tDo  this (due:: 2024-01-01) ⏫ [custom:: keep]\nlast\r\n";
    expect(updateTask(source, 1, { due: "2024-02-01", start: "2024-01-31" })).toBe(
      "before\r\n  + [-]\tDo  this [due:: 2024-02-01] ⏫ [custom:: keep] [start:: 2024-01-31]\nlast\r\n",
    );
  });

  it("removes every duplicate of an explicitly removed field, leaving other fields untouched", () => {
    expect(
      updateTask("- [ ] Work 📅 2024-01-01 (due:: 2024-01-02) 🔁 every day ⏫", 0, { due: null }),
    ).toBe("- [ ] Work 🔁 every day ⏫");
  });

  it("changes description without dropping untouched fields or cancellation text", () => {
    expect(
      updateTask("- [ ] Old (due:: 2024-01-01) ⏫ [cancelled:: keep]", 0, {
        description: "New  text",
      }),
    ).toBe("- [ ] New  text (due:: 2024-01-01) ⏫ [cancelled:: keep]");
  });

  it("does not repeat a cancellation the edited description still carries", () => {
    const source = "- [ ] Old [due:: 2026-12-05] [cancelled:: 2026-11-01]";
    const [task] = parseTasks(source);
    expect(
      updateTask(source, 0, { description: task.description.trim().replace("Old", "New") }),
    ).toBe("- [ ] New  [cancelled:: 2026-11-01] [due:: 2026-12-05]");
  });

  it("keeps an unchanged line byte for byte", () => {
    const source = "- [X]\tWork  🔁️ every week  (due:: 2024-01-01) \t";
    expect(updateTask(source, 0, {})).toBe(source);
  });

  it("uses the selected syntax for a line without fields", () => {
    expect(updateTask("1) [ ] Work", 0, { due: "2024-01-01", priority: "high" }, "dataview")).toBe(
      "1) [ ] Work [priority:: high] [due:: 2024-01-01]",
    );
  });

  it("removes priority with none and recurrence with null", () => {
    expect(
      updateTask("- [ ] Work ⏫ 🔁 every day 📅 2024-01-01", 0, {
        priority: "none",
        recurrence: null,
      }),
    ).toBe("- [ ] Work 📅 2024-01-01");
  });

  it.each([
    { due: "2024-02-30" },
    { description: "one\ntwo" },
    { recurrence: "every day\n- [ ] injected" },
  ])("refuses invalid line changes: %j", (changes) => {
    expect(updateTask("- [ ] Work", 0, changes)).toBeNull();
  });

  it("refuses a task inside a fenced code block", () => {
    expect(updateTask("```\n- [ ] Work\n```", 1, { description: "New" })).toBeNull();
  });
});

describe("groupBy", () => {
  const task = parseTasks("- [ ] Work")[0];
  const listed = (
    description: string,
    path: string,
    title: string,
    rest: Partial<typeof task> & { tags?: string[] } = {},
  ) => ({ ...task, description, path, title, ...rest });

  it("places completed overdue and deferred tasks in Today by completion day", () => {
    const tasks = [
      listed("Past", "a", "A", { status: "done", done: "2024-01-02", due: "2024-01-01" }),
      listed("Future", "b", "B", { status: "done", done: "2024-01-02", start: "2024-01-03" }),
      listed("Yesterday", "c", "C", { status: "done", done: "2024-01-01" }),
    ];
    const groups = groupBy(tasks, "date", "position", "2024-01-02", true);
    expect(
      groups.map((group) => [group.key, group.completed.map((task) => task.description)]),
    ).toEqual([["today", ["Past", "Future"]]]);
  });

  it("lists a completed task under every inline and note tag", () => {
    const done = listed("Work #one", "a", "A", {
      status: "done",
      done: "2024-01-02",
      tags: ["two"],
    });
    expect(
      groupBy([done], "tag", "date", "2024-01-02", true).map((group) => [
        group.key,
        group.completed,
      ]),
    ).toEqual([
      ["one", [done]],
      ["two", [done]],
    ]);
  });

  it("keeps a group containing only completed tasks in ordinary group order", () => {
    const done = listed("Done", "a", "A", { status: "done", done: "2024-01-02" });
    const open = listed("Open", "b", "B");
    const groups = groupBy([open, done], "note", "date", "2024-01-02", true);
    expect(groups.map((group) => group.key)).toEqual(["a", "b"]);
    expect(groups[0].tasks).toEqual([]);
    expect(groups[0].completed).toEqual([done]);
  });

  it("keeps date buckets compatible and excludes closed tasks", () => {
    const tasks = [
      listed("Past", "a", "A", { due: "2024-01-01" }),
      listed("Today", "b", "B", { scheduled: "2024-01-02" }),
      listed("Deferred", "c", "C", { due: "2024-01-01", start: "2024-01-03" }),
      listed("Undated", "d", "D"),
      listed("Done", "e", "E", { status: "done" }),
    ];
    const result = groupBy(tasks, "date", "date", "2024-01-02");
    expect(
      result.map(({ kind, key, tasks }) => [kind, key, tasks.map((task) => task.description)]),
    ).toEqual([
      ["date", "overdue", ["Past"]],
      ["date", "today", ["Today"]],
      ["date", "upcoming", ["Deferred"]],
      ["date", "undated", ["Undated"]],
    ]);
  });

  it("keys notes by path and orders equal titles by path", () => {
    const tasks = [
      listed("One", "z.md", "Same"),
      listed("Two", "a.md", "Same"),
      listed("Three", "b.md", "Before"),
    ];
    expect(groupBy(tasks, "note", "date", "2024-01-01").map(({ key }) => key)).toEqual([
      "b.md",
      "a.md",
      "z.md",
    ]);
  });

  it("places the root folder first and normalizes Windows separators", () => {
    const tasks = [
      listed("One", "z/a.md", "A"),
      listed("Two", "a\\b.md", "B"),
      listed("Three", "root.md", "Root"),
    ];
    expect(groupBy(tasks, "folder", "position", "2024-01-01").map(({ key }) => key)).toEqual([
      "",
      "a",
      "z",
    ]);
  });

  it("unites inline and note tags without duplicates, and puts untagged last", () => {
    const tagged = listed("Work #Zoo #work/deep #zoo", "b", "B", { tags: ["#ZOO", "Alpha"] });
    const untagged = listed("No tag", "a", "A");
    const groups = groupBy([tagged, untagged], "tag", "date", "2024-01-01");
    expect(groups.map(({ key }) => key)).toEqual(["alpha", "work/deep", "zoo", ""]);
    expect(groups.map(({ tasks }) => tasks)).toEqual([[tagged], [tagged], [tagged], [untagged]]);
  });

  it("orders priority buckets with none between medium and low", () => {
    const tasks = (["lowest", "low", "none", "medium", "high", "highest"] as const).map(
      (priority) => listed(priority, priority, priority, { priority }),
    );
    expect(groupBy(tasks, "priority", "position", "2024-01-01").map(({ key }) => key)).toEqual([
      "highest",
      "high",
      "medium",
      "none",
      "low",
      "lowest",
    ]);
  });

  it("sorts effective dates before undated tasks and breaks ties by priority, path and line", () => {
    const tasks = [
      listed("Undated", "a", "A"),
      listed("Start", "z", "Z", { start: "2024-01-01" }),
      listed("High", "z", "Z", { scheduled: "2024-01-01", priority: "high" }),
      listed("Line2", "a", "A", { due: "2024-01-01", line: 2 }),
      listed("Line1", "a", "A", { due: "2024-01-01", line: 1 }),
    ];
    const snapshot = [...tasks];
    expect(
      groupBy(tasks, "folder", "date", "2024-01-01")[0].tasks.map((task) => task.description),
    ).toEqual(["High", "Line1", "Line2", "Start", "Undated"]);
    expect(tasks).toEqual(snapshot);
  });

  it("sorts priority before date when requested, including position tie breaks", () => {
    const tasks = [
      listed("Soon", "z", "Z", { due: "2024-01-01" }),
      listed("Later", "a", "A", { due: "2024-01-02", priority: "high" }),
      listed("Earlier", "b", "B", { start: "2024-01-01", priority: "high" }),
    ];
    expect(
      groupBy(tasks, "folder", "priority", "2024-01-01")[0].tasks.map((task) => task.description),
    ).toEqual(["Earlier", "Later", "Soon"]);
  });

  it("sorts position without considering dates or priorities", () => {
    const tasks = [
      listed("Z", "z", "Z", { priority: "highest" }),
      listed("A2", "a", "A", { line: 2 }),
      listed("A1", "a", "A", { line: 1 }),
    ];
    expect(
      groupBy(tasks, "folder", "position", "2024-01-01")[0].tasks.map((task) => task.description),
    ).toEqual(["A1", "A2", "Z"]);
  });

  it("reads Unicode and nested tags while excluding inline code and numeric tags", () => {
    expect(inlineTags("#ação #work/deep `#literal` ``code ` #hidden`` #123 [#tag] x#no")).toEqual([
      "ação",
      "work/deep",
      "tag",
    ]);
  });
});

describe("completeTask", () => {
  it("round-trips a CRLF note without modifying surrounding bytes", () => {
    const note = "---\r\ntitle: Tasks\r\n---\r\n  2) [ ] Do  this 📅️ 2024-03-01\r\nTrailing\r\n";
    const done = note
      .replace("[ ]", "[x]")
      .replace("2024-03-01\r\n", "2024-03-01 ✅ 2024-02-29\r\n");
    expect(completeTask(note, 3, "2024-02-29")).toBe(done);
    expect(completeTask(done, 3, "2024-03-01")).toBe(note);
  });

  it("preserves every other byte in a note with mixed line endings", () => {
    const note = "before\r\n  + [ ] Work\nother\r\nlast";
    expect(completeTask(note, 1, "2024-01-01")).toBe(
      "before\r\n  + [x] Work ✅ 2024-01-01\nother\r\nlast",
    );
  });

  it("reopens an uppercase checkbox and removes only its done date", () => {
    expect(completeTask("- [X] Work 📅 2024-01-01 ✅️ 2024-01-02 extra", 0, "2024-01-03")).toBe(
      "- [ ] Work 📅 2024-01-01 extra",
    );
  });

  it.each(["- [-] Cancelled", "```\n- [ ] Hidden\n```", "not a task"])(
    "refuses to toggle a non-actionable line: %s",
    (note) => {
      expect(completeTask(note, note.startsWith("```") ? 1 : 0, "2024-01-01")).toBeNull();
    },
  );

  it("inserts the recurrence above with the same bullet and CRLF ending", () => {
    const note = "  3. [ ] Work 🔁 every week 📅 2024-03-01\r\nKeep\r\n";
    expect(completeTask(note, 0, "2024-03-01")).toBe(
      "  3. [ ] Work 🔁 every week 📅 2024-03-08\r\n  3. [x] Work 🔁 every week 📅 2024-03-01 ✅ 2024-03-01\r\nKeep\r\n",
    );
  });

  it("keeps a final unterminated line unterminated after inserting a recurrence", () => {
    expect(completeTask("before\r\n- [ ] Work 🔁 every day 📅 2024-01-01", 1, "2024-01-01")).toBe(
      "before\r\n- [ ] Work 🔁 every day 📅 2024-01-02\r\n- [x] Work 🔁 every day 📅 2024-01-01 ✅ 2024-01-01",
    );
  });

  it.each([
    ["2023-01-31", "every month", "2023-02-28"],
    ["2024-01-31", "every month", "2024-02-29"],
    ["2024-02-29", "every year", "2025-02-28"],
    ["2024-12-31", "every 2 months", "2025-02-28"],
    ["2024-03-01", "every weekday", "2024-03-04"],
    ["2024-03-04", "every weekday", "2024-03-05"],
    ["2024-03-02", "every weekday", "2024-03-04"],
    ["2024-03-04", "EVERY MONDAY, FRIDAY", "2024-03-08"],
    ["2024-03-01", "every week on Monday", "2024-03-04"],
    ["2024-03-04", "every week on Monday", "2024-03-11"],
    ["2024-03-04", "every 2 weeks on Monday, Friday", "2024-03-08"],
    ["2024-03-08", "every 2 weeks on Monday, Friday", "2024-03-18"],
    ["2024-03-03", "every 2 weeks on Monday, Friday", "2024-03-11"],
    ["2024-03-01", "every month on the 1st", "2024-04-01"],
    ["2024-02-02", "every month on the last", "2024-02-29"],
    ["2024-01-31", "every month on the 31st", "2024-03-31"],
    ["2024-03-31", "every month on the 31st", "2024-05-31"],
    ["2024-01-01", "every month on the 2nd Tuesday", "2024-01-09"],
    ["2024-01-09", "every month on the 2nd Tuesday", "2024-02-13"],
    ["2024-02-13", "every month on the last Friday", "2024-02-23"],
    ["2024-02-23", "every month on the last Friday", "2024-03-29"],
    ["2024-01-01", "every 6 months on the 2nd Wednesday", "2024-01-10"],
    ["2024-01-10", "every 6 months on the 2nd Wednesday", "2024-07-10"],
    ["2024-01-29", "every month on the 5th Monday", "2024-04-29"],
    ["2024-01-01", "every January on the 15th", "2024-01-15"],
    ["2024-01-15", "every January on the 15th", "2025-01-15"],
    ["2024-02-29", "every February on the 29th", "2028-02-29"],
    ["2024-02-29", "every February on the last", "2025-02-28"],
    ["2024-12-31", "every 2 days", "2025-01-02"],
    ["2024-01-01", "every 2 years", "2026-01-01"],
  ])("advances %s with %s to %s", (date, rule, next) => {
    const result = completeTask(`- [ ] Work 🔁 ${rule} 📅 ${date}`, 0, date);
    expect(parseTasks(result ?? "")[0].due).toBe(next);
  });

  it("bases a weekly weekday rule with when done on completion rather than the old due date", () => {
    const result = completeTask(
      "- [ ] Work 🔁 every week on Monday when done 📅 2024-01-01",
      0,
      "2024-03-08",
    );
    expect(parseTasks(result ?? "")[0].due).toBe("2024-03-11");
  });

  it("preserves start and scheduled offsets relative to the due date", () => {
    const result = completeTask(
      "- [ ] Work 🔁 every month 🛫 2024-01-27 ⏳ 2024-01-29 📅 2024-01-31",
      0,
      "2024-02-01",
    );
    expect(parseTasks(result ?? "")[0]).toMatchObject({
      start: "2024-02-25",
      scheduled: "2024-02-27",
      due: "2024-02-29",
    });
  });

  it("uses today for when done while preserving offsets and refreshing created", () => {
    const result = completeTask(
      "- [ ] Work 🔁 every week WHEN DONE ➕ 2024-01-01 🛫 2024-01-08 📅 2024-01-10",
      0,
      "2024-01-20",
    );
    expect(parseTasks(result ?? "")[0]).toMatchObject({
      created: "2024-01-20",
      start: "2024-01-25",
      due: "2024-01-27",
    });
  });

  it("uses scheduled as the reference when due is absent", () => {
    const result = completeTask(
      "- [ ] Work 🔁 every month 🛫 2024-01-29 ⏳ 2024-01-31",
      0,
      "2024-02-01",
    );
    expect(parseTasks(result ?? "")[0]).toMatchObject({
      start: "2024-02-27",
      scheduled: "2024-02-29",
    });
  });

  it("uses start as the reference when due and scheduled are absent", () => {
    const result = completeTask("- [ ] Work 🔁 every week 🛫 2024-01-01", 0, "2024-02-01");
    expect(parseTasks(result ?? "")[0].start).toBe("2024-01-08");
  });

  it("omits an absent created date and removes done from the next occurrence", () => {
    const result = completeTask(
      "- [ ] Work 🔁 every day 📅 2024-01-01 ✅ 2023-12-31",
      0,
      "2024-01-01",
    );
    const next = parseTasks(result ?? "")[0];
    expect({ created: next.created, done: next.done }).toEqual({
      created: undefined,
      done: undefined,
    });
  });

  it.each([
    "every blue moon",
    "",
    "every 0 weeks on Monday",
    "every month on the 32nd",
    "every week on Funday",
  ])("refuses to complete an uninterpretable recurrence: %j", (rule) => {
    expect(completeTask(`- [ ] Work 🔁 ${rule} 📅 2024-01-01`, 0, "2024-01-01")).toBeNull();
  });

  it("reopens a task even if its recurrence cannot be interpreted", () => {
    expect(completeTask("- [x] Work 🔁 every blue moon ✅ 2024-01-01", 0, "2024-01-02")).toBe(
      "- [ ] Work 🔁 every blue moon",
    );
  });

  it("does not insert an occurrence whose date exceeds the ISO year range", () => {
    expect(completeTask("- [ ] Work 🔁 every year 📅 9999-01-01", 0, "9999-01-01")).toBe(
      "- [x] Work 🔁 every year 📅 9999-01-01 ✅ 9999-01-01",
    );
  });
});

describe("canComplete", () => {
  it.each([
    ["- [ ] Work", true],
    ["- [ ] Work 🔁 every week on Monday WHEN DONE", true],
    ["- [ ] Work 🔁 every blue moon", false],
    ["- [ ] Work 🔁", false],
    ["- [x] Work 🔁 every blue moon", true],
    ["- [-] Work 🔁 every blue moon", true],
  ])("reports recurrence support for %s as %s", (source, expected) => {
    expect(canComplete(parseTasks(source)[0])).toBe(expected);
  });
});

describe("groupTasks", () => {
  it("groups only open tasks and defers tasks whose start is in the future", () => {
    const tasks = parseTasks(
      "- [ ] Overdue 📅 2024-01-01\n- [ ] Today ⏳ 2024-01-02\n- [ ] Future 📅 2024-01-03\n- [ ] Undated\n- [ ] Deferred 🛫 2024-01-04 📅 2024-01-01\n- [ ] Starting 🛫 2024-01-03\n- [x] Done\n- [-] Cancelled",
    ).map((task) => ({ ...task, path: "note.md" }));
    const groups = groupTasks(tasks, "2024-01-02");
    expect(
      Object.fromEntries(
        Object.entries(groups).map(([key, values]) => [
          key,
          values.map((task) => task.description),
        ]),
      ),
    ).toEqual({
      overdue: ["Overdue"],
      today: ["Today"],
      upcoming: ["Deferred", "Future", "Starting"],
      undated: ["Undated"],
    });
  });

  it("sorts by date, priority, path and line without mutating the input", () => {
    const task = parseTasks("- [ ] Work 📅 2024-01-01")[0];
    const tasks = [
      { ...task, path: "b.md", line: 2 },
      { ...task, path: "a.md", line: 4 },
      { ...task, path: "a.md", line: 1 },
      { ...task, path: "z.md", priority: "highest" as const },
      { ...task, path: "z.md", due: "2023-12-31" },
    ];
    const original = [...tasks];
    expect(groupTasks(tasks, "2024-01-02").overdue).toEqual([
      tasks[4],
      tasks[3],
      tasks[2],
      tasks[1],
      tasks[0],
    ]);
    expect(tasks).toEqual(original);
  });
});

describe("quickAdd", () => {
  it("extracts tokens anywhere and serializes fields in Tasks order", () => {
    expect(
      quickAdd("due:tomorrow Write start:today the report repeat:2w scheduled:+1d", "2024-02-28"),
    ).toBe("- [ ] Write the report 🔁 every 2 weeks 🛫 2024-02-28 ⏳ 2024-02-29 📅 2024-02-29");
  });

  it.each(["monday", "mon", "MON"])(
    "resolves %s to the next occurrence strictly after today",
    (weekday) => {
      expect(quickAdd(`Work due:${weekday}`, "2024-03-04")).toBe("- [ ] Work 📅 2024-03-11");
    },
  );

  it("resolves relative weeks using UTC across a year boundary", () => {
    expect(quickAdd("Work due:+2w", "2024-12-25")).toBe("- [ ] Work 📅 2025-01-08");
  });

  it("keeps invalid dates and recurrence tokens as description text", () => {
    expect(quickAdd("Work due:2023-02-29 repeat:0d start:never", "2024-01-01")).toBe(
      "- [ ] Work due:2023-02-29 repeat:0d start:never",
    );
  });

  it("keeps object property names as invalid recurrence tokens", () => {
    expect(quickAdd("Work repeat:constructor", "2024-01-01")).toBe("- [ ] Work repeat:constructor");
  });

  it.each(["daily", "weekly", "monthly", "yearly", "weekdays", "2d", "2w", "2m", "2y"])(
    "normalizes repeat:%s",
    (rule) => {
      const expected: Record<string, string> = {
        daily: "day",
        weekly: "week",
        monthly: "month",
        yearly: "year",
        weekdays: "weekday",
        "2d": "2 days",
        "2w": "2 weeks",
        "2m": "2 months",
        "2y": "2 years",
      };
      expect(quickAdd(`Work repeat:${rule}`, "2024-01-01")).toBe(
        `- [ ] Work 🔁 every ${expected[rule]}`,
      );
    },
  );

  it("rejects input with fields but no description", () => {
    expect(quickAdd("due:today repeat:daily", "2024-01-01")).toBeNull();
  });
});

it("serializes priority before recurrence and all date fields in canonical order", () => {
  expect(
    serializeFields({
      priority: "high",
      recurrence: "every day",
      created: "2024-01-01",
      start: "2024-01-02",
      scheduled: "2024-01-03",
      due: "2024-01-04",
      done: "2024-01-05",
    }),
  ).toBe("⏫ 🔁 every day ➕ 2024-01-01 🛫 2024-01-02 ⏳ 2024-01-03 📅 2024-01-04 ✅ 2024-01-05");
});
