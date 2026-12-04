<script lang="ts">
import type { Section } from "./sections";

// The navigation rail: one short line per heading at the view's right edge, wider for higher
// levels; the current section's line in the text color. Its parent decides when it shows.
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
</script>

<nav class="rail">
  {#each sections as section (section.key)}
    <button
      type="button"
      tabindex="-1"
      class="h{Math.min(section.level, 3)}"
      class:current={section.key === current}
      aria-current={section.key === current || undefined}
      aria-label={section.title}
      title={section.title}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => onjump(section)}
    ></button>
  {/each}
</nav>

<style>
  .rail {
    position: absolute;
    top: 50%;
    right: 0;
    display: flex;
    max-height: calc(100% - 2 * var(--space-3));
    flex-direction: column;
    align-items: flex-end;
    transform: translateY(-50%);
    z-index: 1;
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
    height: 2px;
    border-radius: var(--radius-full);
    background: var(--color-line);
    transition: background var(--duration);
  }

  button.h1::after {
    width: var(--space-4);
  }

  button.h2::after {
    width: var(--space-3);
  }

  button.h3::after {
    width: var(--space-2);
  }

  button:hover::after {
    background: var(--color-muted);
  }

  button.current::after {
    background: var(--color-fg);
  }
</style>
