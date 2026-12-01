<script lang="ts">
import { onMount } from "svelte";
import { errorText, t } from "../../i18n";
import { vaultFile, vaultUnlock } from "../../ipc";
import Button from "../../ui/Button.svelte";
import { loadVault, vaultPath } from "./vault-store";

/** `space`: the space whose vault opens, such as the primary one for the Scratchpad; the active one without it. */
let { space }: { space?: string } = $props();
let busy = $state(false);
let error = $state("");
let own = $state<string | null>(null);
const file = $derived(space ? own : $vaultPath);
onMount(() => {
  if (space) return;
  void loadVault().catch((e) => {
    error = errorText(e);
  });
});
$effect(() => {
  const asked = space;
  if (!asked) return;
  void vaultFile(asked)
    .then((found) => {
      if (space === asked) own = found;
    })
    .catch((e) => {
      error = errorText(e);
    });
});
async function unlock() {
  busy = true;
  error = "";
  try {
    await vaultUnlock(space);
  } catch (e) {
    error = errorText(e);
  } finally {
    busy = false;
  }
}
</script>

{#if file}
  <Button disabled={busy} onclick={unlock}>{t("vault.unlock")}</Button>
{/if}
{#if error}<p role="alert">{error}</p>{/if}

<style>
p { color: var(--color-danger); margin: var(--space-2) 0; }
</style>
