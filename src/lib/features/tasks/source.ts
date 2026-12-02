// Where the Tasks tab's tasks come from and how one is found again in its note before a write: pure
// functions, no IPC.
import { parseTasks, type Task } from "./tasks";

/** Quick-add appends here, at the space's root. */
export const TASKS_INBOX = "Tasks.md";

/** A note the Tasks tab gathers from; `text` may lack the frontmatter, which holds no task. */
export type TaskSource = { path: string; title: string; text: string };

/** What became of a write: `editing` and `busy` wrote nothing, `conflict` found the note changed. */
export type TaskOutcome = "saved" | "conflict" | "editing" | "busy";

/** A task as listed: its note, its place among the note's tasks and its line as read. */
export type ListedTask = Task & { path: string; title: string; ordinal: number; raw: string };

const lines = (text: string) => text.split(/\r\n|\r|\n/);

/** Every task of `sources`, each with what finds it again in its note. */
export function listTasks(sources: TaskSource[]): ListedTask[] {
  const listed: ListedTask[] = [];
  for (const source of sources) {
    // Most notes hold no task: skip parsing them.
    if (!/\[.\]/.test(source.text)) continue;
    const text = lines(source.text);
    for (const [ordinal, task] of parseTasks(source.text).entries())
      listed.push({
        ...task,
        path: source.path,
        title: source.title,
        ordinal,
        raw: text[task.line],
      });
  }
  return listed;
}

/**
 * The line of the task listed as the `ordinal`th of its note reading `raw`, in the note's text as
 * read now; null when that task is not there as it was listed, so nothing else is ever toggled.
 */
export function taskLine(text: string, ordinal: number, raw: string): number | null {
  const task = parseTasks(text)[ordinal];
  if (!task) return null;
  return lines(text)[task.line] === raw ? task.line : null;
}

/** `text` with `line` appended as its last line, keeping the note's line ending. */
export function appendLine(text: string, line: string): string {
  const ending = text.match(/\r\n|\r|\n/)?.[0] ?? "\n";
  if (text === "") return line + ending;
  return text + (/[\r\n]$/.test(text) ? "" : ending) + line + ending;
}

/** The line holding the raw `offset`, counting line breaks as `lines` splits them. */
export function lineAt(text: string, offset: number): number {
  return lines(text.slice(0, offset)).length - 1;
}

/** Today in local time, as task dates are written. */
export function localDay(now = new Date()): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/**
 * The tasks whose description or note title holds every word of `query`, ignoring case and accents.
 * Quick-add tokens such as `due:tomorrow` are not words to match: they describe the task being typed.
 */
export function filterTasks<T extends ListedTask>(tasks: T[], query: string): T[] {
  const words = fold(query)
    .split(/\s+/)
    .filter((word) => word && !/^[a-z]+:/.test(word));
  if (!words.length) return tasks;
  return tasks.filter((task) => {
    const text = fold(`${task.description} ${task.title}`);
    return words.every((word) => text.includes(word));
  });
}
