// Interface text for task fields, shared by the Tasks tab, the editor's auto-suggest and the task
// dialog. Dates are shown in the interface language; what is written stays in the file format.
import { type MessageKey, t } from "../../i18n";
import type { Suggestion } from "./suggestions";
import { parseTasks, quickAdd, type Task } from "./tasks";

export type Field = Suggestion["field"];
export const fields: Field[] = ["due", "scheduled", "start", "repeat", "priority"];
export const priorities: Task["priority"][] = [
  "highest",
  "high",
  "medium",
  "none",
  "low",
  "lowest",
];

const locale = () => globalThis.document?.documentElement.lang || "en";
const DAY = 86_400_000;

export const fieldLabel = (field: Field) => t(`tasks.field.${field}` as MessageKey);
export const priorityLabel = (priority: Task["priority"]) =>
  t(`tasks.priority.${priority}` as MessageKey);

/** A date as a short label: Today, Tomorrow, Yesterday, a weekday within a week, else day and month. */
export function dayLabel(value: string, today: string): string {
  const offset = Math.round((Date.parse(value) - Date.parse(today)) / DAY);
  if (offset === 0) return t("tasks.dayToday");
  if (offset === 1) return t("tasks.dayTomorrow");
  if (offset === -1) return t("tasks.dayYesterday");
  const [year, month, date] = value.split("-").map(Number);
  const day = new Date(year, month - 1, date);
  if (offset > 1 && offset < 7) return day.toLocaleDateString(locale(), { weekday: "long" });
  return day.toLocaleDateString(locale(), {
    day: "numeric",
    month: "short",
    ...(value.slice(0, 4) === today.slice(0, 4) ? {} : { year: "numeric" }),
  });
}

/** What a suggestion sets, as the interface shows it. */
export function valueLabel(suggestion: Suggestion, today: string): string {
  if (suggestion.field === "priority") return priorityLabel(suggestion.value as Task["priority"]);
  if (suggestion.field === "repeat") return suggestion.value;
  return dayLabel(suggestion.value, today);
}

/** Adds the interface language's words to each suggestion's keywords, so "amanhã" finds tomorrow. */
export function localized(all: Suggestion[], today: string): Suggestion[] {
  return all.map((suggestion) => {
    const field = fieldLabel(suggestion.field);
    const value = valueLabel(suggestion, today);
    return { ...suggestion, keywords: [...suggestion.keywords, field, value, `${field} ${value}`] };
  });
}

/** The fields a task already holds, which suggestions leave out. */
export function presentFields(task: Partial<Task>): Set<Field> {
  const present = new Set<Field>();
  if (task.due) present.add("due");
  if (task.scheduled) present.add("scheduled");
  if (task.start) present.add("start");
  if (task.recurrence) present.add("repeat");
  if (task.priority && task.priority !== "none") present.add("priority");
  return present;
}

/** The task quick-add text describes, as it would be written; null without a description. */
export function previewQuickAdd(input: string, today: string): Task | null {
  const line = quickAdd(input, today);
  return line ? (parseTasks(line)[0] ?? null) : null;
}

const fold = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/\.$/, "");

/**
 * A date typed in the task dialog: `YYYY-MM-DD`, today, tomorrow, a weekday (its next occurrence),
 * `+3d` or `+2w`, in English or in the interface language. Null when it is not a date.
 */
export function parseDateInput(text: string, today: string, language = locale()): string | null {
  const value = fold(text.trim());
  if (!value) return null;
  if (/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    const date = new Date(`${value}T00:00:00Z`);
    return Number.isFinite(date.getTime()) && date.toISOString().startsWith(value) ? value : null;
  }
  const base = Date.parse(`${today}T00:00:00Z`);
  const shift = (days: number) => new Date(base + days * DAY).toISOString().slice(0, 10);
  const relative = value.match(/^\+(\d{1,3})([dw])$/);
  if (relative) return shift(Number(relative[1]) * (relative[2] === "w" ? 7 : 1));
  const words = (key: MessageKey, english: string) => [english, fold(t(key))];
  if (words("tasks.dayToday", "today").includes(value)) return today;
  if (words("tasks.dayTomorrow", "tomorrow").includes(value)) return shift(1);
  const weekday = new Date(base).getUTCDay();
  for (let day = 0; day < 7; day++) {
    // 2023-01-01 was a Sunday.
    const sample = new Date(Date.UTC(2023, 0, 1 + day));
    const names = [
      ...["en", language].flatMap((lang) =>
        (["long", "short"] as const).map((weekdayStyle) =>
          fold(sample.toLocaleDateString(lang, { weekday: weekdayStyle, timeZone: "UTC" })),
        ),
      ),
    ];
    if (names.includes(value) || names.some((name) => name.split("-")[0] === value))
      return shift((day - weekday + 7) % 7 || 7);
  }
  return null;
}
