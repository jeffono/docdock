export type Task = {
  line: number;
  indent: string;
  /** The complete checkbox, including brackets; preserves custom statuses. */
  marker: string;
  status: "open" | "done" | "other";
  description: string;
  due?: string;
  scheduled?: string;
  start?: string;
  created?: string;
  done?: string;
  recurrence?: string;
  priority: "highest" | "high" | "medium" | "none" | "low" | "lowest";
};

const dateFields = {
  "📅": "due",
  "⏳": "scheduled",
  "🛫": "start",
  "➕": "created",
  "✅": "done",
} as const;
const priorities = {
  "🔺": "highest",
  "⏫": "high",
  "🔼": "medium",
  "🔽": "low",
  "⏬": "lowest",
} as const;
const priorityOrder = ["highest", "high", "medium", "none", "low", "lowest"];
const weekdays = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const months = [
  "january",
  "february",
  "march",
  "april",
  "may",
  "june",
  "july",
  "august",
  "september",
  "october",
  "november",
  "december",
];
const dayMs = 86_400_000;
const fieldPattern = /(?:📅|⏳|🛫|➕|✅|🔁|🔺|⏫|🔼|🔽|⏬)\uFE0F?/gu;
const taskPattern = /^([\t ]*)((?:[-*+]|\d+[.)])[\t ]+)(\[([^\]\r\n])\])(?:[\t ]+(.*)|$)/u;

function dateValue(value: string): Date {
  const [year, month, day] = value.split("-").map(Number);
  const date = new Date(Date.UTC(2000, month - 1, day));
  date.setUTCFullYear(year);
  return date;
}

function iso(date: Date): string {
  if (!Number.isFinite(date.getTime()) || date.getUTCFullYear() < 0 || date.getUTCFullYear() > 9999)
    return "";
  return date.toISOString().slice(0, 10);
}

function validDate(value: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(value) && iso(dateValue(value)) === value;
}

function addDays(value: string, days: number): string {
  const date = dateValue(value);
  date.setUTCDate(date.getUTCDate() + days);
  return iso(date);
}

function addMonths(value: string, months: number): string {
  const date = dateValue(value);
  const day = date.getUTCDate();
  date.setUTCDate(1);
  date.setUTCMonth(date.getUTCMonth() + months);
  const end = new Date(date.getTime());
  end.setUTCMonth(end.getUTCMonth() + 1, 0);
  date.setUTCDate(Math.min(day, end.getUTCDate()));
  return iso(date);
}

function parseLine(source: string, line: number): Task | null {
  const match = source.match(taskPattern);
  if (!match) return null;
  const task: Task = {
    line,
    indent: match[1],
    marker: match[3],
    status: match[4] === " " ? "open" : /^[xX]$/.test(match[4]) ? "done" : "other",
    description: "",
    priority: "none",
  };
  const body = match[5] ?? "";
  const fields = [...body.matchAll(fieldPattern)];
  let description = body;
  // Read fields from the end. Only a date token is consumed: prose after it stays
  // in the description. Recurrence consumes text up to the next field emoji.
  for (let index = fields.length - 1; index >= 0; index--) {
    const field = fields[index];
    const emoji = field[0].replace("\uFE0F", "");
    const start = field.index;
    const valueStart = start + field[0].length;
    let end = valueStart;
    if (emoji in dateFields) {
      const date = body.slice(valueStart).match(/^[\t ]*(\d{4}-\d{2}-\d{2})(?![\w-])/);
      if (!date || !validDate(date[1])) continue;
      const key = dateFields[emoji as keyof typeof dateFields];
      task[key] ??= date[1];
      end += date[0].length;
    } else if (emoji === "🔁") {
      end = fields[index + 1]?.index ?? body.length;
      const recurrence = body.slice(valueStart, end).trim();
      task.recurrence ??= recurrence;
    } else {
      if (task.priority === "none") task.priority = priorities[emoji as keyof typeof priorities];
    }
    description = description.slice(0, start) + description.slice(end);
  }
  task.description = description.trim();
  return task;
}

export function parseTasks(text: string): Task[] {
  const tasks: Task[] = [];
  let frontmatter = false;
  let fence: { marker: string; length: number } | undefined;
  const listIndents: number[] = [];
  const columns = (value: string) =>
    [...value].reduce(
      (column, character) => column + (character === "\t" ? 4 - (column % 4) : 1),
      0,
    );
  text.split(/\r\n|\n|\r/).forEach((source, line) => {
    if (line === 0 && /^\uFEFF?---[\t ]*$/.test(source)) {
      frontmatter = true;
      return;
    }
    if (frontmatter) {
      if (/^(?:---|\.\.\.)[\t ]*$/.test(source)) frontmatter = false;
      return;
    }
    const boundary = source.match(/^[\t ]*(`{3,}|~{3,})(.*)$/);
    if (fence) {
      if (
        boundary &&
        boundary[1][0] === fence.marker &&
        boundary[1].length >= fence.length &&
        !boundary[2].trim()
      )
        fence = undefined;
      return;
    }
    if (!source.trim()) return;
    const indent = columns(source.match(/^[\t ]*/)?.[0] ?? "");
    while (listIndents.length && indent < listIndents[listIndents.length - 1]) listIndents.pop();
    // Approximate CommonMark containers using list content columns. Four extra columns
    // start code; a parent's content indentation permits nested tasks, even after blanks.
    // Blockquotes and other Markdown containers are intentionally not expanded here.
    const parentIndent = listIndents[listIndents.length - 1] ?? 0;
    if (indent >= parentIndent + 4) return;
    if (boundary) {
      fence = { marker: boundary[1][0], length: boundary[1].length };
      return;
    }
    const list = source.match(/^([\t ]*(?:[-*+]|\d+[.)])[\t ]+)/);
    if (list) listIndents.push(columns(list[1]));
    const task = parseLine(source, line);
    if (task) tasks.push(task);
  });
  return tasks;
}

/** Canonical Tasks order: priority, recurrence, created, start, scheduled, due, done. */
export function serializeFields(task: Partial<Task>): string {
  const fields: string[] = [];
  const priority = Object.entries(priorities).find(([, value]) => value === task.priority);
  if (priority) fields.push(priority[0]);
  if (task.recurrence) fields.push(`🔁 ${task.recurrence}`);
  for (const key of ["created", "start", "scheduled", "due", "done"] as const) {
    if (task[key]) {
      const emoji = Object.entries(dateFields).find(([, value]) => value === key)?.[0];
      fields.push(`${emoji} ${task[key]}`);
    }
  }
  return fields.join(" ");
}

type Recurrence = (reference: string) => string;

function parseRecurrence(value: string): Recurrence | null {
  const rule = value
    .toLowerCase()
    .trim()
    .replace(/ when done$/, "");
  const interval = rule.match(/^every (?:(\d+) )?(day|week|month|year)s?$/);
  if (interval) {
    const amount = Number(interval[1] ?? 1);
    if (!Number.isSafeInteger(amount) || amount < 1) return null;
    if (interval[2] === "day" || interval[2] === "week")
      return (reference) => addDays(reference, amount * (interval[2] === "week" ? 7 : 1));
    return (reference) => addMonths(reference, amount * (interval[2] === "year" ? 12 : 1));
  }
  const monthly = rule.match(/^every (?:(\d+) )?months? on the (.+)$/);
  const yearly = monthly ? null : rule.match(/^every ([a-z]+) on the (.+)$/);
  if (monthly || yearly) {
    const amount = monthly ? Number(monthly[1] ?? 1) : 12;
    const monthIndex = yearly ? months.indexOf(yearly[1]) : -1;
    if (!Number.isSafeInteger(amount) || amount < 1 || (yearly && monthIndex < 0)) return null;
    const selector = monthly ? monthly[2] : yearly?.[2];
    const monthDay = selector?.match(/^(last|\d{1,2}(?:st|nd|rd|th))$/);
    const ordinalDay = selector?.match(/^(1st|2nd|3rd|4th|5th|last) ([a-z]+)$/);
    const day = monthDay && monthDay[1] !== "last" ? Number.parseInt(monthDay[1], 10) : 0;
    const weekday = ordinalDay ? weekdays.indexOf(ordinalDay[2]) : -1;
    if ((!monthDay && !ordinalDay) || (monthDay && monthDay[1] !== "last" && (day < 1 || day > 31)))
      return null;
    if (ordinalDay && weekday < 0) return null;
    return (reference) => {
      let month = `${reference.slice(0, 8)}01`;
      if (yearly) month = `${reference.slice(0, 4)}-${String(monthIndex + 1).padStart(2, "0")}-01`;
      // A Gregorian calendar repeats every 4800 months; cap impossible selectors
      // (for example every February on the 31st) and stop at the ISO year limit.
      for (let count = 0; count < 4800 && month; count++, month = addMonths(month, amount)) {
        const end = dateValue(month);
        end.setUTCMonth(end.getUTCMonth() + 1, 0);
        let selected = monthDay?.[1] === "last" ? end.getUTCDate() : day;
        if (ordinalDay) {
          selected =
            ordinalDay[1] === "last"
              ? end.getUTCDate() - ((end.getUTCDay() - weekday + 7) % 7)
              : 1 +
                ((weekday - dateValue(month).getUTCDay() + 7) % 7) +
                (Number.parseInt(ordinalDay[1], 10) - 1) * 7;
        }
        if (selected > end.getUTCDate()) continue;
        const candidate = `${month.slice(0, 8)}${String(selected).padStart(2, "0")}`;
        if (candidate > reference) return candidate;
      }
      return "";
    };
  }
  const weekly = rule.match(/^every (?:(\d+) )?weeks? on (.+)$/);
  const amount = Number(weekly?.[1] ?? 1);
  if (!Number.isSafeInteger(amount) || amount < 1) return null;
  const names =
    rule === "every weekday"
      ? weekdays.slice(1, 6)
      : (weekly?.[2] ?? (rule.startsWith("every ") ? rule.slice(6) : "")).split(/\s*,\s*/);
  if (!names.length || names.some((name) => !weekdays.includes(name))) return null;
  const days = names.map((name) => (weekdays.indexOf(name) + 6) % 7).sort((a, b) => a - b);
  return (reference) => {
    // rrule's default week starts on Monday. Keep remaining matches this week,
    // then advance to the next interval week, anchored to the reference week.
    const current = (dateValue(reference).getUTCDay() + 6) % 7;
    const later = days.find((day) => day > current);
    return addDays(
      reference,
      later === undefined ? amount * 7 - current + days[0] : later - current,
    );
  };
}

/** False only for an open task whose recurrence cannot be interpreted. Done tasks can always reopen. */
export function canComplete(task: Task): boolean {
  return (
    task.status !== "open" ||
    task.recurrence === undefined ||
    parseRecurrence(task.recurrence) !== null
  );
}

function nextOccurrence(task: Task, today: string): Task | null {
  if (!task.recurrence) return null;
  const rule = task.recurrence.toLowerCase().trim();
  const recurrence = parseRecurrence(rule);
  if (!recurrence) return null;
  const original = task.due ?? task.scheduled ?? task.start ?? today;
  const reference = rule.endsWith(" when done") ? today : original;
  const next = recurrence(reference);
  if (!next || !validDate(next)) return null;
  const shift = (dateValue(next).getTime() - dateValue(original).getTime()) / dayMs;
  const occurrence = {
    ...task,
    marker: "[ ]",
    status: "open" as const,
    done: undefined,
    created: task.created ? today : undefined,
  };
  for (const key of ["start", "scheduled", "due"] as const) {
    if (task[key]) {
      const shifted = addDays(task[key], shift);
      if (!shifted) return null;
      occurrence[key] = shifted;
    }
  }
  return occurrence;
}

/** Returns null without changing text for an open task with an unsupported recurrence. */
export function completeTask(text: string, line: number, today: string): string | null {
  const task = parseTasks(text).find((candidate) => candidate.line === line);
  if (!task || task.status === "other" || !validDate(today) || !canComplete(task)) return null;
  const lines = [...text.matchAll(/([^\r\n]*)(\r\n|\n|\r|$)/g)];
  const entry = lines[line];
  if (!entry) return null;
  const source = entry[1];
  const match = source.match(taskPattern);
  if (!match) return null;
  const checkbox = match[1].length + match[2].length;
  let changed =
    source.slice(0, checkbox) +
    (task.status === "open" ? "[x]" : "[ ]") +
    source.slice(checkbox + 3);
  if (task.status === "done") {
    changed = changed.replace(/[\t ]?✅\uFE0F?[\t ]*\d{4}-\d{2}-\d{2}(?![\w-])/gu, (field) =>
      validDate(field.trim().replace(/^✅\uFE0F?[\t ]*/, "")) ? "" : field,
    );
  } else {
    changed += ` ${serializeFields({ done: today })}`;
    const occurrence = nextOccurrence(task, today);
    if (occurrence) {
      // A final line has no ending to copy; use the nearest existing ending, or LF.
      const ending =
        entry[2] ||
        lines
          .slice(0, line)
          .reverse()
          .find((item) => item[2])?.[2] ||
        "\n";
      const body = [occurrence.description, serializeFields(occurrence)].filter(Boolean).join(" ");
      changed = `${match[1]}${match[2]}[ ] ${body}${ending}${changed}`;
    }
  }
  return text.slice(0, entry.index) + changed + text.slice(entry.index + source.length);
}

export function groupTasks<T extends Task & { path: string }>(
  tasks: T[],
  today: string,
): { overdue: T[]; today: T[]; upcoming: T[]; undated: T[] } {
  const groups = { overdue: [] as T[], today: [] as T[], upcoming: [] as T[], undated: [] as T[] };
  const effectiveDate = (task: Task) => task.due ?? task.scheduled;
  for (const task of tasks) {
    if (task.status !== "open") continue;
    const date = effectiveDate(task);
    const group =
      task.start && task.start > today
        ? "upcoming"
        : !date
          ? "undated"
          : date < today
            ? "overdue"
            : date === today
              ? "today"
              : "upcoming";
    groups[group].push(task);
  }
  const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  for (const group of Object.values(groups)) {
    group.sort(
      (a, b) =>
        compare(effectiveDate(a) ?? a.start ?? "", effectiveDate(b) ?? b.start ?? "") ||
        priorityOrder.indexOf(a.priority) - priorityOrder.indexOf(b.priority) ||
        compare(a.path, b.path) ||
        a.line - b.line,
    );
  }
  return groups;
}

function quickDate(value: string, today: string): string | null {
  if (validDate(value)) return value;
  if (value === "today") return today;
  if (value === "tomorrow") return addDays(today, 1);
  const offset = value.match(/^\+(\d+)(d|w)$/);
  if (offset) {
    const amount = Number(offset[1]) * (offset[2] === "w" ? 7 : 1);
    return Number.isSafeInteger(amount) ? addDays(today, amount) : null;
  }
  const weekday = weekdays.findIndex((name) => name === value || name.slice(0, 3) === value);
  if (weekday < 0) return null;
  return addDays(today, (weekday - dateValue(today).getUTCDay() + 7) % 7 || 7);
}

function quickRecurrence(value: string): string | null {
  const named: Record<string, string> = {
    daily: "day",
    weekly: "week",
    monthly: "month",
    yearly: "year",
    weekdays: "weekday",
  };
  if (Object.hasOwn(named, value)) return `every ${named[value]}`;
  const interval = value.match(/^(\d+)(d|w|m|y)$/);
  if (!interval || !Number.isSafeInteger(Number(interval[1])) || Number(interval[1]) < 1)
    return null;
  const units: Record<string, string> = { d: "day", w: "week", m: "month", y: "year" };
  const amount = Number(interval[1]);
  return `every ${amount === 1 ? "" : `${amount} `}${units[interval[2]]}${amount === 1 ? "" : "s"}`;
}

export function quickAdd(input: string, today: string): string | null {
  if (!validDate(today)) return null;
  const task: Partial<Task> = {};
  const description = input
    .replace(
      /(^|\s)(due|scheduled|start|repeat):[\t ]*(\S+)/gi,
      (token, prefix: string, key: string, raw: string) => {
        const value =
          key.toLowerCase() === "repeat"
            ? quickRecurrence(raw.toLowerCase())
            : quickDate(raw.toLowerCase(), today);
        if (!value) return token;
        const field =
          key.toLowerCase() === "repeat"
            ? "recurrence"
            : (key.toLowerCase() as "due" | "scheduled" | "start");
        task[field] = value;
        return prefix;
      },
    )
    .trim()
    .replace(/[\t ]{2,}/g, " ");
  if (!description) return null;
  return `- [ ] ${[description, serializeFields(task)].filter(Boolean).join(" ")}`;
}
