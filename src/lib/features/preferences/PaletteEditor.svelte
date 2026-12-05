<script lang="ts">
import { onMount } from "svelte";
import { t } from "../../i18n";
import type { PaletteColor } from "../../ipc";
import Button from "../../ui/Button.svelte";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import TextField from "../../ui/TextField.svelte";
import { contrast, defaultPalette, validName } from "../notes/colors";

/**
 * Edits colored text's palette (decision 0021): each color's name and its value in the light and
 * dark themes, a warning where it reads poorly on the page, add, remove and restore the default.
 */
let {
  palette,
  disabled = false,
  onchange,
}: {
  /** `null` for the default hues. */
  palette: PaletteColor[] | null;
  disabled?: boolean;
  onchange: (palette: PaletteColor[] | null) => void;
} = $props();

const defaults = defaultPalette();
const colors = $derived(palette ?? defaults);
/** The row whose name was refused, and why. */
let refused = $state<{ index: number; message: string } | null>(null);
/** The page's background in each theme, for contrast. */
let pages = $state<{ light: string; dark: string } | null>(null);

onMount(() => {
  // Resolves the identity's background token in each theme, without fixing its value here.
  const probe = document.createElement("div");
  document.body.append(probe);
  const page = (scheme: string) => {
    probe.style.setProperty("color-scheme", scheme);
    probe.style.setProperty("background", "var(--color-bg)");
    return getComputedStyle(probe).backgroundColor;
  };
  pages = { light: page("light"), dark: page("dark") };
  probe.remove();
});

/** Below WCAG AA for body text in either theme. */
function poor(color: PaletteColor) {
  if (!pages) return false;
  return contrast(color.light, pages.light) < 4.5 || contrast(color.dark, pages.dark) < 4.5;
}

function save(next: PaletteColor[]) {
  const same =
    next.length === defaults.length &&
    next.every((color, i) => JSON.stringify(color) === JSON.stringify(defaults[i]));
  onchange(same ? null : next);
}

function rename(index: number, input: HTMLInputElement) {
  const name = input.value.trim().toLowerCase();
  if (name === colors[index].name) {
    refused = null;
    input.value = name;
    return;
  }
  const taken = colors.some((color, i) => i !== index && color.name === name);
  if (!validName(name) || taken) {
    refused = { index, message: t(taken ? "palette.nameTaken" : "palette.nameInvalid") };
    return;
  }
  refused = null;
  save(colors.map((color, i) => (i === index ? { ...color, name } : color)));
}

let pending: ReturnType<typeof setTimeout> | undefined;
/**
 * Saves a color as it changes, not only once its picker closes: the system picker takes the focus,
 * and the panel may hide before a final `change` arrives.
 */
function recolor(index: number, theme: "light" | "dark", value: string, delay = 0) {
  clearTimeout(pending);
  pending = setTimeout(() => save(changed(index, theme, value)), delay);
}
function changed(index: number, theme: "light" | "dark", value: string) {
  return colors.map((color, i) =>
    i === index ? { ...color, [theme]: value.toLowerCase() } : color,
  );
}

function add() {
  let n = colors.length + 1;
  while (colors.some((color) => color.name === `color-${n}`)) n++;
  // Starts from a default hue, the next one in turn.
  const { light, dark } = defaults[colors.length % defaults.length];
  save([...colors, { name: `color-${n}`, light, dark }]);
}
</script>

<ul class="palette">
  {#each colors as color, index (color.name)}
    <li>
      <span class="sample note-color-{color.name}" aria-hidden="true">Aa</span>
      <TextField value={color.name} aria-label={t("palette.name")} aria-invalid={refused?.index === index} spellcheck="false" autocomplete="off" {disabled} onchange={(event) => rename(index, event.currentTarget)} />
      <input type="color" value={color.light} aria-label={t("palette.light", { name: color.name })} title={t("palette.light", { name: color.name })} {disabled} oninput={(event) => recolor(index, "light", event.currentTarget.value, 150)} onchange={(event) => recolor(index, "light", event.currentTarget.value)} />
      <input type="color" value={color.dark} aria-label={t("palette.dark", { name: color.name })} title={t("palette.dark", { name: color.name })} {disabled} oninput={(event) => recolor(index, "dark", event.currentTarget.value, 150)} onchange={(event) => recolor(index, "dark", event.currentTarget.value)} />
      <IconButton quiet icon="trash" label={t("palette.remove", { name: color.name })} disabled={disabled || colors.length === 1} onclick={() => save(colors.filter((_, i) => i !== index))} />
      {#if refused?.index === index}<p class="problem" role="alert">{refused.message}</p>{/if}
      {#if poor(color)}<p class="warning"><Icon name="alert" />{t("palette.contrast")}</p>{/if}
    </li>
  {/each}
</ul>
<div class="actions">
  <Button variant="neutral" {disabled} onclick={add}>{t("palette.add")}</Button>
  <Button variant="neutral" disabled={disabled || palette === null} onclick={() => { refused = null; onchange(null); }}>{t("palette.reset")}</Button>
</div>

<style>
.palette { list-style: none; margin: 0 0 var(--space-3); padding: 0; border-top: 1px solid var(--color-line); }
.palette li { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); padding: var(--space-1) 0; border-bottom: 1px solid var(--color-line); }
.sample { flex: none; width: var(--size-control); font-weight: 600; text-align: center; }
input[type="color"] { flex: none; width: var(--size-control); height: var(--size-control); padding: 0; border: 1px solid var(--color-line); border-radius: var(--radius-sm); background: transparent; }
.palette p { flex-basis: 100%; display: flex; align-items: center; gap: var(--space-1); margin: 0; font-size: var(--font-size-sm); }
.problem { color: var(--color-danger); }
.warning { color: var(--color-warning); }
.actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
</style>
