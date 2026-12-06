import type { MessageKey } from "../../i18n";
import { formattingShortcuts } from "./formatting";

/** The activation shortcut is not here: it can change; see `activation.svelte.ts`. */
export const panelShortcuts: [string, MessageKey][] = [
  ["Ctrl+Tab / Ctrl+Shift+Tab", "shortcut.mode"],
  ["Ctrl+1…5", "shortcut.tab"],
  ["Ctrl+PgUp / Ctrl+PgDn", "shortcut.scratchpad"],
  ["Ctrl+,", "shortcut.preferences"],
  ["Ctrl+Shift+D", "shortcut.panelPin"],
  ["Ctrl+= / Ctrl+− / Ctrl+0", "shortcut.textSize"],
  ["Ctrl+/", "shortcut.sheet"],
  ["↑ / ↓", "shortcut.arrows"],
  ["Ctrl+↑ / Ctrl+↓", "shortcut.section"],
  ["Alt+↑ / Alt+↓", "shortcut.direct"],
  ["Alt+Shift+↑ / Alt+Shift+↓", "shortcut.reorder"],
  ["PgUp / PgDn", "shortcut.page"],
  ["→ / ←", "shortcut.level"],
  ["Enter", "shortcut.enter"],
  ["Delete", "shortcut.delete"],
  ["Ctrl+Delete", "shortcut.deleteNote"],
  ["Ctrl+M", "shortcut.move"],
  ["Shift+F10", "shortcut.menu"],
  ["Space", "shortcut.imagePreview"],
  ["Ctrl+Enter", "shortcut.create"],
  ["Ctrl+D", "shortcut.pin"],
  ["Ctrl+E", "shortcut.edit"],
  ["Ctrl+F", "shortcut.find"],
  ["Ctrl+Shift+K", "shortcut.spaces"],
  ["Alt+1…9", "shortcut.space"],
  // Search clearing also works outside fields; editors keep word deletion.
  ["Ctrl+Backspace", "shortcut.clearSearch"],
  ["Esc", "shortcut.escape"],
];

export const taskShortcuts: [string, MessageKey][] = [
  ["↓ / Esc", "shortcut.tasks.list"],
  ["↑ / ↓ / Home / End", "shortcut.tasks.move"],
  ["PgUp / PgDn", "shortcut.tasks.page"],
  ["Ctrl+↑ / Ctrl+↓", "shortcut.tasks.group"],
  ["← / →", "shortcut.tasks.groups"],
  ["Space", "shortcut.tasks.complete"],
  ["Enter", "shortcut.tasks.edit"],
  ["Ctrl+Enter", "shortcut.tasks.note"],
  ["Ctrl+Space", "shortcut.tasks.suggest"],
];

export const editorShortcuts: { key: string; description: MessageKey; level?: number }[] = [
  ...formattingShortcuts.map(({ key, description, level }) => ({
    key: (key ?? "").replaceAll("-", "+").replace(/\b[a-z]\b/g, (key) => key.toUpperCase()),
    description,
    level,
  })),
  { key: "Enter / Backspace", description: "shortcut.continue" },
  { key: "Tab / Shift+Tab", description: "shortcut.indent" },
  { key: "Ctrl+;", description: "shortcut.property" },
  { key: "/", description: "shortcut.slash" },
  { key: "Alt+Shift+A", description: "shortcut.cycleCase" },
  { key: "Ctrl+F / Ctrl+H", description: "shortcut.noteFind" },
  { key: "F3 / Shift+F3", description: "shortcut.noteNext" },
  { key: "Ctrl+D", description: "shortcut.occurrence" },
  { key: "Ctrl+Shift+[ / Ctrl+Shift+]", description: "shortcut.foldSection" },
  { key: "Alt+Shift+↑ / Alt+Shift+↓", description: "shortcut.moveSection" },
  { key: "Alt+click", description: "shortcut.cursor" },
  { key: "Ctrl+click", description: "shortcut.openLink" },
];
