import { expect, it } from "vitest";
import { filterShortcuts } from "./shortcut-search";

const entries = [
  { key: "Ctrl+E", description: "Alternar edição" },
  { key: "Esc", description: "Fechar painel" },
];

it("finds displayed keys without case sensitivity", () => {
  expect(filterShortcuts(entries, "  CTRL+e ")).toEqual([entries[0]]);
});

it("finds translated descriptions without accents and excludes nonmatches", () => {
  expect(filterShortcuts(entries, "EDICAO")).toEqual([entries[0]]);
  expect(filterShortcuts(entries, "missing")).toEqual([]);
  expect(filterShortcuts(entries, " ")).toEqual(entries);
});
