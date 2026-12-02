import { expect, test } from "vitest";
import { parseDateInput } from "./labels";

// 2026-12-02 is a Wednesday.
const today = "2026-12-02";

test("a typed ISO date is kept, and an impossible one is not a date", () => {
  expect(parseDateInput("2026-12-25", today, "en")).toBe("2026-12-25");
  expect(parseDateInput("2026-02-30", today, "en")).toBeNull();
});

test("relative words and offsets count from today", () => {
  expect(parseDateInput("Tomorrow", today, "en")).toBe("2026-12-03");
  expect(parseDateInput("+3d", today, "en")).toBe("2026-12-05");
  expect(parseDateInput("+2w", today, "en")).toBe("2026-12-16");
});

test("a weekday means its next occurrence, never today, in English or the interface language", () => {
  expect(parseDateInput("wed", today, "en")).toBe("2026-12-09");
  expect(parseDateInput("friday", today, "en")).toBe("2026-12-04");
  expect(parseDateInput("sexta", today, "pt-BR")).toBe("2026-12-04");
  expect(parseDateInput("sáb.", today, "pt-BR")).toBe("2026-12-05");
});

test("text that is not a date is refused rather than guessed", () => {
  expect(parseDateInput("someday", today, "en")).toBeNull();
});
