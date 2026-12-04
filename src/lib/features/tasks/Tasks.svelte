<script lang="ts">
import { onMount, tick } from "svelte";
import { errorText, t } from "../../i18n";
import { panelClose, type TaskPreferences } from "../../ipc";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import Menu from "../../ui/Menu.svelte";
import TextField from "../../ui/TextField.svelte";
import "../../ui/suggestions.css";
import {
  dayLabel,
  type Field,
  fieldLabel,
  fields,
  localized,
  presentFields,
  previewQuickAdd,
  priorityLabel,
  valueLabel,
} from "./labels";
import { jumpGroup, navigateTasks, reconcileTaskSelection, type TaskRow } from "./navigation";
import { loadTaskPreferences, setTaskPreferences, taskPreferences } from "./preferences-store";
import {
  filterTasks,
  type ListedTask,
  listTasks,
  localDay,
  type TaskOutcome,
  type TaskSource,
} from "./source";
import {
  matchSuggestions,
  offered,
  quickAddToken,
  type Suggestion,
  taskSuggestions,
  tokenAt,
} from "./suggestions";
import TaskDialog from "./TaskDialog.svelte";
import {
  groupBy,
  quickAdd,
  type TaskChanges,
  type TaskFormat,
  type TaskGroup,
  type TaskGrouping,
  type TaskOrder,
} from "./tasks";

let {
  active = false,
  sources,
  ontoggle,
  onupdate,
  onadd,
  onopen,
}: {
  active?: boolean;
  /** The notes to gather from, or null while the folder cannot be read; reactive. */
  sources: () => TaskSource[] | null;
  ontoggle: (task: ListedTask, today: string, format: TaskFormat) => Promise<TaskOutcome>;
  onupdate: (task: ListedTask, changes: TaskChanges, format: TaskFormat) => Promise<TaskOutcome>;
  onadd: (line: string) => Promise<TaskOutcome>;
  onopen: (path: string) => void;
} = $props();

const groupings: TaskGrouping[] = ["date", "note", "folder", "tag", "priority"];
const orders: TaskOrder[] = ["date", "priority", "position"];
const defaults: TaskPreferences = {
  format: "emoji",
  grouping: "date",
  order: "date",
  completed: "own",
};

let input = $state<HTMLInputElement>();
let query = $state("");
let caret = $state(0);
let focused = $state(false);
let error = $state("");
let adding = $state(false);
let today = $state(localDay());
/** Tasks toggled here and not yet read back from disk, by `key`, with the state they were set to. */
let toggled = $state(new Map<string, boolean>());
/** Collapsed groups, by grouping and key, for this session. */
let collapsed = $state(new Set<string>());
let completedExpanded = $state(new Set<string>());
const completedId = (group: string) => `${group}:completed`;
/** Suggestions: shown for a `field:` token, for the empty focused field, or on Ctrl+Space. */
let asked = $state(false);
let dismissed = $state(false);
let selection = $state(0);
/** The options menu shows the fields, or one field's values. */
let optionsField = $state<Field | null>(null);
let optionsMenu: Menu;
let optionsButton = $state<HTMLElement>();
let viewMenu: Menu;
let viewButton = $state<HTMLButtonElement>();
let viewOpen = $state(false);
let dialog: TaskDialog;
let list: HTMLDivElement;
let selected = $state<TaskRow | null>(null);
let selectedIndex = $state(0);
const treeId = $props.id();
const taskId = (group: string, task: ListedTask) =>
  JSON.stringify([group, task.path, task.ordinal]);

const preferences = $derived($taskPreferences ?? defaults);
const key = (task: ListedTask) => `${task.path}\n${task.ordinal}\n${task.raw}`;
const shown = $derived(sources());
const all = $derived(shown ? listTasks(shown) : []);
const matching = $derived(filterTasks(all, query));
const groups = $derived(
  groupBy(
    matching,
    preferences.grouping,
    preferences.order,
    today,
    preferences.completed === "each",
  ),
);
const doneToday = $derived(
  matching.filter((task) => task.status === "done" && task.done === today),
);
const viewGroups = $derived([
  ...groups.map((group) => ({
    id: `${group.kind}:${group.key}`,
    label: groupLabel(group),
    tasks: group.tasks,
    completed: group.completed,
  })),
  ...(preferences.completed === "own" && doneToday.length
    ? [{ id: "done", label: t("tasks.doneToday"), tasks: doneToday, completed: [] as ListedTask[] }]
    : []),
]);
const empty = $derived(viewGroups.length === 0);
const closedRows = $derived(
  new Set([
    ...collapsed,
    ...viewGroups
      .filter((group) => !completedExpanded.has(completedId(group.id)))
      .map((group) => completedId(group.id)),
  ]),
);
const taskRows = (tasks: ListedTask[], group: string, parent = group) =>
  tasks.map((task) => ({
    id: taskId(group, task),
    group,
    parent,
    kind: "task" as const,
    taskId: JSON.stringify([task.path, task.ordinal]),
    task,
  }));
const rows = $derived(
  viewGroups.flatMap((group) => [
    { id: group.id, group: group.id, kind: "group" as const },
    ...(collapsed.has(group.id)
      ? []
      : [
          ...taskRows(group.tasks, group.id),
          ...(group.completed.length
            ? [
                { id: completedId(group.id), group: group.id, kind: "completed" as const },
                ...(completedExpanded.has(completedId(group.id))
                  ? taskRows(group.completed, group.id, completedId(group.id))
                  : []),
              ]
            : []),
        ]),
  ]),
);
const currentIndex = $derived(reconcileTaskSelection(rows, selected, selectedIndex));
const current = $derived(rows[currentIndex]);
$effect(() => {
  selected = current ?? null;
  selectedIndex = currentIndex;
});
$effect(() => {
  void current;
  if (list && document.activeElement === list) {
    void tick().then(() => activeRow()?.scrollIntoView({ block: "nearest" }));
  }
});
const catalog = $derived(localized(taskSuggestions(today), today));
const preview = $derived(previewQuickAdd(query, today));

type Starter = { kind: "field"; field: Field };
type Item = Starter | { kind: "value"; suggestion: Suggestion };
const token = $derived(tokenAt(query, caret));
const items = $derived.by((): Item[] => {
  if (!focused || dismissed) return [];
  const present = presentFields(preview ?? {});
  if (query.trim() === "" || (asked && token.text === ""))
    return fields.filter((field) => !present.has(field)).map((field) => ({ kind: "field", field }));
  const typed = token.text.replace(/"/g, "");
  if (!typed.includes(":") && !asked) return [];
  // `due:tom` matches the keyword "due tomorrow"; the token's own field stays offered.
  const search = typed.replace(/:/g, " ");
  const field = typed.split(":")[0] as Field;
  const own = new Set([...present].filter((value) => value !== field));
  return offered(matchSuggestions(catalog, search, own))
    .slice(0, 12)
    .map((suggestion) => ({ kind: "value", suggestion }));
});
$effect(() => {
  void items;
  selection = 0;
});

// A toggle shows at once; once the note is read back, its line changed and the key is gone.
$effect(() => {
  const present = new Set(all.map(key));
  const kept = [...toggled].filter(([k]) => present.has(k));
  if (kept.length !== toggled.size) toggled = new Map(kept);
});

onMount(() => {
  void loadTaskPreferences().catch((e) => {
    error = errorText(e);
  });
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
  const forget = () => {
    const next = new Map(toggled);
    next.delete(k);
    toggled = next;
  };
  try {
    const outcome = await ontoggle(task, localDay(), preferences.format);
    report(outcome);
    if (outcome !== "saved") forget();
  } catch (e) {
    forget();
    error = errorText(e);
  }
}

async function edit(task: ListedTask, row: Element | null) {
  const changes = await dialog.edit(task, row?.getBoundingClientRect());
  if (!changes || Object.keys(changes).length === 0) return;
  error = "";
  try {
    report(await onupdate(task, changes, preferences.format));
  } catch (e) {
    error = errorText(e);
  }
}

async function add() {
  const sent = query;
  const line = quickAdd(sent, localDay(), preferences.format);
  if (!line || adding) return;
  adding = true;
  error = "";
  try {
    const outcome = await onadd(line);
    report(outcome);
    // Text typed while it was saving is a new draft, kept.
    if (outcome === "saved" && query === sent) query = "";
  } catch (e) {
    error = errorText(e);
  } finally {
    adding = false;
  }
}

/** Puts `text` in place of the token under the caret, or at the end, then a space. */
async function insert(text: string, replace = true) {
  const range = replace ? token : { from: query.length, to: query.length };
  const before = query.slice(0, range.from);
  const lead = before && !/\s$/.test(before) ? " " : "";
  const after = query.slice(range.to).replace(/^\s+/, "");
  query = `${before}${lead}${text}${text.endsWith(":") ? "" : " "}${after}`;
  caret = before.length + lead.length + text.length + (text.endsWith(":") ? 0 : 1);
  asked = false;
  dismissed = false;
  await tick();
  input?.focus();
  input?.setSelectionRange(caret, caret);
}

function accept(item: Item) {
  void insert(item.kind === "field" ? `${item.field}:` : quickAddToken(item.suggestion));
}

function track() {
  caret = input?.selectionStart ?? query.length;
}

function onkeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  const plain = !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;
  // ↓ walks the suggestions first and enters the task list past the last one.
  if (
    plain &&
    event.key === "ArrowDown" &&
    rows.length &&
    (!items.length || selection === items.length - 1)
  ) {
    event.preventDefault();
    list?.focus();
    activeRow()?.scrollIntoView({ block: "nearest" });
    return;
  }
  // Ctrl+↓, as in the list, puts suggestions away and jumps to the first group's start.
  if (
    event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    !event.shiftKey &&
    event.key === "ArrowDown" &&
    rows.length
  ) {
    event.preventDefault();
    dismissed = true;
    asked = false;
    const index = rows[1]?.kind === "task" && rows[1].group === rows[0].group ? 1 : 0;
    selected = rows[index];
    selectedIndex = index;
    list?.focus();
    void tick().then(() => activeRow()?.scrollIntoView({ block: "nearest" }));
    return;
  }
  if (event.ctrlKey && event.key === " ") {
    event.preventDefault();
    asked = true;
    dismissed = false;
    return;
  }
  if (items.length && plain) {
    if (["ArrowDown", "ArrowUp"].includes(event.key)) {
      event.preventDefault();
      selection = (selection + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
      return;
    }
    // Enter adds the task when the list only offers fields for an empty or finished word.
    const choosing = query.trim() === "" || asked || token.text.includes(":");
    if (event.key === "Tab" || (event.key === "Enter" && choosing)) {
      event.preventDefault();
      accept(items[selection] ?? items[0]);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      dismissed = true;
      asked = false;
      return;
    }
  }
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (query) query = "";
    else void panelClose();
    return;
  }
  if (event.key === "Enter" && !event.shiftKey && !event.altKey) {
    event.preventDefault();
    void add();
  }
}

async function showOptions(field: Field | null) {
  optionsField = field;
  await tick();
  optionsMenu.show({ from: optionsButton?.querySelector("button") });
}

async function changeView(change: Partial<TaskPreferences>) {
  error = "";
  try {
    await setTaskPreferences(preferences, change);
  } catch (e) {
    error = errorText(e);
  }
}

function groupLabel(group: TaskGroup<ListedTask>): string {
  if (group.kind === "date") return t(`tasks.${group.key}` as "tasks.today");
  if (group.kind === "note") return (group.tasks[0] ?? group.completed[0])?.title ?? group.key;
  if (group.kind === "folder") return group.key || t("tasks.rootFolder");
  if (group.kind === "tag") return group.key ? `#${group.key}` : t("tasks.noTag");
  return priorityLabel(group.key as ListedTask["priority"]);
}

function toggleGroup(id: string) {
  const next = new Set(collapsed);
  if (!next.delete(id)) next.add(id);
  collapsed = next;
}

function toggleCompleted(id: string) {
  const next = new Set(completedExpanded);
  if (!next.delete(id)) next.add(id);
  completedExpanded = next;
}

function toggleHeader(row: TaskRow) {
  if (row.kind === "completed") toggleCompleted(row.id);
  else toggleGroup(row.group);
}

function activeRow() {
  const row = document.getElementById(`${treeId}-row-${currentIndex}`);
  if (current?.kind === "completed") return row?.querySelector(".completed-row") ?? null;
  return current?.kind === "group" ? (row?.querySelector("h2") ?? null) : row;
}

function choose(id: string) {
  const index = rows.findIndex((row) => row.id === id);
  if (index < 0) return;
  selected = rows[index];
  selectedIndex = index;
}

function listKey(event: KeyboardEvent) {
  if (
    event.isComposing ||
    event.defaultPrevented ||
    dialog?.isOpen() ||
    event.altKey ||
    event.metaKey ||
    event.shiftKey
  )
    return;
  if (event.ctrlKey) {
    if ((event.key === "ArrowUp" || event.key === "ArrowDown") && rows.length) {
      event.preventDefault();
      event.stopPropagation();
      const index = jumpGroup(rows, currentIndex, event.key === "ArrowUp" ? -1 : 1, collapsed);
      selected = rows[index];
      selectedIndex = index;
      void tick().then(() => activeRow()?.scrollIntoView({ block: "nearest" }));
      return;
    }
    if (event.key === "Enter" && current && "task" in current) {
      event.preventDefault();
      event.stopPropagation();
      onopen(current.task.path);
    }
    return;
  }
  // Pointer actions select their row; navigation brings focus back to the tree.
  const elements = [...list.querySelectorAll<HTMLElement>("[data-task-row]")];
  const inPage = elements.filter((row) => {
    const bounds = row.getBoundingClientRect();
    const viewport = list.getBoundingClientRect();
    return bounds.bottom > viewport.top && bounds.top < viewport.bottom;
  }).length;
  const move = navigateTasks(rows, currentIndex, event.key, closedRows, inPage - 1);
  if (move) {
    event.preventDefault();
    event.stopPropagation();
    if (move.index < 0) {
      input?.focus();
      return;
    }
    if (move.collapse !== undefined && current && closedRows.has(current.id) !== move.collapse)
      toggleHeader(current);
    selected = rows[move.index];
    selectedIndex = move.index;
    list.focus({ preventScroll: true });
    void tick().then(() => activeRow()?.scrollIntoView({ block: "nearest" }));
    return;
  }
  if ((event.key === "Enter" || event.key === " ") && current) {
    event.preventDefault();
    event.stopPropagation();
    list.focus({ preventScroll: true });
    if (current.kind !== "task") toggleHeader(current);
    else if ("task" in current) {
      if (event.key === " ") void toggle(current.task);
      else void edit(current.task, activeRow());
    }
  }
}

/** The date a task is listed by, and what it is. */
function when(task: ListedTask): { label: string; title: string } | null {
  if (task.due)
    return { label: dayLabel(task.due, today), title: t("tasks.due", { date: task.due }) };
  if (task.scheduled)
    return {
      label: dayLabel(task.scheduled, today),
      title: t("tasks.scheduled", { date: task.scheduled }),
    };
  if (task.start && task.start > today)
    return { label: dayLabel(task.start, today), title: t("tasks.starts", { date: task.start }) };
  return null;
}
</script>

{#snippet row(task: ListedTask, group: string)}
  {@const checked = toggled.get(key(task)) ?? task.status === "done"}
  {@const date = when(task)}
  <li class:checked class:selected={current?.id === taskId(group, task)}
    role="treeitem" aria-selected={current?.id === taskId(group, task)} aria-checked={checked}
    aria-label={task.description} id={`${treeId}-row-${rows.findIndex((row) => row.id === taskId(group, task))}`}
    data-task-row={rows.findIndex((row) => row.id === taskId(group, task))}>

    <input
      tabindex="-1"
      type="checkbox"
      {checked}
      disabled={toggled.has(key(task))}
      aria-label={t(checked ? "tasks.reopen" : "tasks.complete", { task: task.description })}
      onchange={(event) => { event.currentTarget.checked = checked; void toggle(task); }}
    />
    <span class="text">{task.description}</span>
    <span class="actions"><IconButton tabindex={-1} quiet icon="pencil" label={t("tasks.edit", { task: task.description })} onclick={() => void edit(task, document.activeElement?.closest("li") ?? null)} /></span>
    <span class="meta">
      {#if task.priority !== "none"}<span class="priority">{priorityLabel(task.priority)}</span>{/if}
      {#if task.recurrence}<span class="repeat" title={t("tasks.repeats", { rule: task.recurrence })}><Icon name="repeat" /></span>{/if}
      {#if date}<span class="date" title={date.title}>{date.label}</span>{/if}
      {#if preferences.grouping !== "note"}<button type="button" class="note" tabindex="-1" title={t("tasks.open", { note: task.title })} onclick={() => onopen(task.path)}>{task.title}</button>{/if}
    </span>
  </li>
{/snippet}

<section class="tasks-tab" hidden={!active} aria-label={t("tasks.label")}>
  <div class="tools suggestion-anchor">
    <div class="field">
      <TextField
        bind:ref={input}
        bind:value={query}
        placeholder={t("tasks.placeholder")}
        aria-label={t("tasks.field")}
        role="combobox"
        aria-expanded={items.length > 0}
        aria-controls={items.length ? "task-suggestions" : undefined}
        aria-activedescendant={items.length ? `task-suggestion-${selection}` : undefined}
        aria-autocomplete="list"
        disabled={!shown}
        {onkeydown}
        oninput={track}
        onclick={track}
        onkeyup={track}
        onfocus={() => { focused = true; dismissed = false; }}
        onblur={() => { focused = false; asked = false; }}
      />
      {#if query}
        <div class="clear">
          <IconButton quiet icon="x" label={t("tasks.clear")} onclick={() => { query = ""; input?.focus(); }} />
        </div>
      {/if}
    </div>
    <span class="options" bind:this={optionsButton}><IconButton quiet icon="calendar" label={t("tasks.options")} disabled={!shown} onclick={() => void showOptions(null)} /></span>
    <IconButton quiet icon="plus" label={t("tasks.add")} disabled={!shown || adding || !quickAdd(query, today)} onclick={() => void add()} />
    {#if items.length}
      <div class="suggestion-surface suggestion-popover" id="task-suggestions" role="listbox" aria-label={t("tasks.suggestions")}>
        {#each items as item, index (item.kind === "field" ? item.field : item.suggestion.id)}
          <button id={`task-suggestion-${index}`} role="option" aria-selected={selection === index} class="suggestion" class:selected={selection === index} tabindex="-1" onpointerdown={(event) => event.preventDefault()} onclick={() => accept(item)}
            {@attach (element) => { if (selection === index) element.scrollIntoView({ block: "nearest" }); }}>
            {#if item.kind === "field"}
              <span class="token">{item.field}:</span><small>{fieldLabel(item.field)}</small>
            {:else}
              <span>{fieldLabel(item.suggestion.field)} · {valueLabel(item.suggestion, today)}</span><small class="token">{quickAddToken(item.suggestion)}</small>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
  <div class="status">
    {#if preview && query.trim()}
      <p class="preview" aria-live="polite">
        <span class="sr-only">{t("tasks.preview")}</span>
        {#if preview.priority !== "none"}<span class="chip">{fieldLabel("priority")}: {priorityLabel(preview.priority)}</span>{/if}
        {#if preview.recurrence}<span class="chip"><Icon name="repeat" />{preview.recurrence}</span>{/if}
        {#if preview.start}<span class="chip">{fieldLabel("start")}: {dayLabel(preview.start, today)}</span>{/if}
        {#if preview.scheduled}<span class="chip">{fieldLabel("scheduled")}: {dayLabel(preview.scheduled, today)}</span>{/if}
        {#if preview.due}<span class="chip">{fieldLabel("due")}: {dayLabel(preview.due, today)}</span>{/if}
      </p>
    {/if}
    <button bind:this={viewButton} class="view" aria-haspopup="menu" aria-expanded={viewOpen} aria-label={t("tasks.view")} title={t("tasks.view")} disabled={!shown} onclick={() => viewOpen ? viewMenu.close() : viewMenu.show({ from: viewButton })}>
      {t("tasks.viewLabel", { group: t(`tasks.group.${preferences.grouping}`), order: t(`tasks.order.${preferences.order}`) })}
    </button>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="list" bind:this={list} role="tree" tabindex={rows.length ? 0 : -1} aria-label={t("tasks.list")}
    aria-activedescendant={current ? `${treeId}-row-${currentIndex}` : undefined} onkeydown={listKey}
    onfocus={(event) => { if (event.target === list) activeRow()?.scrollIntoView({ block: "nearest" }); }}
    onclick={(event) => {
      const target = event.target instanceof Element ? event.target.closest("[data-task-row]") : null;
      if (target instanceof HTMLElement) {
        const index = Number(target.dataset.taskRow);
        if (rows[index]) choose(rows[index].id);
      }
    }}>

    {#if !shown}
      <p class="empty">{t("tasks.unavailable")}</p>
    {:else if empty}
      <p class="empty">{t(query.trim() && all.length ? "tasks.noMatches" : "tasks.empty")}</p>
    {:else}
      {#each viewGroups as group (group.id)}
        {@const closed = collapsed.has(group.id)}
        <div class="task-group" role="treeitem" aria-expanded={!closed}
          aria-selected={current?.id === group.id} aria-label={group.label}
          id={`${treeId}-row-${rows.findIndex((row) => row.id === group.id)}`}>
        <h2 class:selected={current?.id === group.id} data-task-row={rows.findIndex((row) => row.id === group.id)}>

          <button tabindex="-1" class="group" aria-expanded={!closed} title={t(closed ? "tasks.expand" : "tasks.collapse", { group: group.label })} onclick={() => toggleGroup(group.id)}>
            <Icon name={closed ? "chevronRight" : "chevronDown"} /><span>{group.label}</span><small>{group.tasks.length + group.completed.length}</small>
          </button>
          {#if preferences.grouping === "note" && group.id.startsWith("note:")}<button type="button" class="note" tabindex="-1" title={t("tasks.open", { note: group.label })} onclick={() => onopen((group.tasks[0] ?? group.completed[0]).path)}><Icon name="arrowRight" /></button>{/if}
        </h2>
        {#if !closed}
          <ul role="group">
            {#each group.tasks as task (key(task))}{@render row(task, group.id)}{/each}
            {#if group.completed.length}
              {@const id = completedId(group.id)}
              {@const expanded = completedExpanded.has(id)}
              <li class="completed-section" id={`${treeId}-row-${rows.findIndex((row) => row.id === id)}`} role="treeitem" aria-expanded={expanded} aria-selected={current?.id === id} aria-label={t("tasks.completed.count", { count: group.completed.length })}>
                <button type="button" tabindex="-1" class="completed-row" class:selected={current?.id === id}
                  data-task-row={rows.findIndex((row) => row.id === id)}
                  onclick={() => toggleCompleted(id)}>
                  <Icon name={expanded ? "chevronDown" : "chevronRight"} />
                  {t("tasks.completed.count", { count: group.completed.length })}
                </button>
                {#if expanded}<ul role="group">{#each group.completed as task (key(task))}{@render row(task, group.id)}{/each}</ul>{/if}
              </li>
            {/if}
          </ul>
        {/if}
        </div>
      {/each}
    {/if}
  </div>
  <Menu bind:this={optionsMenu} class="task-options" label={t("tasks.options")}>
    {#if optionsField === null}
      {#each fields as field}
        <button role="menuitem" tabindex="-1" onclick={() => void showOptions(field)}>{fieldLabel(field)}<Icon name="chevronRight" /></button>
      {/each}
    {:else}
      <button role="menuitem" tabindex="-1" onclick={() => void showOptions(null)}><Icon name="arrowLeft" />{t("tasks.options.back")}</button>
      <hr />
      {#each catalog.filter((suggestion, index) => suggestion.field === optionsField && catalog.findIndex((other) => other.field === suggestion.field && other.value === suggestion.value) === index) as suggestion (suggestion.id)}
        <button role="menuitem" tabindex="-1" onclick={() => void insert(quickAddToken(suggestion), false)}>{valueLabel(suggestion, today)}{#if suggestion.field !== "repeat" && suggestion.field !== "priority"}<small>{suggestion.value}</small>{/if}</button>
      {/each}
      {#if optionsField !== "repeat" && optionsField !== "priority"}
        <button role="menuitem" tabindex="-1" onclick={() => void insert(`${optionsField}:`, false)}>{t("tasks.options.otherDate")}</button>
      {/if}
    {/if}
  </Menu>
  <Menu bind:this={viewMenu} class="task-view" label={t("tasks.view")} ontoggle={(value) => { viewOpen = value; }}>
    <div role="group" aria-label={t("tasks.groupBy")}>
      <p class="menu-label">{t("tasks.groupBy")}</p>
      {#each groupings as grouping}
        <button role="menuitemradio" aria-checked={preferences.grouping === grouping} tabindex="-1" onclick={() => void changeView({ grouping })}><span class="check" aria-hidden="true">{preferences.grouping === grouping ? "✓" : ""}</span>{t(`tasks.group.${grouping}`)}</button>
      {/each}
    </div>
    <hr />
    <div role="group" aria-label={t("tasks.sortBy")}>
      <p class="menu-label">{t("tasks.sortBy")}</p>
      {#each orders as order}
        <button role="menuitemradio" aria-checked={preferences.order === order} tabindex="-1" onclick={() => void changeView({ order })}><span class="check" aria-hidden="true">{preferences.order === order ? "✓" : ""}</span>{t(`tasks.order.${order}`)}</button>
      {/each}
    </div>
    <hr />
    <div role="group" aria-label={t("tasks.completed")}>
      <p class="menu-label">{t("tasks.completed")}</p>
      {#each ["own", "each"] as completed}
        <button role="menuitemradio" aria-checked={preferences.completed === completed} tabindex="-1" onclick={() => void changeView({ completed: completed as TaskPreferences["completed"] })}><span class="check" aria-hidden="true">{preferences.completed === completed ? "✓" : ""}</span>{t(`tasks.completed.${completed}` as "tasks.completed.own")}</button>
      {/each}
    </div>
  </Menu>
  <TaskDialog bind:this={dialog} />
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
    display: flex;
    align-items: center;
    gap: var(--space-1);
    margin: 0;
    padding: var(--space-2) var(--space-3);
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
    /* Reserve the inset and pencil even at rest, so selection never rewraps text. */
    padding: var(--space-2) calc(var(--space-3) + var(--size-icon) + var(--space-2)) var(--space-2) var(--space-3);
    line-height: var(--line-height-tight);
  }

  /* Keeps a selected row off the separator between groups. */
  .task-group { padding-block: var(--space-4); }
  .task-group + .task-group { border-top: 1px solid var(--color-line); }

  li:not(.completed-section), h2, .completed-row {
    margin: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
  }

  .list:focus-visible { outline: none; }
  li.selected, h2.selected, .completed-row.selected {
    border-color: var(--color-accent);
    background: var(--color-selected);
    color: var(--color-accent);
  }
  .list:focus-visible li.selected, .list:focus-visible h2.selected, .list:focus-visible .completed-row.selected {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }

  li:not(.completed-section):not(.selected):hover,
  .completed-row:not(.selected):hover,
  h2:not(.selected):hover {
    background: var(--color-surface);
  }

  li.completed-section { display: block; margin: 0; padding: 0; }
  .completed-row {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    width: calc(100% - var(--panel-inset-left) - var(--panel-inset-right));
    padding: var(--space-2) var(--space-3);
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
    text-align: left;
    cursor: pointer;
  }
  .completed-row :global(svg) { width: var(--font-size-sm); height: var(--font-size-sm); }

  input {
    grid-row: span 2;
    width: var(--font-size-md);
    height: var(--font-size-md);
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
    grid-column: 2;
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

  .group {
    display: flex;
    flex: 1;
    gap: var(--space-1);
    align-items: center;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    text-align: left;
    cursor: pointer;
  }

  .group span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group small {
    color: var(--color-muted);
    font-weight: 400;
  }

  .group :global(svg),
  h2 .note :global(svg) {
    flex: none;
    width: var(--size-icon);
    height: var(--size-icon);
    color: var(--color-muted);
  }

  h2 .note {
    display: flex;
    flex: none;
  }

  li {
    position: relative;
  }

  /* Over the row's end, so it never makes the row taller. */
  .actions {
    position: absolute;
    top: 50%;
    right: var(--space-1);
    translate: 0 -50%;
    opacity: 0;
  }

  .actions :global(button) {
    width: calc(var(--size-icon) + var(--space-1));
    height: calc(var(--size-icon) + var(--space-1));
  }

  .actions :global(svg) {
    width: var(--font-size-sm);
    height: var(--font-size-sm);
  }

  li.selected .actions,
  li:not(.completed-section):hover .actions,
  .actions:focus-within {
    opacity: 1;
  }

  .priority {
    color: var(--color-fg);
  }

  .options {
    display: flex;
    anchor-name: --task-options;
  }

  .suggestion {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    width: 100%;
    min-height: var(--size-control);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-fg);
    font: inherit;
    font-size: var(--font-size-sm);
    text-align: left;
  }

  .suggestion.selected {
    background: var(--color-selected);
  }

  .suggestion small {
    margin-left: auto;
    color: var(--color-muted);
  }

  .token {
    font-family: var(--font-mono);
  }

  .status {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    padding: 0 var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
  }

  .preview {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
  }

  .chip {
    display: inline-flex;
    gap: var(--space-1);
    align-items: center;
    padding: 0 var(--space-2);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-full);
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  .chip :global(svg) {
    width: var(--font-size-sm);
    height: var(--font-size-sm);
  }

  .view {
    anchor-name: --task-view;
    flex: none;
    margin-left: auto;
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
  }

  .view:hover:not(:disabled) {
    background: var(--color-surface);
    color: var(--color-fg);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .menu-label {
    margin: 0;
    padding: var(--space-1) var(--space-2);
    color: var(--color-muted);
    font-size: var(--font-size-sm);
  }

  /* Kept to the panel, as the note order menu is. */
  .tasks-tab :global(.task-options) {
    position-anchor: --task-options;
    position-area: bottom span-left;
    position-try-fallbacks: --task-menu-up;
  }

  .tasks-tab :global(.task-view) {
    position-anchor: --task-view;
    position-area: bottom span-left;
    position-try-fallbacks: --task-menu-up;
  }

  @position-try --task-menu-up {
    position-area: top span-left;
  }
</style>
