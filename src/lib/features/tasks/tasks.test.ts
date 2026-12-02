import { describe, expect, it } from "vitest";
import { completeTask, groupTasks, parseTasks, quickAdd, serializeFields } from "./tasks";

describe("parseTasks", () => {
  it("retains bullet indentation, checkbox status and zero-based mixed-ending line numbers", () => {
    const tasks = parseTasks(
      "Heading\r\n\t12) [X] Finished\n  * [-] Cancelled\r\n+ [ ] Open\n> - [ ] Quoted",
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

describe("completeTask", () => {
  it("round-trips a CRLF note without modifying surrounding bytes", () => {
    const note = "---\r\ntitle: Tasks\r\n---\r\n\t2) [ ] Do  this 📅️ 2024-03-01\r\nTrailing\r\n";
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
    ["2024-03-04", "EVERY MONDAY, FRIDAY", "2024-03-08"],
    ["2024-03-01", "every month on the 1st", "2024-04-01"],
    ["2024-02-02", "every month on the last", "2024-02-29"],
    ["2024-01-31", "every month on the 31st", "2024-02-29"],
    ["2024-12-31", "every 2 days", "2025-01-02"],
    ["2024-01-01", "every 2 years", "2026-01-01"],
  ])("advances %s with %s to %s", (date, rule, next) => {
    const result = completeTask(`- [ ] Work 🔁 ${rule} 📅 ${date}`, 0, date);
    expect(parseTasks(result ?? "")[0].due).toBe(next);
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

  it("completes an unparseable recurrence without inserting a task", () => {
    expect(completeTask("- [ ] Work 🔁 every blue moon 📅 2024-01-01", 0, "2024-01-01")).toBe(
      "- [x] Work 🔁 every blue moon 📅 2024-01-01 ✅ 2024-01-01",
    );
  });

  it("does not insert an occurrence whose date exceeds the ISO year range", () => {
    expect(completeTask("- [ ] Work 🔁 every year 📅 9999-01-01", 0, "9999-01-01")).toBe(
      "- [x] Work 🔁 every year 📅 9999-01-01 ✅ 9999-01-01",
    );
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
