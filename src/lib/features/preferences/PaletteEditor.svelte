<script lang="ts">
import { onMount } from "svelte";
import { contrast, counterpart } from "../../color";
import { t } from "../../i18n";
import type { PaletteColor } from "../../ipc";
import Button from "../../ui/Button.svelte";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import TextField from "../../ui/TextField.svelte";
import { defaultPalette, validName } from "../notes/colors";

/**
 * Edits colored text's palette (decision 0021): each color's name and its value in the light and
 * dark themes, a warning where it reads poorly on the page, add, remove and restore the default.
 * Choosing one theme's value may derive the other's (`counterpart`).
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
/** Whether choosing one theme's value derives the other's; for this editing session only. */
let derive = $state(true);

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
  const other = theme === "light" ? "dark" : "light";
  const chosen = value.toLowerCase();
  return colors.map((color, i) =>
    i === index
      ? { ...color, [theme]: chosen, ...(derive && { [other]: counterpart(chosen) }) }
      : color,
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

<label class="derive"><input type="checkbox" bind:checked={derive} {disabled} />{t("palette.derive")}</label>
<table class="palette">
  <thead>
    <tr>
      <th scope="col" aria-label={t("palette.sample")}></th>
      <th scope="col">{t("palette.nameColumn")}</th>
      <th scope="col">{t("palette.lightColumn")}</th>
      <th scope="col">{t("palette.darkColumn")}</th>
      <th scope="col" aria-label={t("palette.actions")}></th>
    </tr>
  </thead>
  <tbody>
    {#each colors as color, index (color.name)}
      <tr>
        <td><span class="sample note-color-{color.name}" aria-hidden="true">Aa</span></td>
        <td><TextField value={color.name} aria-label={t("palette.name")} aria-invalid={refused?.index === index} spellcheck="false" autocomplete="off" {disabled} onchange={(event) => rename(index, event.currentTarget)} /></td>
        <td><input type="color" value={color.light} aria-label={t("palette.light", { name: color.name })} title={t("palette.light", { name: color.name })} {disabled} oninput={(event) => recolor(index, "light", event.currentTarget.value, 150)} onchange={(event) => recolor(index, "light", event.currentTarget.value)} /></td>
        <td><input type="color" value={color.dark} aria-label={t("palette.dark", { name: color.name })} title={t("palette.dark", { name: color.name })} {disabled} oninput={(event) => recolor(index, "dark", event.currentTarget.value, 150)} onchange={(event) => recolor(index, "dark", event.currentTarget.value)} /></td>
        <td><IconButton quiet icon="trash" label={t("palette.remove", { name: color.name })} disabled={disabled || colors.length === 1} onclick={() => save(colors.filter((_, i) => i !== index))} /></td>
      </tr>
      {#if refused?.index === index}<tr><td></td><td colspan="4"><p class="problem" role="alert">{refused.message}</p></td></tr>{/if}
      {#if poor(color)}<tr><td></td><td colspan="4"><p class="warning"><Icon name="alert" />{t("palette.contrast")}</p></td></tr>{/if}
    {/each}
  </tbody>
</table>
<div class="actions">
  <Button variant="neutral" {disabled} onclick={add}>{t("palette.add")}</Button>
  <Button variant="neutral" disabled={disabled || palette === null} onclick={() => { refused = null; onchange(null); }}>{t("palette.reset")}</Button>
</div>

<style>
.derive { display: flex; align-items: center; gap: var(--space-1); margin: var(--space-3) 0 var(--space-2); }
.derive input { accent-color: var(--color-accent); }
.palette { border-collapse: collapse; margin-bottom: var(--space-3); }
.palette th { padding: 0 var(--space-1) var(--space-1); font-size: var(--font-size-sm); font-weight: 600; color: var(--color-muted); text-align: left; }
.palette th:nth-child(3), .palette th:nth-child(4) { text-align: center; }
.palette td { padding: var(--space-1) var(--space-1) 0; vertical-align: middle; }
.palette td:nth-child(3), .palette td:nth-child(4) { text-align: center; }
.sample { display: block; width: var(--size-control); font-weight: 600; text-align: center; }
input[type="color"] { display: block; margin: 0 auto; width: var(--size-control); height: var(--size-control); padding: 0; border: 1px solid var(--color-line); border-radius: var(--radius-sm); background: transparent; }
.palette p { display: flex; align-items: center; gap: var(--space-1); margin: 0; font-size: var(--font-size-sm); }
.problem { color: var(--color-danger); }
.warning { color: var(--color-warning); }
.actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
</style>
