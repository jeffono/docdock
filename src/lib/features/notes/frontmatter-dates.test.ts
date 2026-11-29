import { expect, test } from "vitest";
import { DateSession, recordDates, seedDates } from "./frontmatter-dates";

import fixtures from "./frontmatter-dates.fixtures.json";
import { metadataDate } from "./query-date";

const now = new Date("2026-11-28T18:45:00.123Z");
const stamp = "2026-11-28T18:45:00Z";

test("seeds dates after the BOM using the first line ending", () => {
  expect(seedDates("\uFEFFbody\r\nnext\n", true, now)).toBe(
    `\uFEFF---\r\ncreated: ${stamp}\r\nupdated: ${stamp}\r\n---\r\nbody\r\nnext\n`,
  );
});
test("updates an imported key with preference off, preserving mixed endings and YAML", () => {
  const text =
    "\uFEFF---\r\ntitle: Test\nmodified: '2020-01-01' # imported\r\ncustom:\n  - untouched\r\n---\nBody\r\n";
  expect(recordDates(text, false, now)).toBe(text.replace("'2020-01-01'", stamp));
});
test("does not add keys when recording is off", () => {
  expect(recordDates("---\ncreated: 2020-01-01\n---\nbody", false, now)).toBe(
    "---\ncreated: 2020-01-01\n---\nbody",
  );
});
test("fills created while retaining lastmod instead of introducing updated", () => {
  expect(recordDates("---\rlastmod: 2020-01-01\r---\rbody", true, now)).toBe(
    `---\rcreated: ${stamp}\rlastmod: ${stamp}\r---\rbody`,
  );
});
test("new notes preserve dates supplied by their source", () => {
  const text = "---\ncreated: 2019-01-01\nupdated: 2020-01-01\n---\nbody";
  expect(seedDates(text, true, now)).toBe(text);
});
test("does not wrap malformed unclosed YAML", () => {
  expect(recordDates("---\ncustom: value", true, now)).toBe("---\ncustom: value");
});
test("leaving without a net session change does not write dates", () => {
  expect(new DateSession("body", new Date("2019-01-01T00:00:00Z")).finish("body", true, now)).toBe(
    "body",
  );
});
test("a failed leave retry does not write a second session timestamp", () => {
  const session = new DateSession("body", new Date("2019-01-01T00:00:00Z"));
  const first = session.finish("edited", true, now);
  expect(first).toContain(`updated: ${stamp}`);
  expect(session.finish(first, true, new Date("2027-01-01"))).toBe(first);
});
test("undoing every edit does not trigger repair or a timestamp", () => {
  const session = new DateSession("body", new Date("2019-01-01T00:00:00Z"));
  expect(
    session.finish("body", true, now, () => {
      throw new Error("must not repair unchanged text");
    }),
  ).toBe("body");
});

for (const { value, valid } of fixtures.dates) {
  test(`shared date form: ${value}`, () => {
    expect(metadataDate(value) !== null).toBe(valid);
  });
}
for (const { name, input, expected } of fixtures.edits) {
  test(`shared missing-date edit: ${name}`, () => {
    expect(seedDates(input, true, now)).toBe(expected);
  });
}
test("leaving an old note records filesystem creation rather than today", () => {
  const session = new DateSession("body", new Date("2019-01-01T00:00:00Z"));
  expect(session.finish("edited", true, now)).toContain("created: 2019-01-01T00:00:00Z");
});
for (const value of ["\n  by: alice", " |\n  text", " invalid", " 2020-01-01\n  continuation"]) {
  test(`leaving preserves unsupported modification value: ${value}`, () => {
    const text = `---\nupdated:${value}\n---\nbody`;
    expect(recordDates(text, false, now)).toBe(text);
    expect(recordDates(text, true, now)).toBe(text.replace("---\n", `---\ncreated: ${stamp}\n`));
  });
}
test("leaving adds updated alongside an invalid alias without rewriting it", () => {
  const text = "---\ncreated: invalid\nmodified: |\n  text\n---\nbody";
  expect(recordDates(text, true, now)).toBe(text.replace("---\n", `---\nupdated: ${stamp}\n`));
});
