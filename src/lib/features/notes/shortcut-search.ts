export type ShortcutEntry = { key: string; description: string };

const normalize = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Search the displayed keys and translated descriptions. */
export function filterShortcuts(entries: ShortcutEntry[], query: string): ShortcutEntry[] {
  const needle = normalize(query.trim());
  return entries.filter(
    ({ key, description }) =>
      normalize(key).includes(needle) || normalize(description).includes(needle),
  );
}
