import { describe, expect, it } from "vitest";
import { linkAction, linkDestination, menuDestinations, systemLink } from "./link-actions";

describe("system link destination", () => {
  it.each(["http://example.com/", "https://example.com/", "mailto:note@example.com"])(
    "accepts %s",
    (href) => expect(systemLink(href)?.href).toBe(href),
  );

  it.each([
    "../notes/other.md",
    "other.md",
    "#section",
    "/notes/other.md",
    "C:/notes/other.md",
    "\\\\server\\share\\other.md",
    "//example.com/other.md",
    "file:///C:/notes/other.md",
    "javascript:alert(1)",
    "data:text/plain,hello",
    "https://",
    "ht\ttps://example.com",
    "https://ex\nample.com",
    "https://example.com\\other.md",
  ])("rejects %j", (href) => expect(systemLink(href)).toBeNull());

  it("canonicalizes a web URL before passing it to the system", () => {
    expect(systemLink("HTTPS://example.com/two words")?.href).toBe(
      "https://example.com/two%20words",
    );
  });
});

const left = { type: "click", button: 0, shiftKey: false, ctrlKey: false, altKey: false };

describe.each([
  { view: "reading", reading: true },
  { view: "editing", reading: false },
])("link gestures while $view", ({ reading }) => {
  it("uses the other destination on Shift+click", () => {
    expect(linkAction({ ...left, shiftKey: true }, reading)).toBe("other");
  });

  it("uses the other destination on middle auxclick", () => {
    expect(linkAction({ ...left, type: "auxclick", button: 1 }, reading)).toBe("other");
  });

  it("does not activate on right auxclick", () => {
    expect(linkAction({ ...left, type: "auxclick", button: 2 }, reading)).toBeNull();
  });
});

it("opens a plain reading click in the preferred destination", () => {
  expect(linkAction(left, true)).toBe("preferred");
});

it("uses the other destination on Ctrl+click in reading", () => {
  expect(linkAction({ ...left, ctrlKey: true }, true)).toBe("other");
});

it("leaves a plain editor click to CodeMirror", () => {
  expect(linkAction(left, false)).toBeNull();
});

it("opens Ctrl+click in the editor in the preferred destination", () => {
  expect(linkAction({ ...left, ctrlKey: true }, false)).toBe("preferred");
});

it.each([
  { shiftKey: true, altKey: true },
  { ctrlKey: true, altKey: true },
])("leaves %o in the editor available for adding cursors", (keys) => {
  expect(linkAction({ ...left, ...keys }, false)).toBeNull();
});

const web = new URL("https://example.com/");
const mail = new URL("mailto:note@example.com");

it.each([
  { choice: "preferred", preferred: "system", expected: "system" },
  { choice: "preferred", preferred: "builtIn", expected: "builtIn" },
  { choice: "other", preferred: "system", expected: "builtIn" },
  { choice: "other", preferred: "builtIn", expected: "system" },
] as const)(
  "opens the $choice destination of a web link preferring $preferred in $expected",
  (c) => {
    expect(linkDestination(web, c.choice, c.preferred)).toBe(c.expected);
  },
);

it.each(["preferred", "other"] as const)("never opens an email link built in (%s)", (choice) => {
  expect(linkDestination(mail, choice, "builtIn")).toBe("system");
});

it("lists the preferred destination first in the link menu", () => {
  expect(menuDestinations(web, "builtIn")).toEqual(["builtIn", "system"]);
  expect(menuDestinations(web, "system")).toEqual(["system", "builtIn"]);
});

it("offers only the mail handler for an email link", () => {
  expect(menuDestinations(mail, "builtIn")).toEqual(["system"]);
});
