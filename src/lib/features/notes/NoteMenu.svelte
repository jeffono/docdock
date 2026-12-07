<script lang="ts" module>
import type { NoteAction } from "../../ipc";

/** A shared card menu item, including revealing the file and toggling its post-it (`float`). */
export type NoteMenuAction =
  | Exclude<NoteAction, "edit" | "followLink" | "copyLink">
  | "float"
  | "reveal";
</script>

<script lang="ts">
// The items of a note's card menu, inside a `Menu`: the panel's card and the note's post-it show
// the same ones. Changes are blocked while a post-it edits the note.
import { t } from "../../i18n";

let {
  pinned,
  archived,
  floating,
  missingDates,
  blocked,
  datesBusy = false,
  shortcuts = true,
  onaction,
}: {
  pinned: boolean;
  archived: boolean;
  /** A post-it shows the note. */
  floating: boolean;
  missingDates: boolean;
  /** A post-it edits the note: it cannot be renamed, moved, archived or deleted. */
  blocked: boolean;
  datesBusy?: boolean;
  /** The panel's shortcuts, which a post-it does not take. */
  shortcuts?: boolean;
  onaction: (action: NoteMenuAction) => void;
} = $props();
</script>

{#snippet key(text: string)}{#if shortcuts}<kbd>{text}</kbd>{/if}{/snippet}

{#if blocked}<p>{t("floating.editing")}</p>{/if}
<button role="menuitem" tabindex="-1" disabled={blocked} onclick={() => onaction("rename")}>{t("menu.rename")}{@render key("F2")}</button>
<button role="menuitem" tabindex="-1" onclick={() => onaction(pinned ? "unpin" : "pin")}>{t(pinned ? "menu.unpin" : "menu.pin")}{@render key("Ctrl+D")}</button>
<button role="menuitem" tabindex="-1" disabled={blocked} onclick={() => onaction("move")}>{t("menu.move")}{@render key("Ctrl+M")}</button>
<button role="menuitem" tabindex="-1" disabled={blocked} onclick={() => onaction("archive")}>{t(archived ? "menu.unarchive" : "menu.archive")}</button>
<button role="menuitem" tabindex="-1" onclick={() => onaction("float")}>{t(floating ? "float.unfloat" : "float.open")}</button>
{#if missingDates}
  <button role="menuitem" tabindex="-1" disabled={datesBusy} onclick={() => onaction("addDates")}>{t("dates.add")}</button>
{/if}
<hr />
<button role="menuitem" tabindex="-1" onclick={() => onaction("reveal")}>{t("menu.reveal")}</button>
<hr />
<button role="menuitem" tabindex="-1" disabled={blocked} onclick={() => onaction("delete")}>{t("menu.delete")}{@render key("Ctrl+Delete")}</button>
