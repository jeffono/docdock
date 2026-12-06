<script lang="ts">
// Floating controls: an image's pill or the inline actions of a post-it title bar. They stay opaque
// while the content fades and keep the class `bar`, which the window's wheel reads. Over the window
// only `before`, `lead` and Close show; the rest join them, to their left, over the bar itself.
import type { Snippet } from "svelte";
import { t } from "../../i18n";
import { floatClose, floatSetClickThrough } from "../../ipc";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import { MIN_OPACITY, OPACITY_STEP } from "./opacity";

let {
  shown,
  opacity,
  clickThrough,
  locale,
  onopacity,
  before,
  actions,
  lead,
  expand = false,
  inline = false,
  opacityOpen = false,
  ontoggleopacity,
  canClickThrough = true,
  onclose = () => void floatClose().catch(() => {}),
}: {
  shown: boolean;
  opacity: number;
  clickThrough: boolean;
  /** Changes with the language, so the labels follow. */
  locale: string;
  /** The user moved the slider: the window shows it at once and sends it (`opacitySender`). */
  onopacity: (value: number) => void;
  before?: Snippet;
  actions?: Snippet;
  /** Beside Close, always shown with it. */
  lead?: Snippet;
  /** All controls show, as over the bar: a post-it's whole title bar, or its open slider. */
  expand?: boolean;
  inline?: boolean;
  opacityOpen?: boolean;
  ontoggleopacity?: () => void;
  /** Hidden while a post-it edits: a click-through window could not take its typing. */
  canClickThrough?: boolean;
  /** An editing post-it saves before it closes. */
  onclose?: () => void;
} = $props();

let range = $state<HTMLInputElement>();
let hovered = $state(false);
// Alt held over a window letting clicks through reveals the controls to turn that off.
const full = $derived(expand || hovered || (clickThrough && shown));
const labels = $derived.by(() => {
  void locale;
  return {
    opacity: t("float.opacity"),
    clickThrough: t("float.clickThrough"),
    close: t("float.close"),
  };
});
// The slider's filled part, through the CSSOM: the CSP forbids style attributes.
$effect(() => {
  const filled = ((opacity - MIN_OPACITY) / (1 - MIN_OPACITY)) * 100;
  range?.style.setProperty("--fill", `${filled}%`);
});
</script>

{#snippet slider()}
  <input
    bind:this={range}
    type="range"
    min={MIN_OPACITY * 100}
    max="100"
    step={OPACITY_STEP * 100}
    value={Math.round(opacity * 100)}
    aria-label={labels.opacity}
    title={`${labels.opacity}: ${Math.round(opacity * 100)}%`}
    aria-valuetext={`${Math.round(opacity * 100)}%`}
    tabindex="-1"
    oninput={(event) => onopacity(Number(event.currentTarget.value) / 100)}
  />
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="bar"
  class:shown
  class:inline
  onpointerenter={() => { hovered = true; }}
  onpointerleave={() => { hovered = false; }}
>
  {#if before}{@render before()}{/if}
  {#if full}
  {#if actions}{@render actions()}{/if}
  {#if inline}
    <div class="opacity-control">
      <IconButton
        icon="blend"
        quiet
        label={labels.opacity}
        expanded={opacityOpen}
        tabindex={-1}
        onclick={() => ontoggleopacity?.()}
      />
      {#if opacityOpen}
        <div class="opacity-popover">
          {@render slider()}
        </div>
      {/if}
    </div>
  {:else}
    <span class="opacity" class:apart={!!before}>
      <Icon name="blend" />
      {@render slider()}
    </span>
  {/if}
  {#if canClickThrough}
    <IconButton
      icon="clickThrough"
      quiet
      label={labels.clickThrough}
      pressed={clickThrough}
      tabindex={-1}
      onclick={() => void floatSetClickThrough(!clickThrough).catch(() => {})}
    />
  {/if}
  {/if}
  {#if lead}{@render lead()}{/if}
  <IconButton icon="x" quiet label={labels.close} tabindex={-1} onclick={onclose} />
</div>

<style>
  /* `--pad` is the window's transparent gutter, set by the window. */
  .bar {
    position: absolute;
    top: calc(var(--pad) + var(--space-2));
    right: calc(var(--pad) + var(--space-2));
    display: flex;
    align-items: center;
    padding: 0 calc(var(--space-1) / 2) 0 var(--space-1);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-full);
    background: var(--color-surface);
    visibility: hidden;
    opacity: 0;
    transition:
      opacity var(--duration),
      visibility var(--duration);
  }

  .bar.shown {
    visibility: visible;
    opacity: 1;
  }

  .bar.inline {
    position: static;
    padding: 0;
    border: 0;
    background: transparent;
  }

  .opacity-control :global(svg) {
    width: calc(0.875 * var(--size-icon));
    height: calc(0.875 * var(--size-icon));
  }

  .opacity-popover {
    position: absolute;
    top: 100%;
    right: var(--space-2);
    display: flex;
    padding: var(--space-1);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
  }

  /* The opacity's own group, an icon and its slider, set apart from what comes before by a line
     so the slider never reads as its. */
  .opacity {
    display: flex;
    align-items: center;
    color: var(--color-muted);
  }

  .opacity.apart {
    margin-left: var(--space-1);
    padding-left: var(--space-2);
    border-left: 1px solid var(--color-line);
  }

  .opacity :global(svg) {
    width: calc(0.875 * var(--size-icon));
    height: calc(0.875 * var(--size-icon));
  }

  /* A short, thin monochrome track, solid up to the thumb, and a small round thumb: no accent,
     nothing to compete with the content. `--fill` comes from the script. */
  input[type="range"] {
    width: calc(1.5 * var(--size-control));
    height: var(--size-control);
    margin: 0 var(--space-1);
    appearance: none;
    background: transparent;
  }

  .opacity-popover input {
    width: calc(2.5 * var(--size-control));
  }

  input[type="range"]::-webkit-slider-runnable-track {
    height: calc(var(--space-1) / 2);
    border-radius: var(--radius-full);
    background: linear-gradient(
      to right,
      var(--color-fg) var(--fill, 100%),
      var(--color-line) var(--fill, 100%)
    );
  }

  input[type="range"]::-webkit-slider-thumb {
    width: calc(2 * var(--space-1));
    height: calc(2 * var(--space-1));
    margin-top: calc(-0.75 * var(--space-1));
    border: 0;
    border-radius: var(--radius-full);
    appearance: none;
    background: var(--color-fg);
  }

  /* A narrow window keeps room for its actions, toggling and closing. */
  @media (max-width: 12rem) {
    .opacity {
      display: none;
    }
  }

  @media (max-width: 10rem) {
    .bar.inline :global(button) {
      width: calc(var(--size-icon) + var(--space-1) / 2);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .bar {
      transition: none;
    }
  }
</style>
