<script lang="ts">
import { onMount } from "svelte";
import { errorText, t } from "../../i18n";
import { appImportedSchemes, appSetImportedSchemes, type Scheme } from "../../ipc";
import Button from "../../ui/Button.svelte";
import IconButton from "../../ui/IconButton.svelte";
import { isDark, parseScheme } from "../themes/theme";
import SchemeChoice from "./SchemeChoice.svelte";

/**
 * The base16 scheme for each theme (decision 0022): the bundled catalog and the schemes imported
 * from files, an import button and "Restore default colors".
 */
let {
  light,
  dark,
  disabled = false,
  onchange,
}: {
  light: Scheme | null;
  dark: Scheme | null;
  disabled?: boolean;
  onchange: (change: { lightScheme?: Scheme | null; darkScheme?: Scheme | null }) => void;
} = $props();

type CatalogScheme = Scheme & { variant?: string };
/** The bundled catalog, loaded with this section only. */
let catalog = $state<CatalogScheme[]>([]);
let imported = $state<Scheme[]>([]);
let problem = $state("");
let file = $state<HTMLInputElement>();

onMount(() => {
  void import("../themes/base16-schemes.json").then((module) => {
    catalog = module.default;
  });
  void appImportedSchemes().then(
    (schemes) => {
      imported = schemes;
    },
    (e) => {
      problem = errorText(e);
    },
  );
});

/** Imported schemes first; the catalog's of the theme's kind, by its stated variant. */
const same = (a: Scheme, b: Scheme) => a.name === b.name && a.colors.join() === b.colors.join();
const offered = (forDark: boolean) => [
  ...imported.filter((scheme) => isDark(scheme) === forDark),
  // A catalog scheme imported again as is shows once, as imported.
  ...catalog
    .filter((scheme) => !imported.some((other) => same(other, scheme)))
    .filter(
      (scheme) =>
        (scheme.variant ?? (isDark(scheme) ? "dark" : "light")) === (forDark ? "dark" : "light"),
    ),
];
const lightSchemes = $derived(offered(false));
const darkSchemes = $derived(offered(true));
/** A catalog entry as kept: without its variant. */
const kept = (scheme: Scheme | null) => scheme && { name: scheme.name, colors: scheme.colors };

async function importFile(input: HTMLInputElement) {
  const chosen = input.files?.[0];
  input.value = "";
  if (!chosen) return;
  problem = "";
  const scheme = chosen.size <= 64 * 1024 ? parseScheme(await chosen.text()) : null;
  if (!scheme) {
    problem = t("themes.importInvalid", { file: chosen.name });
    return;
  }
  try {
    imported = await appSetImportedSchemes([
      ...imported.filter((other) => other.name !== scheme.name),
      scheme,
    ]);
    // An imported scheme is wanted now: it takes the theme it suits.
    onchange(isDark(scheme) ? { darkScheme: scheme } : { lightScheme: scheme });
  } catch (e) {
    problem = errorText(e);
  }
}

async function remove(scheme: Scheme) {
  try {
    imported = await appSetImportedSchemes(imported.filter((other) => other !== scheme));
  } catch (e) {
    problem = errorText(e);
  }
}
</script>

<div class="scheme">
  <span>{t("themes.light")}</span>
  <SchemeChoice label={t("themes.light")} value={light} schemes={lightSchemes} {disabled} onchange={(scheme) => onchange({ lightScheme: kept(scheme) })} />
</div>
<div class="scheme">
  <span>{t("themes.dark")}</span>
  <SchemeChoice label={t("themes.dark")} value={dark} schemes={darkSchemes} {disabled} onchange={(scheme) => onchange({ darkScheme: kept(scheme) })} />
</div>
{#if imported.length}
  <h4 class="heading">{t("themes.imported")}</h4>
  <ul class="imported" aria-label={t("themes.imported")}>
    {#each imported as scheme (scheme.name)}
      <li><span>{scheme.name}</span><IconButton quiet icon="trash" label={t("themes.remove", { name: scheme.name })} {disabled} onclick={() => remove(scheme)} /></li>
    {/each}
  </ul>
{/if}
{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
<div class="actions">
  <input bind:this={file} type="file" accept=".yaml,.yml" hidden onchange={(event) => importFile(event.currentTarget)} />
  <Button variant="neutral" {disabled} onclick={() => file?.click()}>{t("themes.import")}</Button>
  <Button variant="neutral" disabled={disabled || (light === null && dark === null)} onclick={() => onchange({ lightScheme: null, darkScheme: null })}>{t("themes.reset")}</Button>
</div>

<style>
.scheme { display: flex; flex-direction: column; gap: var(--space-1); margin: var(--space-3) 0; }
.heading { margin: 0 0 var(--space-1); font-size: var(--font-size-md); font-weight: 400; }
.imported { list-style: none; margin: 0 0 var(--space-3); padding: 0; }
.imported li { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
.problem { margin: 0 0 var(--space-3); font-size: var(--font-size-sm); color: var(--color-danger); }
.actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
</style>
