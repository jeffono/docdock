import { describe, expect, it } from "vitest";
import {
  fieldText,
  matchSuggestions,
  quickAddToken,
  type Suggestion,
  taskSuggestions,
  tokenAt,
} from "./suggestions";
import { parseTasks, quickAdd } from "./tasks";

describe("taskSuggestions", () => {
  it("includes the complete catalog, with stable unique IDs", () => {
    const all = taskSuggestions("2024-01-31");
    expect(all).toHaveLength(49);
    expect(new Set(all.map(({ id }) => id)).size).toBe(all.length);
    expect(all.filter(({ field }) => field === "repeat").map(({ value }) => value)).toEqual([
      "every day",
      "every weekday",
      "every week",
      "every week on wednesday",
      "every 2 weeks",
      "every month",
      "every month on the 31st",
      "every year",
      "every day when done",
      "every week when done",
      "every month when done",
    ]);
  });

  it("resolves dates across months and leap years using UTC", () => {
    const due = taskSuggestions("2024-01-31").filter(({ field }) => field === "due");
    const value = (keyword: string) =>
      due.find(({ keywords }) => keywords.includes(keyword))?.value;
    expect(value("today")).toBe("2024-01-31");
    expect(value("tomorrow")).toBe("2024-02-01");
    expect(value("wednesday")).toBe("2024-02-07");
    expect(value("thursday")).toBe("2024-02-01");
    expect(value("next week")).toBe("2024-02-07");
    expect(value("next month")).toBe("2024-02-29");
  });

  it.each([
    ["2024-03-01", "1st"],
    ["2024-03-02", "2nd"],
    ["2024-03-03", "3rd"],
    ["2024-03-11", "11th"],
    ["2024-03-12", "12th"],
    ["2024-03-13", "13th"],
    ["2024-03-21", "21st"],
  ])("uses the correct monthly ordinal for %s", (today, ordinal) => {
    expect(
      taskSuggestions(today).some(({ value }) => value === `every month on the ${ordinal}`),
    ).toBe(true);
  });

  it.each(["bad", "2024-02-30"])("rejects an invalid reference date: %s", (today) => {
    expect(taskSuggestions(today)).toEqual([]);
  });

  it.each(["emoji", "dataview"] as const)(
    "round-trips every suggestion through quick-add and note fields in %s format",
    (format) => {
      for (const suggestion of taskSuggestions("2024-01-31")) {
        const key = suggestion.field === "repeat" ? "recurrence" : suggestion.field;
        const added = quickAdd(`Work ${quickAddToken(suggestion)}`, "2024-01-31", format);
        expect(parseTasks(added ?? "")[0], suggestion.id).toMatchObject({
          description: "Work",
          [key]: suggestion.value,
          format,
        });
        expect(
          parseTasks(`- [ ] Work ${fieldText(suggestion, format)}`)[0],
          suggestion.id,
        ).toMatchObject({ description: "Work", [key]: suggestion.value, format });
      }
    },
  );
});

describe("matchSuggestions", () => {
  it("ranks a value typed in full before longer values it starts", () => {
    const all = taskSuggestions("2024-01-31");
    expect(matchSuggestions(all, "priority high", new Set())[0].value).toBe("high");
  });

  it("matches every catalog keyword and hides already present fields", () => {
    const all = taskSuggestions("2024-01-31");
    for (const suggestion of all) {
      for (const keyword of suggestion.keywords)
        expect(matchSuggestions(all, keyword, new Set())).toContain(suggestion);
    }
    expect(
      matchSuggestions(all, "tomorrow", new Set(["due", "start"])).map(({ field }) => field),
    ).toEqual(["scheduled"]);
  });

  it("folds case and accents in translated keywords and ranks prefix matches first stably", () => {
    const suggestion = (id: string, keyword: string): Suggestion => ({
      id,
      field: "due",
      value: "2024-01-01",
      keywords: [keyword],
    });
    const all = [
      suggestion("substring", "revisão amanhã"),
      suggestion("prefix", "amanhã"),
      suggestion("same", "amanhã cedo"),
      suggestion("other", "hoje"),
    ];
    expect(matchSuggestions(all, "AMANHA", new Set()).map(({ id }) => id)).toEqual([
      "prefix",
      "same",
      "substring",
    ]);
    expect(all.map(({ id }) => id)).toEqual(["substring", "prefix", "same", "other"]);
  });
});

describe("tokenAt", () => {
  it.each([
    ["Work due:tomorrow next", 8, { from: 5, to: 17, text: "due:tomorrow" }],
    ["Work due:tomorrow next", 17, { from: 5, to: 17, text: "due:tomorrow" }],
    ["Work  next", 5, { from: 5, to: 5, text: "" }],
    ["", 0, { from: 0, to: 0, text: "" }],
    ["word", -5, { from: 0, to: 4, text: "word" }],
    ["word", 100, { from: 0, to: 4, text: "word" }],
    ["📅 work", 6, { from: 3, to: 7, text: "work" }],
  ] as const)("finds the word in %j at %s", (input, caret, expected) => {
    expect(tokenAt(input, caret)).toEqual(expected);
  });
});
