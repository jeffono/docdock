<script lang="ts">
import type { Section } from "./sections";

// The navigation rail: one short line per heading at the view's right edge, wider for higher
// levels; the current section's line in the text color. Its parent decides when it shows. Under
// the pointer the lines swell as a wave, the nearest most, and a speech bubble names its heading.
let {
  sections,
  current,
  onjump,
}: {
  sections: Section[];
  /** Key of the section the view is in. */
  current: string | undefined;
  onjump: (section: Section) => void;
} = $props();

let rail: HTMLElement;
/** The line nearest the pointer, whose heading the bubble names. */
let active = $state<number>();
let tipTop = 0;

const lines = () => [...rail.querySelectorAll<HTMLElement>(":scope > button")];

function wave(event: PointerEvent) {
  let nearest: number | undefined;
  let best = Number.POSITIVE_INFINITY;
  lines().forEach((line, index) => {
    const box = line.getBoundingClientRect();
    const distance = Math.abs(event.clientY - (box.top + box.height / 2));
    if (distance < best) {
      best = distance;
      nearest = index;
    }
    // Through the CSSOM: the CSP forbids style attributes. A smooth bump, flat five lines away.
    const reach = Math.min(1, distance / (5 * box.height));
    line.style.setProperty("--wave", String((1 + Math.cos(Math.PI * reach)) / 2));
  });
  if (nearest !== undefined) {
    const line = lines()[nearest];
    tipTop = line.offsetTop + line.offsetHeight / 2;
  }
  active = nearest;
}

function calm() {
  active = undefined;
  for (const line of lines()) line.style.removeProperty("--wave");
}
</script>

<nav class="rail" bind:this={rail} onpointermove={wave} onpointerleave={calm}>
  {#each sections as section, index (section.key)}
    <button
      type="button"
      tabindex="-1"
      class="h{Math.min(section.level, 3)}"
      class:current={section.key === current}
      class:active={index === active}
      aria-current={section.key === current || undefined}
      aria-label={section.title}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => onjump(section)}
    ></button>
  {/each}
  {#if active !== undefined && sections[active]}
    <div
      class="tip h{Math.min(sections[active].level, 3)}"
      role="tooltip"
      {@attach (tip) => {
        void active;
        tip.style.top = `${tipTop}px`;
      }}
    >
      <span>{sections[active].title}</span>
    </div>
  {/if}
</nav>

<style>
  /* Clear of the view's scrollbar, which `--rail-right` measures. */
  .rail {
    position: absolute;
    /* Centered below whatever the view keeps at its top (`--rail-top`), as a title bar. */
    top: calc(50% + var(--rail-top, 0px) / 2);
    right: calc(var(--rail-right, 0px) + var(--space-1));
    display: flex;
    max-height: calc(100% - var(--rail-top, 0px) - 2 * var(--space-3));
    flex-direction: column;
    align-items: flex-end;
    transform: translateY(-50%);
    z-index: 1;
  }

  .h1 {
    --line: var(--space-4);
  }

  .h2 {
    --line: var(--space-3);
  }

  .h3 {
    --line: var(--space-2);
  }

  /* The target is taller than its line, so close lines stay easy to hit. */
  button {
    display: flex;
    flex: 0 1 var(--space-2);
    min-height: 3px;
    width: calc(var(--space-4) + var(--space-2));
    align-items: center;
    justify-content: flex-end;
    border: 0;
    padding: 0 var(--space-1) 0 0;
    background: transparent;
    cursor: default;
  }

  button::after {
    content: "";
    width: calc(var(--line) * (1 + 0.6 * var(--wave, 0)));
    height: 2px;
    border-radius: var(--radius-full);
    background: var(--color-line);
    transition:
      width var(--duration),
      height var(--duration),
      background var(--duration);
  }

  button.current::after {
    background: var(--color-fg);
  }

  button.active::after {
    height: 3px;
    background: var(--color-muted);
  }

  button.current.active::after {
    background: var(--color-fg);
  }

  /* A speech bubble left of the active line, its tail touching the line's widest reach. */
  .tip {
    position: absolute;
    right: calc(var(--space-1) + 1.6 * var(--line) + var(--space-2));
    max-width: calc(8 * var(--size-control));
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    background: var(--color-surface);
    color: var(--color-fg);
    font-size: var(--font-size-sm);
    line-height: var(--line-height-tight);
    filter: drop-shadow(0 1px var(--space-1) var(--color-float-shadow));
    pointer-events: none;
    transform: translateY(-50%);
  }

  .tip span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tip::after {
    content: "";
    position: absolute;
    top: 50%;
    left: 100%;
    width: var(--space-2);
    height: var(--space-2);
    border-top: 1px solid var(--color-line);
    border-right: 1px solid var(--color-line);
    background: var(--color-surface);
    transform: translate(-50%, -50%) rotate(45deg);
  }
</style>
