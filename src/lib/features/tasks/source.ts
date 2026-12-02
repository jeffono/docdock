// Where the Tasks tab's tasks come from and how one is found again in its note before a write: pure
// functions, no IPC.
import { parseTasks, type Task } from "./tasks";

/** Quick-add appends here, at the space's root. */
export const TASKS_INBOX = "Tasks.md";

/** A note the Tasks tab gathers from; `text` may lack the frontmatter, which holds no task. */
export type TaskSource = { path: string; title: string; text: string; tags?: string[] };

/**
 * What became of a write: `editing`, `busy` and `unsupported` (a repeat rule the model cannot read)
 * wrote nothing, `conflict` found the note changed.
 */
export type TaskOutcome = "saved" | "conflict" | "editing" | "busy" | "unsupported";

/**
 * A task as listed: its note, its place among the note's tasks, its line and the text it was listed
 * from (shared with its source, not copied).
 */
export type ListedTask = Task & {
  path: string;
  title: string;
  /** The note's frontmatter tags, for grouping. */
  tags?: string[];
  ordinal: number;
  raw: string;
  listedFrom: string;
};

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
        tags: source.tags,
        ordinal,
        raw: text[task.line],
        listedFrom: source.text,
      });
  }
  return listed;
}

/**
 * The line of `task` in its note's text as read now; null unless the note still holds the text the
 * task was listed from, so a note changed meanwhile, even with an identical task elsewhere, is never
 * written. The listed text may lack the frontmatter and uses LF line ends, as the index keeps it.
 */
export function taskLine(
  text: string,
  task: Pick<ListedTask, "ordinal" | "raw" | "listedFrom">,
): number | null {
  if (!text.replace(/\r\n?/g, "\n").endsWith(task.listedFrom)) return null;
  const found = parseTasks(text)[task.ordinal];
  if (!found) return null;
  return lines(text)[found.line] === task.raw ? found.line : null;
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
