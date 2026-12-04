export type TaskFormat = "emoji" | "dataview";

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
  /** First recognized field's format; absent on a line without fields. */
  format?: TaskFormat;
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
const inlineFieldPattern =
  /\[[\t ]*(due|scheduled|start|created|completion|cancelled|repeat|priority)::[\t ]*([^\]\r\n]*)\]|\([\t ]*(due|scheduled|start|created|completion|cancelled|repeat|priority)::[\t ]*([^()\r\n]*)\)/g;
const taskPattern = /^([\t ]*)((?:[-*+]|\d+[.)])[\t ]+)(\[([^\]\r\n])\])(?:[\t ]+(.*)|$)/u;

type FieldKey =
  | "due"
  | "scheduled"
  | "start"
  | "created"
  | "done"
  | "recurrence"
  | "priority"
  | "cancelled";
type Field = { from: number; to: number; key: FieldKey; value: string; format: TaskFormat };

/**
 * Fields conventionally trail the description. Like the original emoji reader, we also accept
 * dates amid prose, leaving the prose intact. Emoji recurrence ends at the next field; Dataview
 * recurrence ends at its matching bracket. Invalid fields remain ordinary description text.
 */
function readFields(body: string): Field[] {
  const inline = [...body.matchAll(inlineFieldPattern)];
  const tokens = [
    ...inline.map((match) => ({ match, format: "dataview" as const })),
    ...[...body.matchAll(fieldPattern)]
      .filter(
        (match) =>
          !inline.some(
            (field) => match.index >= field.index && match.index < field.index + field[0].length,
          ),
      )
      .map((match) => ({ match, format: "emoji" as const })),
  ].sort((a, b) => a.match.index - b.match.index);
  const fields: Field[] = [];
  for (const [index, { match, format }] of tokens.entries()) {
    const from = match.index;
    let to = from + match[0].length;
    let key: FieldKey;
    let value: string;
    if (format === "dataview") {
      const name = match[1] ?? match[3];
      key = name === "completion" ? "done" : name === "repeat" ? "recurrence" : (name as FieldKey);
      value = (match[2] ?? match[4]).trim();
      if (key === "priority") {
        if (!priorityOrder.includes(value) || value === "none") continue;
      } else if (key !== "recurrence" && key !== "cancelled" && !validDate(value)) continue;
    } else {
      const emoji = match[0].replace("\uFE0F", "");
      if (emoji in dateFields) {
        const date = body.slice(to).match(/^[\t ]*(\d{4}-\d{2}-\d{2})(?![\w-])/);
        if (!date || !validDate(date[1])) continue;
        key = dateFields[emoji as keyof typeof dateFields];
        value = date[1];
        to += date[0].length;
      } else if (emoji === "🔁") {
        key = "recurrence";
        to = tokens[index + 1]?.match.index ?? body.length;
        // Do not consume the spacing before the following field when editing this one.
        while (to > from + match[0].length && /[\t ]/.test(body[to - 1])) to--;
        value = body.slice(from + match[0].length, to).trim();
      } else {
        key = "priority";
        value = priorities[emoji as keyof typeof priorities];
      }
    }
    fields.push({ from, to, key, value, format });
  }
  return fields;
}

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
  const fields = readFields(body);
  task.format = fields[0]?.format;
  let description = body;
  for (const field of [...fields].reverse()) {
    if (field.key === "cancelled") continue; // Retained as text; no cancellation semantics yet.
    if (field.key === "priority") {
      if (task.priority === "none") task.priority = field.value as Task["priority"];
    } else task[field.key] ??= field.value;
    description = description.slice(0, field.from) + description.slice(field.to);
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
export function serializeFields(task: Partial<Task>, format: TaskFormat = "emoji"): string {
  const fields: string[] = [];
  const field = (key: string, emoji: string, value: string) =>
    format === "dataview" ? `[${key}:: ${value}]` : `${emoji}${value ? ` ${value}` : ""}`;
  const priority = Object.entries(priorities).find(([, value]) => value === task.priority);
  if (priority)
    fields.push(field("priority", priority[0], format === "dataview" ? priority[1] : ""));
  if (task.recurrence) fields.push(field("repeat", "🔁", task.recurrence));
  for (const key of ["created", "start", "scheduled", "due", "done"] as const) {
    if (task[key]) {
      const emoji = Object.entries(dateFields).find(([, value]) => value === key)?.[0];
      fields.push(field(key === "done" ? "completion" : key, emoji ?? "", task[key]));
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
export function completeTask(
  text: string,
  line: number,
  today: string,
  format: TaskFormat = "emoji",
): string | null {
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
    changed = rewriteBody(changed, { done: null }, task.format ?? format);
  } else {
    changed = rewriteBody(changed, { done: null }, task.format ?? format);
    changed = rewriteBody(changed, { done: today }, task.format ?? format);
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
      // Keep unmodelled content, then write the new occurrence in the first field's format.
      const description = rewriteBody(
        source,
        {
          priority: "none",
          recurrence: null,
          done: null,
          created: null,
          start: null,
          scheduled: null,
          due: null,
        },
        task.format ?? format,
      );
      const next = `${description} ${serializeFields(occurrence, task.format ?? format)}`;
      changed = `${next}${ending}${changed}`;
    }
  }
  return text.slice(0, entry.index) + changed + text.slice(entry.index + source.length);
}

export type TaskChanges = {
  description?: string;
  due?: string | null;
  scheduled?: string | null;
  start?: string | null;
  recurrence?: string | null;
  priority?: Task["priority"];
};

/** Changes only supplied fields. Existing fields keep their syntax; newly added ones use the line's format. */
function rewriteBody(
  source: string,
  changes: TaskChanges & { done?: string | null; created?: string | null },
  format: TaskFormat,
): string {
  const match = source.match(taskPattern);
  if (!match) return source;
  const body = match[5] ?? "";
  const bodyFrom = match[1].length + match[2].length + match[3].length;
  const spacing = source.slice(bodyFrom, source.length - body.length);
  const fields = readFields(body);
  let changed = body;
  const existing = new Set<FieldKey>();
  for (const field of [...fields].reverse()) {
    if (field.key === "cancelled") continue;
    const value = changes[field.key];
    if (value === undefined) continue;
    // Collapse duplicates only for fields explicitly edited, keeping the last occurrence's syntax.
    const replacement =
      existing.has(field.key) || value === null || value === "none"
        ? ""
        : serializeFields({ [field.key]: value }, field.format);
    existing.add(field.key);
    const from =
      !replacement && /[\t ]/.test(body[field.from - 1] ?? "") ? field.from - 1 : field.from;
    changed = changed.slice(0, from) + replacement + changed.slice(field.to);
  }
  if (changes.description !== undefined) {
    // Description replacement intentionally replaces prose, but carries all raw remaining fields.
    // Fields kept as text (cancelled) come back inside an edited description: not added twice.
    const description = changes.description;
    const rawFields = readFields(changed)
      .map(({ from, to }) => changed.slice(from, to))
      .filter((field) => !description.includes(field));
    changed = [changes.description, ...rawFields].filter(Boolean).join(" ");
  }
  const added: Partial<Task> = {};
  for (const key of [
    "priority",
    "recurrence",
    "created",
    "start",
    "scheduled",
    "due",
    "done",
  ] as const) {
    const value = changes[key];
    if (!existing.has(key) && value !== undefined && value !== null)
      Object.assign(added, { [key]: value });
  }
  const suffix = serializeFields(added, format);
  if (suffix) changed += `${changed && !/[\t ]$/.test(changed) ? " " : ""}${suffix}`;
  const separator = changed ? spacing || " " : body ? "" : spacing;
  return source.slice(0, bodyFrom) + separator + changed;
}

/** Null means the line is not a task or a change is invalid; surrounding bytes are never rewritten. */
export function updateTask(
  text: string,
  line: number,
  changes: TaskChanges,
  format: TaskFormat = "emoji",
): string | null {
  const task = parseTasks(text).find((candidate) => candidate.line === line);
  if (!task || (changes.description !== undefined && /[\r\n]/.test(changes.description)))
    return null;
  for (const key of ["due", "scheduled", "start"] as const) {
    if (changes[key] != null && !validDate(changes[key])) return null;
  }
  if (
    changes.recurrence !== undefined &&
    changes.recurrence !== null &&
    (!changes.recurrence.trim() || /[\r\n[\]()]/.test(changes.recurrence))
  )
    return null;
  const entry = [...text.matchAll(/([^\r\n]*)(\r\n|\n|\r|$)/g)][line];
  if (!entry) return null;
  const changed = rewriteBody(entry[1], changes, task.format ?? format);
  return text.slice(0, entry.index) + changed + text.slice(entry.index + entry[1].length);
}

export type TaskGrouping = "date" | "note" | "folder" | "tag" | "priority";
export type TaskOrder = "date" | "priority" | "position";
type DateGroup = "overdue" | "today" | "upcoming" | "undated";
export type TaskGroup<T> = { key: string; kind: TaskGrouping; tasks: T[]; completed: T[] };

const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
const effectiveDate = (task: Task) => task.due ?? task.scheduled ?? task.start;

function dateGroup(task: Task, today: string): DateGroup {
  // A future start defers even an overdue task. Start alone does not make a task overdue.
  const date = task.due ?? task.scheduled;
  return task.start && task.start > today
    ? "upcoming"
    : !date
      ? "undated"
      : date < today
        ? "overdue"
        : date === today
          ? "today"
          : "upcoming";
}

function sortTasks<T extends Task & { path: string }>(tasks: T[], order: TaskOrder): T[] {
  const date = (a: T, b: T) => compare(effectiveDate(a) ?? "\uffff", effectiveDate(b) ?? "\uffff");
  const priority = (a: T, b: T) =>
    priorityOrder.indexOf(a.priority) - priorityOrder.indexOf(b.priority);
  return tasks.sort(
    (a, b) =>
      (order === "position"
        ? 0
        : order === "priority"
          ? priority(a, b) || date(a, b)
          : date(a, b) || priority(a, b)) ||
      compare(a.path, b.path) ||
      a.line - b.line,
  );
}

/** Obsidian-style tags without '#', including Unicode and nested tags; excludes numeric-only tags. */
export function inlineTags(description: string): string[] {
  const tags: string[] = [];
  // Inline code is literal text, not a tag. The paired run also handles embedded single backticks.
  const prose = description.replace(/(`+)[\s\S]*?\1(?!`)/g, "");
  for (const match of prose.matchAll(/(?:^|[\s([{])#([\p{L}\p{N}_/-]+)/gu)) {
    if (/[^\p{N}/]/u.test(match[1])) tags.push(match[1]);
  }
  return [...new Set(tags)];
}

/** Tag keys omit '#'; optionally assign today's completed tasks to their ordinary groups. */
export function groupBy<T extends Task & { path: string; title: string; tags?: string[] }>(
  tasks: T[],
  grouping: TaskGrouping,
  order: TaskOrder,
  today: string,
  completedInGroups = false,
): TaskGroup<T>[] {
  const groups = new Map<string, T[]>();
  const titles = new Map<string, string>();
  for (const task of tasks) {
    if (
      task.status !== "open" &&
      !(completedInGroups && task.status === "done" && task.done === today)
    )
      continue;
    titles.set(task.path, task.title);
    let keys: string[];
    if (grouping === "date") keys = [task.status === "done" ? "today" : dateGroup(task, today)];
    else if (grouping === "priority") keys = [task.priority];
    else if (grouping === "note") keys = [task.path];
    else if (grouping === "folder")
      keys = [task.path.replace(/\\/g, "/").split("/").slice(0, -1).join("/")];
    else
      keys = [
        ...new Set(
          [...inlineTags(task.description), ...(task.tags ?? [])]
            .map((tag) => tag.replace(/^#/, "").toLowerCase())
            .filter(Boolean),
        ),
      ];
    if (!keys.length) keys = [""];
    for (const key of keys) {
      const group = groups.get(key) ?? [];
      group.push(task);
      groups.set(key, group);
    }
  }
  const dateOrder = ["overdue", "today", "upcoming", "undated"];
  return [...groups]
    .sort(([a], [b]) => {
      if (grouping === "date") return dateOrder.indexOf(a) - dateOrder.indexOf(b);
      if (grouping === "priority") return priorityOrder.indexOf(a) - priorityOrder.indexOf(b);
      if (grouping === "tag" && (!a || !b)) return a ? -1 : b ? 1 : 0;
      if (grouping === "note")
        return compare(titles.get(a) ?? "", titles.get(b) ?? "") || compare(a, b);
      return compare(a, b);
    })
    .map(([key, group]) => ({
      key,
      kind: grouping,
      tasks: sortTasks(
        group.filter((task) => task.status === "open"),
        order,
      ),
      completed: sortTasks(
        group.filter((task) => task.status === "done"),
        order,
      ),
    }));
}

export function groupTasks<T extends Task & { path: string }>(
  tasks: T[],
  today: string,
): { overdue: T[]; today: T[]; upcoming: T[]; undated: T[] } {
  const groups = { overdue: [] as T[], today: [] as T[], upcoming: [] as T[], undated: [] as T[] };
  for (const task of tasks) {
    if (task.status !== "open") continue;
    groups[dateGroup(task, today)].push(task);
  }
  for (const group of Object.values(groups)) sortTasks(group, "date");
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
  if (parseRecurrence(value)) return value;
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

/** Multiword recurrence tokens are quoted: repeat:"every week on monday". */
export function quickAdd(
  input: string,
  today: string,
  format: TaskFormat = "emoji",
): string | null {
  if (!validDate(today) || /[\r\n]/.test(input)) return null;
  const task: Partial<Task> = {};
  const description = input
    .replace(
      /(^|\s)(due|scheduled|start|repeat|priority):[\t ]*("[^"\r\n]*"|[^\s"]+)(?=\s|$)/gi,
      (token, prefix: string, key: string, raw: string) => {
        const name = key.toLowerCase();
        const content = raw.replace(/^"(.*)"$/, "$1").toLowerCase();
        if (name === "priority") {
          if (!priorityOrder.includes(content) || content === "none") return token;
          task.priority = content as Task["priority"];
          return prefix;
        }
        const value = name === "repeat" ? quickRecurrence(content) : quickDate(content, today);
        if (!value) return token;
        const field = name === "repeat" ? "recurrence" : (name as "due" | "scheduled" | "start");
        task[field] = value;
        return prefix;
      },
    )
    .trim()
    .replace(/[\t ]{2,}/g, " ");
  if (!description) return null;
  return `- [ ] ${[description, serializeFields(task, format)].filter(Boolean).join(" ")}`;
}
