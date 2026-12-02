import { expect, test } from "vitest";
import { appendLine, filterTasks, lineAt, listTasks, taskLine } from "./source";

const note = "# Home\r\n\r\n- [ ] Water plants\r\n- [ ] Pay rent 📅 2026-12-01\r\n";
// The index keeps a note's text with LF line ends.
const indexed = (text: string) => text.replace(/\r\n?/g, "\n");
const listed = (text: string) => listTasks([{ path: "a.md", title: "a", text: indexed(text) }]);

test("a listed task is found again at its line in the note as read now", () => {
  const [, rent] = listed(note);
  expect(taskLine(note, rent)).toBe(3);
});

test("a task whose line changed since it was listed is not found, so nothing else is toggled", () => {
  const [, rent] = listed(note);
  expect(taskLine(note.replace("Pay rent", "Pay the rent"), rent)).toBeNull();
});

test("an identical task elsewhere is not taken for one whose section was removed", () => {
  const [first] = listed("## A\n- [ ] Review\n## B\n- [ ] Review\n");
  expect(taskLine("## B\n- [ ] Review\n", first)).toBeNull();
});

test("a task listed from the body is found in the note with its frontmatter", () => {
  const body = "- [ ] Call\n";
  const [call] = listed(body);
  expect(taskLine(`---\ntags: [x]\n---\n${body}`, call)).toBe(3);
});

test("appending keeps the note's text and line ending, adding a missing final break", () => {
  expect(appendLine("a\r\nb", "- [ ] c")).toBe("a\r\nb\r\n- [ ] c\r\n");
  expect(appendLine("a\n", "- [ ] c")).toBe("a\n- [ ] c\n");
  expect(appendLine("", "- [ ] c")).toBe("- [ ] c\n");
});

test("a raw offset maps to its line across mixed line breaks", () => {
  const text = "a\r\nb\rc\nd";
  expect(lineAt(text, text.indexOf("d"))).toBe(3);
});

test("search ignores quick-add tokens and matches the note title without accents", () => {
  const tasks = listTasks([{ path: "s.md", title: "Saúde", text: "- [ ] Dentist\n" }]);
  expect(filterTasks(tasks, "saude due:tomorrow")).toHaveLength(1);
  expect(filterTasks(tasks, "rent")).toHaveLength(0);
});
