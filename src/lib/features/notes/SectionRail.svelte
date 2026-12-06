<script lang="ts">
import { untrack } from "svelte";
import type { Section } from "./sections";

// The navigation rail: one short line per heading at the view's right edge, wider for higher
// levels; the current section's line in the text color. Its parent decides when it shows. Under
// the pointer the lines swell as a wave, the nearest most, and a speech bubble names its heading.
// Where the view can reorder sections, holding a line lifts it to be dragged to another place.
let {
  sections,
  current,
  onjump,
  reorder,
}: {
  sections: Section[];
  /** Key of the section the view is in. */
  current: string | undefined;
  onjump: (section: Section) => void;
  /** Where a section may land (indexes it goes before, `sections.length` for the end) and the move. */
  reorder?: {
    targets: (index: number) => number[];
    onmove: (index: number, target: number) => void;
  };
} = $props();

/** How long a line is held before it lifts, and how far the pointer may stray meanwhile. */
const HOLD_MS = 300;
const HOLD_SLOP = 4;
/** The line held or lifted, and where it would land. */
let held: {
  index: number;
  y: number;
  pointer: number;
  timer: ReturnType<typeof setTimeout>;
} | null = null;
let lifted = $state<number>();
let dropAt = $state<number>();
let dropTop = $state(0);
let liftedTargets: number[] = [];
/** When a drag ended: the click that follows on the rail must not jump. */
let droppedAt = 0;

// A list that changes mid-drag (an edit, a reload) makes the lifted index and targets stale.
// The rail is handed the list again on scroll: only a different one counts.
const shape = $derived(sections.map((section) => `${section.key}@${section.from}`).join("|"));
$effect(() => {
  void shape;
  untrack(release);
});

let rail: HTMLElement;
/** The line nearest the pointer, whose heading the bubble names. */
let active = $state<number>();
let tipTop = 0;

const lines = () => [...rail.querySelectorAll<HTMLElement>(":scope > button")];

function hold(event: PointerEvent, index: number) {
  if (!reorder || event.button !== 0) return;
  release();
  const pointer = event.pointerId;
  held = {
    index,
    y: event.clientY,
    pointer,
    timer: setTimeout(() => lift(index, pointer), HOLD_MS),
  };
}

function lift(index: number, pointer: number) {
  held = null;
  liftedTargets = reorder?.targets(index) ?? [];
  if (!liftedTargets.length) return;
  lifted = index;
  active = index;
  rail.setPointerCapture(pointer);
  window.addEventListener("keydown", cancelOnEscape, true);
}

/** The gap nearest `y` among the places the lifted section may land. */
function aim(y: number) {
  const all = lines();
  let best = Number.POSITIVE_INFINITY;
  for (const target of liftedTargets) {
    const box = (all[target] ?? all.at(-1))?.getBoundingClientRect();
    if (!box) continue;
    const gap = target < all.length ? box.top : box.bottom;
    if (Math.abs(y - gap) < best) {
      best = Math.abs(y - gap);
      dropAt = target;
      dropTop = gap - rail.getBoundingClientRect().top;
    }
  }
}

function drop() {
  const [index, target] = [lifted, dropAt];
  release();
  if (index === undefined || target === undefined) return;
  droppedAt = performance.now();
  reorder?.onmove(index, target);
}

function cancelOnEscape(event: KeyboardEvent) {
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopPropagation();
  release();
}

/** Ends a hold or a drag without moving anything. */
function release() {
  if (held) clearTimeout(held.timer);
  held = null;
  lifted = undefined;
  dropAt = undefined;
  window.removeEventListener("keydown", cancelOnEscape, true);
}

function wave(event: PointerEvent) {
  if (held && Math.abs(event.clientY - held.y) > HOLD_SLOP) release();
  if (lifted !== undefined) {
    aim(event.clientY);
    return;
  }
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
  if (lifted !== undefined) return;
  // A line let go of outside the rail never lifts.
  release();
  active = undefined;
  for (const line of lines()) line.style.removeProperty("--wave");
}
</script>

<nav class="rail" class:lifting={lifted !== undefined} bind:this={rail} onpointermove={wave} onpointerleave={calm} onpointerup={() => (lifted !== undefined ? drop() : release())} onpointercancel={release} onlostpointercapture={release}>
  {#each sections as section, index (section.key)}
    <button
      type="button"
      tabindex="-1"
      class="h{Math.min(section.level, 3)}"
      class:current={section.key === current}
      class:active={index === active}
      class:lifted={index === lifted}
      aria-current={section.key === current || undefined}
      aria-label={section.title}
      onmousedown={(event) => event.preventDefault()}
      onpointerdown={(event) => hold(event, index)}
      onclick={() => {
        if (performance.now() - droppedAt > 300) onjump(section);
      }}
    ></button>
  {/each}
  {#if lifted !== undefined && dropAt !== undefined}
    <div class="drop" aria-hidden="true" {@attach (line) => line.style.setProperty("top", `${dropTop}px`)}></div>
  {/if}
  {#if active !== undefined && sections[active]}
    <div
      class="tip h{Math.min(sections[active].level, 3)}"
      role="tooltip"
      {@attach (tip) => {
        void active;
        // A lifted section's name follows where it would land.
        tip.style.top = `${lifted !== undefined && dropAt !== undefined ? dropTop : tipTop}px`;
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
  /* A lifted line in the accent; the place it would land, a line across the rail. */
  button.lifted::after,
  button.lifted.current::after {
    height: 3px;
    background: var(--color-accent);
  }

  .lifting {
    cursor: grabbing;
  }

  .drop {
    position: absolute;
    right: var(--space-1);
    width: calc(1.6 * var(--space-4));
    height: 2px;
    border-radius: var(--radius-full);
    background: var(--color-accent);
    transform: translateY(-50%);
    pointer-events: none;
  }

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
