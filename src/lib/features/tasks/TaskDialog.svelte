<script lang="ts">
import { t } from "../../i18n";
import Button from "../../ui/Button.svelte";
import IconButton from "../../ui/IconButton.svelte";
import Menu from "../../ui/Menu.svelte";
import { placeNear } from "../../ui/place";
import TextField from "../../ui/TextField.svelte";
import { dayLabel, fieldLabel, parseDateInput, priorities, priorityLabel } from "./labels";
import { localDay } from "./source";
import { taskSuggestions } from "./suggestions";
import { canComplete, type Task, type TaskChanges } from "./tasks";

/**
 * Edits one task's text, dates, repeat and priority inside the panel. Dates take what people type
 * (tomorrow, fri, +3d or a date), shown back as a label; nothing is written until Save. Focus starts
 * on the text and returns where it was.
 */
const id = $props.id();
const dates = ["due", "scheduled", "start"] as const;
let dialog: HTMLDialogElement;
let repeatMenu: Menu;
let repeatButton = $state<HTMLElement>();
let today = $state(localDay());
let description = $state("");
let typed = $state<Record<(typeof dates)[number], string>>({ due: "", scheduled: "", start: "" });
let recurrence = $state("");
let priority = $state<Task["priority"]>("none");
let initial = $state<Task | null>(null);
let answer: ((changes: TaskChanges | null) => void) | null = null;
let previous: Element | null = null;

const parsed = $derived(
  Object.fromEntries(dates.map((field) => [field, parseDateInput(typed[field], today)])) as Record<
    (typeof dates)[number],
    string | null
  >,
);
const invalid = $derived(dates.filter((field) => typed[field].trim() && !parsed[field]));
const repeats = $derived(
  taskSuggestions(today)
    .filter((suggestion) => suggestion.field === "repeat")
    .map((suggestion) => suggestion.value),
);
// A rule the model cannot read would refuse completion later: said now.
const unsupported = $derived.by(() => {
  const rule = recurrence.trim();
  const task = initial;
  return (
    rule !== "" && task !== null && !canComplete({ ...task, status: "open", recurrence: rule })
  );
});

export function isOpen() {
  return dialog?.open ?? false;
}

/** Opens on `task`; resolves to what changed, or null when cancelled. */
export function edit(task: Task, near?: DOMRect): Promise<TaskChanges | null> {
  answer?.(null);
  initial = task;
  today = localDay();
  description = task.description;
  typed = { due: task.due ?? "", scheduled: task.scheduled ?? "", start: task.start ?? "" };
  recurrence = task.recurrence ?? "";
  priority = task.priority;
  previous = document.activeElement;
  dialog.showModal();
  placeNear(dialog, near);
  dialog.querySelector("input")?.focus();
  return new Promise((resolve) => {
    answer = resolve;
  });
}

function done(save: boolean) {
  if (save && (invalid.length || !description.trim())) return;
  dialog.close();
  if (previous instanceof HTMLElement && previous.isConnected)
    previous.focus({ preventScroll: true });
  previous = null;
  const task = initial;
  const changes: TaskChanges | null =
    save && task
      ? {
          ...(description.trim() !== task.description.trim()
            ? { description: description.trim() }
            : {}),
          ...Object.fromEntries(
            dates
              .filter((field) => (parsed[field] ?? undefined) !== task[field])
              .map((field) => [field, parsed[field]]),
          ),
          ...((recurrence.trim() || undefined) !== task.recurrence
            ? { recurrence: recurrence.trim() || null }
            : {}),
          ...(priority !== task.priority ? { priority } : {}),
        }
      : null;
  answer?.(changes);
  answer = null;
}

function key(event: KeyboardEvent) {
  if (event.key === "Enter" && !event.isComposing && event.target instanceof HTMLInputElement) {
    if (event.target.type === "radio") return;
    event.preventDefault();
    done(true);
  }
}
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} aria-labelledby={`${id}-title`} oncancel={(event) => { event.preventDefault(); done(false); }} onkeydown={key}>
  <h2 id={`${id}-title`}>{t("tasks.dialog.title")}</h2>
  <label class="row">
    <span>{t("tasks.dialog.description")}</span>
    <TextField bind:value={description} />
  </label>
  {#each dates as field}
    <div class="row">
      <label for={`${id}-${field}`}>{fieldLabel(field)}</label>
      <div class="input">
        <TextField id={`${id}-${field}`} bind:value={typed[field]} placeholder={t("tasks.dialog.datePlaceholder")} aria-invalid={invalid.includes(field)} aria-describedby={`${id}-${field}-hint`} />
        {#if typed[field]}<IconButton quiet icon="x" label={t("tasks.dialog.clear", { field: fieldLabel(field) })} onclick={() => { typed[field] = ""; }} />{/if}
      </div>
      <small id={`${id}-${field}-hint`} class:error={invalid.includes(field)}>
        {#if invalid.includes(field)}{t("tasks.dialog.invalidDate", { value: typed[field] })}{:else if parsed[field]}{dayLabel(parsed[field], today)} · {parsed[field]}{/if}
      </small>
    </div>
  {/each}
  <div class="row">
    <label for={`${id}-repeat`}>{fieldLabel("repeat")}</label>
    <div class="input">
      <TextField id={`${id}-repeat`} bind:value={recurrence} placeholder={t("tasks.dialog.repeatPlaceholder")} aria-describedby={`${id}-repeat-hint`} />
      <span bind:this={repeatButton} class="menu-button"><IconButton quiet icon="chevronDown" label={fieldLabel("repeat")} onclick={() => repeatMenu.show({ from: repeatButton?.querySelector("button") })} /></span>
    </div>
    <small id={`${id}-repeat-hint`} class:error={unsupported}>{#if unsupported}{t("tasks.unsupported")}{/if}</small>
  </div>
  <fieldset class="row">
    <legend>{fieldLabel("priority")}</legend>
    <div class="priorities">
      {#each priorities as value}
        <label><input type="radio" name={`${id}-priority`} checked={priority === value} onchange={() => { priority = value; }} />{priorityLabel(value)}</label>
      {/each}
    </div>
  </fieldset>
  <div class="actions">
    <Button variant="neutral" onclick={() => done(false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={invalid.length > 0 || !description.trim()} onclick={() => done(true)}>{t("tasks.dialog.save")}</Button>
  </div>
  <Menu bind:this={repeatMenu} class="repeat-menu" label={fieldLabel("repeat")}>
    {#each repeats as rule}
      <button role="menuitemradio" aria-checked={recurrence === rule} tabindex="-1" onclick={() => { recurrence = rule; }}>{rule}</button>
    {/each}
  </Menu>
</dialog>

<style>
dialog { box-sizing: border-box; left: var(--frame-left); right: var(--frame-right); width: calc(var(--panel-width) - var(--space-4) * 2); max-width: none; bottom: auto; margin: var(--space-2) auto 0; padding: var(--space-3); border: 1px solid var(--color-line); border-radius: var(--radius-sm); background: var(--color-bg); color: var(--color-fg); font-size: var(--font-size-sm); }
dialog::backdrop { background: var(--color-scrim); }
h2 { margin: 0 0 var(--space-2); font-size: var(--font-size-md); font-weight: 600; }
.row { display: flex; flex-direction: column; gap: var(--space-1); margin: 0 0 var(--space-2); padding: 0; border: 0; }
.row > span, .row > label, legend { color: var(--color-muted); padding: 0; }
.input { display: flex; align-items: center; gap: var(--space-1); }
small { min-height: 1em; color: var(--color-muted); }
small.error { color: var(--color-danger); }
.priorities { display: flex; flex-wrap: wrap; gap: var(--space-1) var(--space-3); }
.priorities label { display: flex; align-items: center; gap: var(--space-1); }
.actions { display: flex; justify-content: flex-end; gap: var(--space-2); margin-top: var(--space-3); }
.menu-button { anchor-name: --task-repeat; display: flex; }
dialog :global(.repeat-menu) { position-anchor: --task-repeat; position-area: bottom span-left; }
</style>
