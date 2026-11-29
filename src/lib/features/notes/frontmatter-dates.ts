import { frontmatter } from "./markdown";
import { metadataDate } from "./query-date";

/** Only timestamp values change; unrelated YAML and each existing line terminator stay intact. */
export function recordDates(
  text: string,
  enabled: boolean,
  now = new Date(),
  updateExisting = true,
  created = now,
): string {
  const bom = text.startsWith("\uFEFF") ? "\uFEFF" : "";
  const body = text.slice(bom.length);
  const lines = body.split(/(?<=\r\n|\n|\r(?!\n))/);
  const bare = (n: number) => lines[n - 1].replace(/\r?\n$|\r$/, "");
  const meta = frontmatter(bare, lines.length);
  const stamp = now.toISOString().replace(/\.\d{3}Z$/, "Z");
  const creation = created.toISOString().replace(/\.\d{3}Z$/, "Z");
  const newline = body.match(/\r\n|\n|\r/)?.[0] ?? "\n";
  if (!meta) {
    // An unterminated frontmatter block is unsupported YAML, never wrap it in another block.
    if (!enabled || bare(1) === "---") return text;
    return `${bom}---${newline}created: ${creation}${newline}updated: ${stamp}${newline}---${newline}${body}`;
  }
  const positions = new Map<string, number>();
  for (let n = 2; n < meta.end; n++) {
    const key = bare(n).match(/^(['"]?)(created|updated|modified|lastmod)\1[ \t]*:/);
    if (key) positions.set(key[2], n - 1);
  }
  const keys = ["updated", "modified", "lastmod"] as const;
  const scalarDate = (key: (typeof keys)[number]) => {
    const at = positions.get(key);
    if (at === undefined || metadataDate(meta[key]) === null) return false;
    // Even a date-looking scalar is unsafe to replace if YAML continues below it.
    for (let n = at + 1; n < meta.end - 1; n++) {
      const next = bare(n + 1);
      if (!next.trim() || next.trimStart().startsWith("#")) continue;
      return !/^[ \t]/.test(next);
    }
    return true;
  };
  const key = keys.find(scalarDate);
  const additions: string[] = [];
  if (enabled && !positions.has("created")) additions.push(`created: ${creation}${newline}`);
  const at = key ? positions.get(key) : undefined;
  if (key && at !== undefined && updateExisting) {
    const ending = lines[at].match(/\r\n$|\n$|\r$/)?.[0] ?? "";
    const comment = bare(at + 1).match(/\s+#.*$/)?.[0] ?? "";
    lines[at] = `${key}: ${stamp}${comment}${ending}`;
  } else if (
    !key &&
    enabled &&
    !positions.has("updated") &&
    (updateExisting || !keys.some((key) => positions.has(key)))
  )
    additions.push(`updated: ${stamp}${newline}`);
  lines.splice(1, 0, ...additions);
  return bom + lines.join("");
}

/** Autosaves do not end a session. A failed leave reuses its timestamp instead of stamping again. */
export class DateSession {
  #base: string;
  #finished = false;
  constructor(
    text: string,
    private created: Date,
  ) {
    this.#base = text;
  }
  finish(
    text: string,
    enabled: boolean,
    now = new Date(),
    repair?: (text: string) => string,
  ): string {
    if (text === this.#base) return text;
    if (this.#finished) return repair?.(text) ?? text;
    this.#finished = true;
    return recordDates(repair?.(text) ?? text, enabled, now, true, this.created);
  }
}

/** New notes keep dates supplied by the source, filling only absent keys. */
export const seedDates = (text: string, enabled: boolean, now = new Date()) =>
  enabled ? recordDates(text, true, now, false) : text;
