<script lang="ts">
import { t } from "../../i18n";
import TextField from "../../ui/TextField.svelte";
import "../../ui/suggestions.css";
import { curatedFonts, familyOf, stackFor } from "../../fonts";

/**
 * Picks a note font family: the identity's first, then the curated ones of its kind, then every
 * installed family, each name shown in its own font. The field filters them; ↑ / ↓ choose, Enter
 * takes the choice, Esc or leaving the field keeps the current one.
 */
let {
  label,
  value,
  mono,
  families,
  disabled = false,
  onchange,
}: {
  label: string;
  /** The family chosen, `null` for the identity's. */
  value: string | null;
  mono: boolean;
  /** The installed families. */
  families: string[];
  disabled?: boolean;
  onchange: (family: string | null) => void;
} = $props();

const id = $props.id();
let listbox = $state<HTMLElement>();
let query = $state("");
let open = $state(false);
let active = $state(0);

const isMono = (stack: string) => stack.endsWith("monospace");
/** The identity's family for this kind of text. */
const identity = $derived(familyOf(curatedFonts.find((stack) => isMono(stack) === mono) ?? ""));
const defaultLabel = $derived(t("preferences.fontDefault", { font: identity }));
const choices = $derived(
  [
    null,
    ...new Set([
      ...curatedFonts.filter((stack) => isMono(stack) === mono).map(familyOf),
      ...families,
    ]),
  ].filter((family) => family !== identity),
);
const options = $derived.by(() => {
  const needle = query.trim().toLocaleLowerCase();
  return choices.filter(
    (family) => !needle || (family ?? defaultLabel).toLocaleLowerCase().includes(needle),
  );
});

/** Focus or a click on the focused field (after Esc or a choice) shows the list again. */
function reopen() {
  if (open) return;
  query = "";
  active = 0;
  open = true;
}

function choose(family: string | null) {
  open = false;
  query = "";
  if (family !== value) onchange(family);
}

function key(event: KeyboardEvent) {
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const count = options.length;
    if (!open) open = true;
    else if (count) active = (active + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
    requestAnimationFrame(() =>
      listbox
        ?.querySelector(`#${CSS.escape(`${id}-${active}`)}`)
        ?.scrollIntoView({ block: "nearest" }),
    );
  } else if (event.key === "Enter" && open) {
    event.preventDefault();
    if (active < options.length) choose(options[active]);
  } else if (event.key === "Escape") {
    event.preventDefault();
    if (!open) (event.currentTarget as HTMLElement).blur();
    else event.stopPropagation();
    open = false;
    query = "";
  }
}

/** Shows `family` in its own font, through the CSSOM: the CSP forbids style attributes. */
function inFont(family: string | null) {
  return (element: HTMLElement) => {
    element.style.setProperty("font-family", stackFor(family ?? identity, mono));
  };
}
</script>

<div class="choice suggestion-anchor">
  <TextField value={open ? query : (value ?? defaultLabel)} role="combobox" aria-label={label} aria-expanded={open} aria-controls={`${id}-list`} aria-activedescendant={open && options.length ? `${id}-${active}` : undefined} aria-autocomplete="list" placeholder={value ?? defaultLabel} spellcheck="false" autocomplete="off" {disabled} onfocus={reopen} onclick={reopen} oninput={(event) => { query = event.currentTarget.value; active = 0; open = true; }} onblur={() => { open = false; query = ""; }} onkeydown={key} />
  {#if open}
    <ul class="suggestion-surface suggestion-popover" bind:this={listbox} id={`${id}-list`} role="listbox" aria-label={label}>
      {#each options as family, index (family ?? "")}
        <!-- Keyboard use goes through the field, which keeps the focus. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id={`${id}-${index}`} role="option" aria-selected={family === value} class:active={index === active} {@attach inFont(family)} onpointerdown={(event) => event.preventDefault()} onpointermove={() => { active = index; }} onclick={() => choose(family)}>
          <span class="mark" aria-hidden="true">{family === value ? "✓" : ""}</span>{family ?? defaultLabel}
        </li>
      {:else}
        <li class="none">{t("preferences.fontNone")}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
.choice { --panel-inset-left: 0; --panel-inset-right: 0; }
.choice :global(input) { width: 100%; }
ul { list-style: none; margin: 0; max-height: calc(var(--size-control) * 8); }
li { box-sizing: border-box; display: flex; align-items: center; gap: var(--space-2); min-height: var(--size-control); padding: var(--space-1) var(--space-2); border-radius: var(--radius-sm); overflow-wrap: anywhere; cursor: default; }
li.active { background: var(--color-selected); color: var(--color-accent); }
li.none { color: var(--color-muted); }
.mark { display: inline-flex; flex: none; width: var(--size-icon); }
</style>
