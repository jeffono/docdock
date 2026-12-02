<script lang="ts">
import { onMount } from "svelte";
import { t } from "../../i18n";
import { panelClose } from "../../ipc";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import TextField from "../../ui/TextField.svelte";
import {
  filterTasks,
  type ListedTask,
  listTasks,
  localDay,
  type TaskOutcome,
  type TaskSource,
} from "./source";
import { groupTasks, quickAdd } from "./tasks";

let {
  active = false,
  sources,
  ontoggle,
  onadd,
  onopen,
}: {
  active?: boolean;
  /** The notes to gather from, or null while the folder cannot be read; reactive. */
  sources: () => TaskSource[] | null;
  ontoggle: (task: ListedTask, today: string) => Promise<TaskOutcome>;
  onadd: (line: string) => Promise<TaskOutcome>;
  onopen: (path: string) => void;
} = $props();

let input = $state<HTMLInputElement>();
let query = $state("");
let error = $state("");
let adding = $state(false);
let today = $state(localDay());
/** Tasks toggled here and not yet read back from disk, by `key`, with the state they were set to. */
let toggled = $state(new Map<string, boolean>());

const key = (task: ListedTask) => `${task.path}\n${task.ordinal}\n${task.raw}`;
const shown = $derived(sources());
const all = $derived(shown ? listTasks(shown) : []);
const matching = $derived(filterTasks(all, query));
const groups = $derived(groupTasks(matching, today));
const doneToday = $derived(
  matching.filter((task) => task.status === "done" && task.done === today),
);
const sections = $derived([
  ["tasks.overdue", groups.overdue],
  ["tasks.today", groups.today],
  ["tasks.upcoming", groups.upcoming],
  ["tasks.undated", groups.undated],
  ["tasks.doneToday", doneToday],
] as const);
const empty = $derived(sections.every(([, tasks]) => tasks.length === 0));

// A toggle shows at once; once the note is read back, its line changed and the key is gone.
$effect(() => {
  const present = new Set(all.map(key));
  const kept = [...toggled].filter(([k]) => present.has(k));
  if (kept.length !== toggled.size) toggled = new Map(kept);
});

onMount(() => {
  // Groups move to the next day after midnight, and after the machine resumes.
  const clock = window.setInterval(() => {
    today = localDay();
  }, 30_000);
  return () => window.clearInterval(clock);
});

export function focusSearch() {
  input?.focus();
  input?.select();
}
export function searchFocused() {
  return document.activeElement === input;
}

function report(outcome: TaskOutcome) {
  if (outcome === "editing") error = t("tasks.editing");
  else if (outcome === "conflict") error = t("tasks.changed");
  else if (outcome === "unsupported") error = t("tasks.unsupported");
}

async function toggle(task: ListedTask) {
  const k = key(task);
  if (toggled.has(k)) return;
  error = "";
  toggled = new Map(toggled).set(k, task.status !== "done");
  try {
    const outcome = await ontoggle(task, localDay());
    report(outcome);
    if (outcome !== "saved") {
      const next = new Map(toggled);
      next.delete(k);
      toggled = next;
    }
  } catch (e) {
    const next = new Map(toggled);
    next.delete(k);
    toggled = next;
    error = String((e as { message?: string }).message ?? e);
  }
}

async function add() {
  const sent = query;
  const line = quickAdd(sent, localDay());
  if (!line || adding) return;
  adding = true;
  error = "";
  try {
    const outcome = await onadd(line);
    report(outcome);
    // Text typed while it was saving is a new draft, kept.
    if (outcome === "saved" && query === sent) query = "";
  } finally {
    adding = false;
  }
}

function onkeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (query) query = "";
    else void panelClose();
    return;
  }
  if (event.key === "Enter" && !event.isComposing && !event.shiftKey && !event.altKey) {
    event.preventDefault();
    void add();
  }
}

/** A date as a short label: Today, Tomorrow, Yesterday, else day and month, with the year if not this one. */
function day(value: string): string {
  const offset = Math.round((Date.parse(value) - Date.parse(today)) / 86_400_000);
  if (offset === 0) return t("tasks.dayToday");
  if (offset === 1) return t("tasks.dayTomorrow");
  if (offset === -1) return t("tasks.dayYesterday");
  const [year, month, date] = value.split("-").map(Number);
  return new Date(year, month - 1, date).toLocaleDateString(document.documentElement.lang || "en", {
    day: "numeric",
    month: "short",
    ...(value.slice(0, 4) === today.slice(0, 4) ? {} : { year: "numeric" }),
  });
}

/** The date a task is listed by, and what it is. */
function when(task: ListedTask): { label: string; title: string } | null {
  if (task.due) return { label: day(task.due), title: t("tasks.due", { date: task.due }) };
  if (task.scheduled)
    return { label: day(task.scheduled), title: t("tasks.scheduled", { date: task.scheduled }) };
  if (task.start && task.start > today)
    return { label: day(task.start), title: t("tasks.starts", { date: task.start }) };
  return null;
}
</script>

<section class="tasks-tab" hidden={!active} aria-label={t("tasks.label")}>
  <div class="tools">
    <div class="field">
      <TextField
        bind:ref={input}
        bind:value={query}
        placeholder={t("tasks.placeholder")}
        aria-label={t("tasks.field")}
        disabled={!shown}
        {onkeydown}
      />
      {#if query}
        <div class="clear">
          <IconButton quiet icon="x" label={t("tasks.clear")} onclick={() => { query = ""; input?.focus(); }} />
        </div>
      {/if}
    </div>
    <IconButton quiet icon="plus" label={t("tasks.add")} disabled={!shown || adding || !quickAdd(query, today)} onclick={() => void add()} />
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="list" role="region" aria-label={t("tasks.list")}>
    {#if !shown}
      <p class="empty">{t("tasks.unavailable")}</p>
    {:else if empty}
      <p class="empty">{t(query.trim() && all.length ? "tasks.noMatches" : "tasks.empty")}</p>
    {:else}
      {#each sections as [heading, tasks] (heading)}
        {#if tasks.length}
          <h2>{t(heading)}</h2>
          <ul>
            {#each tasks as task (key(task))}
              {@const checked = toggled.get(key(task)) ?? task.status === "done"}
              {@const date = when(task)}
              <li class:checked>
                <input
                  type="checkbox"
                  {checked}
                  disabled={toggled.has(key(task))}
                  aria-label={t(checked ? "tasks.reopen" : "tasks.complete", { task: task.description })}
                  onchange={(event) => { event.currentTarget.checked = checked; void toggle(task); }}
                />
                <span class="text">{task.description}</span>
                <span class="meta">
                  {#if task.recurrence}<span class="repeat" title={t("tasks.repeats", { rule: task.recurrence })}><Icon name="repeat" /></span>{/if}
                  {#if date}<span class="date" title={date.title}>{date.label}</span>{/if}
                  <button type="button" class="note" title={t("tasks.open", { note: task.title })} onclick={() => onopen(task.path)}>{task.title}</button>
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      {/each}
    {/if}
  </div>
</section>

<style>
  section[hidden] {
    display: none;
  }

  .tasks-tab {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .tools {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    box-sizing: border-box;
    min-height: var(--size-bar);
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
  }

  .field {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    min-width: 0;
  }

  .field :global(input) {
    padding-right: calc(var(--size-control) + var(--space-1));
  }

  .clear {
    position: absolute;
    right: 1px;
    display: flex;
  }

  .error {
    flex: none;
    margin: 0;
    padding: 0 var(--panel-inset-right) var(--space-2) var(--panel-inset-left);
    color: var(--color-danger);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: var(--space-3);
  }

  .empty {
    margin: 0;
    padding: var(--space-4) var(--panel-inset-right) var(--space-4) var(--panel-inset-left);
    color: var(--color-muted);
  }

  h2 {
    margin: 0;
    padding: var(--space-2) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    color: var(--color-fg);
    font-size: var(--font-size-sm);
    font-weight: 600;
    letter-spacing: calc(-3 * var(--tracking-tight));
    text-transform: uppercase;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: var(--space-2);
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    border-bottom: 1px solid var(--color-line);
    line-height: var(--line-height-tight);
  }

  li:hover {
    background: var(--color-surface);
  }

  input {
    grid-row: span 2;
    width: var(--size-icon);
    height: var(--size-icon);
    margin: 0;
    accent-color: var(--color-accent);
  }

  input:focus-visible,
  .note:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }

  .text {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li.checked .text {
    color: var(--color-muted);
    text-decoration: line-through;
  }

  .meta {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    min-width: 0;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  .repeat {
    display: flex;
  }

  .repeat :global(svg) {
    width: var(--font-size-sm);
    height: var(--font-size-sm);
  }

  .note {
    min-width: 0;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }

  .note:hover {
    color: var(--color-accent);
  }
</style>
