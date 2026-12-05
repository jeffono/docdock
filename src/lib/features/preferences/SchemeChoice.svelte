<script lang="ts">
import { t } from "../../i18n";
import type { Scheme } from "../../ipc";
import TextField from "../../ui/TextField.svelte";
import "../../ui/suggestions.css";

/**
 * Picks the base16 scheme for one theme (decision 0022): DocDock's own colors first, then the
 * given schemes, each with a strip of its colors. The field filters them by name; ↑ / ↓ choose,
 * Enter takes the choice, Esc or leaving the field keeps the current one.
 */
let {
  label,
  value,
  schemes,
  disabled = false,
  onchange,
}: {
  label: string;
  /** The scheme chosen, `null` for the identity's colors. */
  value: Scheme | null;
  /** The schemes offered, already those that suit this theme. */
  schemes: Scheme[];
  disabled?: boolean;
  onchange: (scheme: Scheme | null) => void;
} = $props();

const id = $props.id();
let listbox = $state<HTMLElement>();
let query = $state("");
let open = $state(false);
let active = $state(0);

const identityLabel = $derived(t("themes.identity"));
const same = (a: Scheme | null, b: Scheme | null) =>
  a === b || (!!a && !!b && a.name === b.name && a.colors.join() === b.colors.join());
const options = $derived.by(() => {
  const needle = query.trim().toLocaleLowerCase();
  return [null, ...schemes].filter(
    (scheme) => !needle || (scheme?.name ?? identityLabel).toLocaleLowerCase().includes(needle),
  );
});

/** Focus or a click on the focused field (after Esc or a choice) shows the list again. */
function reopen() {
  if (open) return;
  query = "";
  active = 0;
  open = true;
}

function choose(scheme: Scheme | null) {
  open = false;
  query = "";
  if (!same(scheme, value)) onchange(scheme);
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

/** The background, text and six accents a strip shows. */
const stripIndexes = [0, 5, 8, 9, 10, 11, 13, 14];
/** Paints a strip's swatch through the CSSOM: the CSP forbids style attributes. */
function paint(color: string) {
  return (element: HTMLElement) => {
    element.style.setProperty("background", color);
  };
}
</script>

<div class="choice suggestion-anchor">
  <TextField value={open ? query : (value?.name ?? identityLabel)} role="combobox" aria-label={label} aria-expanded={open} aria-controls={`${id}-list`} aria-activedescendant={open && options.length ? `${id}-${active}` : undefined} aria-autocomplete="list" placeholder={value?.name ?? identityLabel} spellcheck="false" autocomplete="off" {disabled} onfocus={reopen} onclick={reopen} oninput={(event) => { query = event.currentTarget.value; active = 0; open = true; }} onblur={() => { open = false; query = ""; }} onkeydown={key} />
  {#if open}
    <ul class="suggestion-surface suggestion-popover" bind:this={listbox} id={`${id}-list`} role="listbox" aria-label={label}>
      {#each options as scheme, index (scheme ? `${scheme.name}|${scheme.colors.join()}` : "")}
        <!-- Keyboard use goes through the field, which keeps the focus. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id={`${id}-${index}`} role="option" aria-selected={same(scheme, value)} class:active={index === active} onpointerdown={(event) => event.preventDefault()} onpointermove={() => { active = index; }} onclick={() => choose(scheme)}>
          <span class="mark" aria-hidden="true">{same(scheme, value) ? "✓" : ""}</span>
          <span class="name">{scheme?.name ?? identityLabel}</span>
          {#if scheme}
            <span class="strip" aria-hidden="true">
              {#each stripIndexes as i}<span {@attach paint(scheme.colors[i])}></span>{/each}
            </span>
          {/if}
        </li>
      {:else}
        <li class="none">{t("themes.none")}</li>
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
.name { flex: 1; }
.strip { display: flex; flex: none; border: 1px solid var(--color-line); border-radius: var(--radius-sm); overflow: hidden; }
.strip span { width: var(--space-2); height: var(--size-icon); }
</style>
