<script lang="ts">
import { t } from "../../i18n";
import { floatDrag } from "../../ipc";
import IconButton from "../../ui/IconButton.svelte";
import FloatBar from "./FloatBar.svelte";

let {
  name,
  shown,
  opacity,
  clickThrough,
  locale,
  collapsed,
  gone,
  editing,
  status,
  textScale,
  canCollapse,
  canClickThrough = !editing,
  onopacity,
  opacityOpen,
  ontoggleopacity,
  ontoggle,
  onresettext,
  onedit,
  onpanel,
  onfit,
  onclose,
}: {
  name: string;
  shown: boolean;
  opacity: number;
  clickThrough: boolean;
  locale: string;
  collapsed: boolean;
  gone: boolean;
  /** The note is edited here, or on its way in or out. */
  editing: boolean;
  /** "Saving…" or "Saved" while editing, else empty. */
  status: string;
  /** The window's own text size; away from 1 it shows, and a click returns it there. */
  textScale: number;
  /** Only while reading: an edit keeps the post-it expanded. */
  canCollapse: boolean;
  /** A post-it editing takes clicks; the Scratchpad, always editing, may let them through. */
  canClickThrough?: boolean;
  onopacity: (value: number) => void;
  opacityOpen: boolean;
  ontoggleopacity: () => void;
  ontoggle: () => void;
  onresettext: () => void;
  onedit: () => void;
  onpanel: () => void;
  /** Fits the window's height to the note's content. */
  onfit: () => void;
  onclose: () => void;
} = $props();

const labels = $derived.by(() => {
  void locale;
  return {
    edit: t(editing ? "editor.endEditing" : "postIt.edit"),
    panel: t("postIt.openInPanel"),
    fit: t("postIt.fit"),
    toggle: t(collapsed ? "postIt.expand" : "postIt.collapse"),
    textSize: t("float.textSize"),
  };
});

/** Over the bar every control shows; over the rest of the window only Edit and Close. */
let barHovered = $state(false);
const full = $derived(shown && (barHovered || opacityOpen));

// The native move loop can take the pointer release away from the WebView. Match two nearby
// presses instead of waiting for a DOM double-click, which depends on both releases.
const DOUBLE_CLICK_TIME = 500;
const DOUBLE_CLICK_DISTANCE = 4;
let lastPress: PointerEvent | undefined;
function pointerdown(event: PointerEvent) {
  if (
    event.button !== 0 ||
    event.ctrlKey ||
    (event.target as Element).closest("button, .opacity-control")
  ) {
    lastPress = undefined;
    return;
  }
  event.preventDefault();
  const previous = lastPress;
  if (
    previous &&
    event.timeStamp - previous.timeStamp <= DOUBLE_CLICK_TIME &&
    Math.hypot(event.screenX - previous.screenX, event.screenY - previous.screenY) <=
      DOUBLE_CLICK_DISTANCE &&
    Math.hypot(event.clientX - previous.clientX, event.clientY - previous.clientY) <=
      DOUBLE_CLICK_DISTANCE
  ) {
    lastPress = undefined;
    if (canCollapse) ontoggle();
    return;
  }
  lastPress = event;
  void floatDrag().catch(() => {});
}
</script>

{#snippet actions()}
  {#if !gone}
    {#if !editing && !collapsed}
      <IconButton icon="fitHeight" quiet label={labels.fit} tabindex={-1} onclick={onfit} />
    {/if}
    <IconButton icon="panelRight" quiet label={labels.panel} tabindex={-1} onclick={onpanel} />
  {/if}
{/snippet}

{#snippet lead()}
  {@render textSize()}
  {#if !gone || editing}
    <IconButton icon="pencil" quiet accent={editing} pressed={editing} label={labels.edit} tabindex={-1} onclick={onedit} />
  {/if}
{/snippet}

<!-- Beside the pencil, right of the controls the bar adds, so it never moves under the pointer. -->
{#snippet textSize()}
  {#if Math.round(textScale * 100) !== 100}
    <button class="text-size" type="button" title={labels.textSize} aria-label={`${labels.textSize}: ${Math.round(textScale * 100)}%`} tabindex="-1" onclick={onresettext}>{Math.round(textScale * 100)}%</button>
  {/if}
{/snippet}

<div
  class="title-bar"
  class:shown
  class:full
  class:collapsed
  role="group"
  onpointerdown={pointerdown}
  onpointerenter={() => { barHovered = true; }}
  onpointerleave={() => { barHovered = false; }}
>
  <div class="collapse-toggle">
    <IconButton
      icon={collapsed ? "chevronRight" : "chevronDown"}
      quiet
      label={labels.toggle}
      expanded={!collapsed}
      disabled={!canCollapse}
      onclick={ontoggle}
    />
  </div>
  <span class="title" title={name}>{name}</span>
  {#if status}<small class="status" role="status">{status}</small>{/if}
  <FloatBar
    inline
    {shown}
    {opacity}
    {clickThrough}
    {locale}
    {onopacity}
    {actions}
    {lead}
    expand={full}
    {opacityOpen}
    {ontoggleopacity}
    {canClickThrough}
    {onclose}
  />
</div>

<style>
  .title-bar {
    --chevron-gutter: var(--size-control);
    position: absolute;
    inset: var(--pad) var(--pad) auto;
    height: var(--title-height);
    display: flex;
    align-items: center;
    padding: 0 var(--space-2);
    user-select: none;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    opacity: var(--sheet-opacity);
    text-overflow: ellipsis;
    white-space: nowrap;
    transform: translateX(calc(-1 * var(--chevron-gutter)));
    transition: transform var(--duration) ease;
  }

  .status {
    flex: none;
    margin: 0 var(--space-1);
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    white-space: nowrap;
  }

  /* Reserve the gutter so a long title keeps its ellipsis as it slides. */
  .collapse-toggle {
    flex: none;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--duration);
  }

  .title-bar:is(.full, .collapsed, :has(:global(:focus-visible))) .collapse-toggle {
    opacity: 1;
    pointer-events: auto;
  }

  .title-bar:is(.full, .collapsed, :has(:global(:focus-visible))) .title {
    transform: none;
  }

  /* The window's own text size, as the image window shows its zoom; a click returns it to 100%. */
  .text-size {
    flex: none;
    height: var(--size-control);
    margin: 0 var(--space-1);
    padding: 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .text-size:hover {
    color: var(--color-fg);
  }

  @media (max-width: 10rem) {
    .title-bar {
      --chevron-gutter: calc(var(--size-icon) + var(--space-1) / 2);
      padding-inline: calc(var(--space-1) / 2);
    }

    .collapse-toggle :global(button) {
      width: var(--chevron-gutter);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .title,
    .collapse-toggle {
      transition: none;
    }
  }
</style>
