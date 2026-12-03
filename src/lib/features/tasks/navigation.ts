/** Visible tree rows; task IDs identify their note and ordinal, independently of mutable text. */
export type TaskRow = { id: string; group: string; kind: "group" | "task"; taskId?: string };
export type Navigation = { index: number; collapse?: boolean };

/** -1 returns to quick-add. Collapse/expand is an effect applied by the caller. */
export function navigateTasks(
  rows: readonly TaskRow[],
  index: number,
  key: string,
  collapsed: ReadonlySet<string>,
  pageSize: number,
): Navigation | null {
  if (!rows.length) return key === "Escape" ? { index: -1 } : null;
  const at = Math.max(0, Math.min(index, rows.length - 1));
  const row = rows[at];
  switch (key) {
    case "Escape":
      return { index: -1 };
    case "ArrowUp":
      return { index: at - 1 };
    case "ArrowDown":
      return { index: Math.min(rows.length - 1, index + 1) };
    case "Home":
      return { index: 0 };
    case "End":
      return { index: rows.length - 1 };
    case "PageUp":
      return { index: Math.max(0, at - Math.max(1, pageSize)) };
    case "PageDown":
      return { index: Math.min(rows.length - 1, at + Math.max(1, pageSize)) };
    case "ArrowLeft":
      return row.kind === "group"
        ? { index: at, collapse: true }
        : { index: rows.findIndex((item) => item.kind === "group" && item.group === row.group) };
    case "ArrowRight":
      if (row.kind === "task") return { index: at };
      return collapsed.has(row.group)
        ? { index: at, collapse: false }
        : { index: rows[at + 1]?.group === row.group ? at + 1 : at };
    default:
      return null;
  }
}

/**
 * Ctrl+↑/↓, as in Notes: the start of the previous/next group — its first task, or its header when
 * collapsed. An expanded header sits just before its own group, so ↓ enters it.
 */
export function jumpGroup(
  rows: readonly TaskRow[],
  index: number,
  delta: -1 | 1,
  collapsed: ReadonlySet<string>,
): number {
  if (!rows.length) return -1;
  const at = Math.max(0, Math.min(index, rows.length - 1));
  const headers = rows.flatMap((row, i) => (row.kind === "group" ? [i] : []));
  const group = headers.findIndex((i) => rows[i].group === rows[at].group);
  const onOpenHeader = rows[at].kind === "group" && !collapsed.has(rows[at].group);
  const target = Math.max(
    0,
    Math.min(headers.length - 1, delta > 0 ? (onOpenHeader ? group : group + 1) : group - 1),
  );
  const header = headers[target];
  const first = rows[header + 1];
  return first?.kind === "task" && first.group === rows[header].group ? header + 1 : header;
}

/** Keep identity across edits/reordering; hidden tasks fall back to their header, removed rows nearby. */
export function reconcileTaskSelection(
  rows: readonly TaskRow[],
  previous: TaskRow | null,
  index: number,
): number {
  if (!rows.length) return -1;
  const same = previous ? rows.findIndex((row) => row.id === previous.id) : -1;
  if (same >= 0) return same;
  const moved = previous?.taskId ? rows.findIndex((row) => row.taskId === previous.taskId) : -1;
  if (moved >= 0) return moved;
  const parent = previous
    ? rows.findIndex((row) => row.kind === "group" && row.group === previous.group)
    : -1;
  if (previous?.kind === "task" && parent >= 0) return parent;
  return Math.max(0, Math.min(index, rows.length - 1));
}
