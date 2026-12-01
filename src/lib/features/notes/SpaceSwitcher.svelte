<script lang="ts">
import { t } from "../../i18n";
import Icon from "../../ui/Icon.svelte";
import Menu from "../../ui/Menu.svelte";
import { switcherShown } from "./spaces";
import { spaces } from "./spaces-store";

let { onswitch }: { onswitch: (id: string) => void } = $props();
const id = $props.id();
let trigger = $state<HTMLButtonElement>();
let menu = $state<Menu>();
let open = $state(false);
const active = $derived($spaces.spaces.find((space) => space.id === $spaces.active));

/** Opens the list with focus on the active space; arrows move, Enter switches (Ctrl+Shift+K). */
export function show(last = false) {
  if (!trigger || !menu) return;
  const rect = trigger.getBoundingClientRect();
  menu.show({ last, at: { x: rect.left, y: rect.bottom }, from: trigger });
}
function triggerKey(event: KeyboardEvent) {
  if (!["Enter", " ", "ArrowDown", "ArrowUp"].includes(event.key)) return;
  event.preventDefault();
  event.stopPropagation();
  show(event.key === "ArrowUp");
}
</script>

{#if switcherShown($spaces)}
  <button bind:this={trigger} type="button" class="trigger" aria-label={t("spaces.switcher", { name: active?.name ?? "" })} title={t("spaces.switcherTooltip")} aria-haspopup="menu" aria-expanded={open} aria-controls={id} onclick={() => (open ? menu?.close() : show())} onkeydown={triggerKey}>
    <span>{active?.name ?? ""}</span><Icon name="chevronDown" />
  </button>
  <Menu bind:this={menu} {id} label={t("spaces.label")} ontoggle={(value) => { open = value; }}>
    {#each $spaces.spaces as space, index (space.id)}
      <button role="menuitemradio" aria-checked={space.id === $spaces.active} tabindex="-1" onclick={() => onswitch(space.id)}>
        <span class="check" aria-hidden="true">{space.id === $spaces.active ? "✓" : ""}</span><span class="name">{space.name}</span>{#if index < 9}<kbd>Alt+{index + 1}</kbd>{/if}
      </button>
    {/each}
  </Menu>
{/if}

<style>
.trigger { display: inline-flex; flex: none; align-items: center; gap: var(--space-1); max-width: calc(var(--size-control) * 4); min-height: var(--size-control); padding: 0 var(--space-1) 0 var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--color-muted); font: inherit; font-size: var(--font-size-sm); }
.trigger:hover { background: var(--color-surface); color: var(--color-fg); }
.trigger span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.trigger :global(svg) { flex: none; }
.name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
