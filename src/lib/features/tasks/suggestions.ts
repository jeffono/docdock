import { serializeFields, type Task, type TaskFormat } from "./tasks";

export type Suggestion = {
  id: string;
  field: "due" | "scheduled" | "start" | "repeat" | "priority";
  /** ISO date, recurrence rule text, or priority name. */
  value: string;
  /** Callers may append translated keywords before matching. */
  keywords: string[];
};

const weekdays = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const fold = (value: string) => value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Dates use UTC calendar arithmetic; a named weekday always means its next occurrence after today. */
export function taskSuggestions(today: string): Suggestion[] {
  const date = new Date(`${today}T00:00:00Z`);
  if (
    !/^\d{4}-\d{2}-\d{2}$/.test(today) ||
    !Number.isFinite(date.getTime()) ||
    date.toISOString().slice(0, 10) !== today
  )
    return [];
  const shifted = (days: number) => {
    const next = new Date(date);
    next.setUTCDate(next.getUTCDate() + days);
    return next.toISOString().slice(0, 10);
  };
  const month = new Date(date);
  month.setUTCDate(1);
  month.setUTCMonth(month.getUTCMonth() + 2, 0);
  month.setUTCDate(Math.min(date.getUTCDate(), month.getUTCDate()));
  const dates = [
    { name: "today", value: today, aliases: ["td"] },
    { name: "tomorrow", value: shifted(1), aliases: ["tm"] },
    ...weekdays.map((name, day) => ({
      name,
      value: shifted((day - date.getUTCDay() + 7) % 7 || 7),
      aliases: [name.slice(0, 3)],
    })),
    { name: "next week", value: shifted(7), aliases: ["+1w", "+7d"] },
    { name: "next month", value: month.toISOString().slice(0, 10), aliases: ["+1m"] },
  ];
  const suggestions: Suggestion[] = [];
  for (const field of ["due", "scheduled", "start"] as const) {
    for (const { name, value, aliases } of dates) {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) continue;
      suggestions.push({
        id: `${field}:${name.replaceAll(" ", "-")}`,
        field,
        value,
        keywords: [field, name, `${field} ${name}`, ...aliases],
      });
    }
  }
  const day = date.getUTCDate();
  const ordinal =
    day % 100 >= 11 && day % 100 <= 13
      ? "th"
      : (({ 1: "st", 2: "nd", 3: "rd" } as Record<number, string>)[day % 10] ?? "th");
  const rules = [
    "every day",
    "every weekday",
    "every week",
    `every week on ${weekdays[date.getUTCDay()]}`,
    "every 2 weeks",
    "every month",
    `every month on the ${day}${ordinal}`,
    "every year",
    ...["day", "week", "month"].map((unit) => `every ${unit} when done`),
  ];
  for (const value of rules) {
    const suggestion: Suggestion = {
      id: `repeat:${value.replaceAll(" ", "-")}`,
      field: "repeat",
      value,
      keywords: ["repeat", value, `repeat ${value}`],
    };
    suggestion.keywords.push(quickAddToken(suggestion).slice(7));
    suggestions.push(suggestion);
  }
  for (const value of ["highest", "high", "medium", "low", "lowest"])
    suggestions.push({
      id: `priority:${value}`,
      field: "priority",
      value,
      keywords: ["priority", value, `priority ${value}`],
    });
  return suggestions;
}

/**
 * Stable substring matching; a keyword typed in full ranks first, so `priority:high` then Enter
 * picks high rather than highest, and a prefix of any keyword ranks before other substring matches.
 */
export function matchSuggestions(
  all: Suggestion[],
  query: string,
  present: Set<Suggestion["field"]>,
): Suggestion[] {
  const search = fold(query.trim());
  const matches = all.filter(
    (suggestion) =>
      !present.has(suggestion.field) &&
      suggestion.keywords.some((keyword) => fold(keyword).includes(search)),
  );
  const rank = ({ keywords }: Suggestion) =>
    keywords.some((keyword) => fold(keyword) === search)
      ? 2
      : Number(keywords.some((keyword) => fold(keyword).startsWith(search)));
  return matches.sort((a, b) => rank(b) - rank(a));
}

/** Matches as offered: one per value (tomorrow and its weekday name are one date), dates in order. */
export function offered(matches: Suggestion[]): Suggestion[] {
  const seen = new Set<string>();
  return matches
    .filter((suggestion) => {
      const id = `${suggestion.field}:${suggestion.value}`;
      return !seen.has(id) && !!seen.add(id);
    })
    .sort((a, b) =>
      a.field === b.field && ["due", "scheduled", "start"].includes(a.field)
        ? a.value.localeCompare(b.value)
        : 0,
    );
}

/** Simple repeats use compact aliases; other rules use a quoted value accepted by quickAdd. */
export function quickAddToken(suggestion: Suggestion): string {
  if (suggestion.field !== "repeat") return `${suggestion.field}:${suggestion.value}`;
  const aliases: Record<string, string> = {
    "every day": "daily",
    "every weekday": "weekdays",
    "every week": "weekly",
    "every 2 weeks": "2w",
    "every month": "monthly",
    "every year": "yearly",
  };
  return `repeat:${Object.hasOwn(aliases, suggestion.value) ? aliases[suggestion.value] : `"${suggestion.value}"`}`;
}

export function fieldText(suggestion: Suggestion, format: TaskFormat): string {
  const field = suggestion.field === "repeat" ? "recurrence" : suggestion.field;
  return serializeFields({ [field]: suggestion.value } as Partial<Task>, format);
}

/** UTF-16 offsets for the whitespace-delimited word touching the caret, including token punctuation. */
export function tokenAt(input: string, caret: number): { from: number; to: number; text: string } {
  let from = Math.max(0, Math.min(input.length, Math.trunc(caret) || 0));
  let to = from;
  while (from > 0 && !/\s/.test(input[from - 1])) from--;
  while (to < input.length && !/\s/.test(input[to])) to++;
  return { from, to, text: input.slice(from, to) };
}
