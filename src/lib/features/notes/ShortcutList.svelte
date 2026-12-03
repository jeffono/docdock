<script lang="ts">
import { t } from "../../i18n";
import ClearSearchButton from "../../ui/ClearSearchButton.svelte";
import { clearsSearch } from "../../ui/search-clear";
import TextField from "../../ui/TextField.svelte";
import { activation } from "../preferences/activation.svelte";
import { filterShortcuts } from "./shortcut-search";
import { editorShortcuts, panelShortcuts, taskShortcuts } from "./shortcuts";

let query = $state("");
let field = $state<HTMLInputElement>();
const panel = $derived(
  filterShortcuts(
    [
      {
        key: activation.shortcut ?? t("preferences.activationNone"),
        description: t("shortcut.global"),
      },
      ...panelShortcuts.map(([key, description]) => ({ key, description: t(description) })),
      { key: t("link.gestures"), description: t("link.openBrowser") },
    ],
    query,
  ),
);
const tasks = $derived(
  filterShortcuts(
    taskShortcuts.map(([key, description]) => ({ key, description: t(description) })),
    query,
  ),
);
const editor = $derived(
  filterShortcuts(
    editorShortcuts.map(({ key, description, level }) => ({
      key,
      description: t(description, { level }),
    })),
    query,
  ),
);

export function focusSearch() {
  query = "";
  field?.focus({ preventScroll: true });
}
</script>

<div class="search"><TextField bind:ref={field} bind:value={query} aria-label={t("shortcut.search")} placeholder={t("shortcut.search")} onkeydown={(event) => { if (clearsSearch(event, query, false)) { event.preventDefault(); query = ""; } }} /><ClearSearchButton visible={query.length > 0} onclick={() => { query = ""; field?.focus(); }} /></div>
{#if panel.length}
<h3>{t("preferences.panelKeys")}</h3>
<dl>{#each panel as { key, description }}<div><dt>{key}</dt><dd>{description}</dd></div>{/each}</dl>
{/if}
{#if tasks.length}
<h3>{t("tasks.label")}</h3>
<dl>{#each tasks as { key, description }}<div><dt>{key}</dt><dd>{description}</dd></div>{/each}</dl>
{/if}
{#if editor.length}
<h3>{t("preferences.editorKeys")}</h3>
<dl>{#each editor as { key, description }}<div><dt>{key}</dt><dd>{description}</dd></div>{/each}</dl>
{/if}
{#if !panel.length && !tasks.length && !editor.length}<p role="status">{t("shortcut.noMatches")}</p>{/if}

<style>
.search { position: relative; display: flex; align-items: center; margin-bottom: var(--space-3); }
.search :global(input) { padding-right: calc(var(--size-control) + var(--space-1)); }
p { font-size: var(--font-size-sm); color: var(--color-muted); }
h3 { font-size: var(--font-size-md); font-weight: 600; margin: 0 0 var(--space-2); }
dl { margin: 0 0 var(--space-4); font-size: var(--font-size-sm); }
dl div { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-3); padding: var(--space-2) 0; border-bottom: 1px solid var(--color-line); }
dt { overflow-wrap: anywhere; }
dd { margin: 0; color: var(--color-muted); }
</style>
