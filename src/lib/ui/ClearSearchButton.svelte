<script lang="ts">
import { t } from "../i18n";
import IconButton from "./IconButton.svelte";

let { visible, onclick }: { visible: boolean; onclick: () => void } = $props();
</script>

{#if visible}
  <div class="clear"><IconButton quiet icon="x" label={t("search.clear")} {onclick} /></div>
{/if}

<style>
  .clear { position: absolute; right: 0; display: flex; }
</style>
