<script lang="ts">
import { onMount } from "svelte";
import { applyNoteText, textSizes } from "../../fonts";
import { dateTime, errorText, type MessageKey, t } from "../../i18n";
import {
  type ActiveFolder,
  appAutostart,
  appFonts,
  appNoteText,
  appSetAutostart,
  appSetNoteText,
  blockingSetAllowed,
  blockingSites,
  linkDestinations,
  type NoteTextStyle,
  notePreviewModes,
  notesBackfillDates,
  notesFolder,
  notesMissingDates,
  notesRecycleImages,
  notesTrash,
  notesTrashEmpty,
  notesTrashRestore,
  notesUnusedImages,
  onAutostartChanged,
  onNotesChanged,
  onNoteText,
  onUpdateState,
  type PaletteColor,
  type PanelFocus,
  panelResize,
  panelSetSide,
  permissionForget,
  permissionList,
  type SitePermission,
  type Space,
  spacesAdd,
  spacesHasScratchpad,
  spacesMove,
  spacesRemove,
  spacesRename,
  spacesSetPrimary,
  spellingLanguages,
  type TrashItem,
  tabWheelModes,
  type UnusedImages,
  type UpdateStatus,
  updateCheck,
  updateRestart,
  updateStatus,
  vaultChoose,
  vaultClear,
} from "../../ipc";
import { appearance, chooseTheme } from "../../theme.svelte";
import Button from "../../ui/Button.svelte";
import ConfirmDialog from "../../ui/ConfirmDialog.svelte";
import Icon from "../../ui/Icon.svelte";
import IconButton from "../../ui/IconButton.svelte";
import TextField from "../../ui/TextField.svelte";
import { attachmentKind, noteAssetUrl } from "../notes/asset-url";
import { backfillNotice } from "../notes/backfill";
import { folderNotice } from "../notes/folder-state";
import NoteOrder from "../notes/NoteOrder.svelte";
import {
  autoCollapseSections,
  noteOrderBusy,
  recordFrontmatterDates,
  relativeDates,
  setAutoCollapseSections,
  setRecordFrontmatterDates,
  setRelativeDates,
} from "../notes/order-store";
import {
  loadNotePreviewMode,
  notePreviewMode,
  setNotePreviewMode,
} from "../notes/preview-mode-store";
import { relativeDate } from "../notes/relative-date";
import ShortcutList from "../notes/ShortcutList.svelte";
import {
  loadNoteSearchSuggestions,
  noteSearchSuggestions,
  setNoteSearchSuggestions,
} from "../notes/search-suggestions-store";
import { primaryChange } from "../notes/spaces";
import { loadSpaces, spaces } from "../notes/spaces-store";
import { loadSpelling, setSpelling, spellingOn } from "../notes/spelling-store";
import {
  loadTaskPreferences,
  setTaskPreferences,
  taskPreferences,
} from "../tasks/preferences-store";
import { blockingRevision } from "../web/blocking-store";
import ActivationShortcut from "./ActivationShortcut.svelte";
import FontChoice from "./FontChoice.svelte";
import { linkDestination, loadLinkDestination, setLinkDestination } from "./link-destination-store";
import PaletteEditor from "./PaletteEditor.svelte";
import SearchProvider from "./SearchProvider.svelte";
import {
  escapeClearsSearch,
  loadEscapeClearsSearch,
  setEscapeClearsSearch,
} from "./search-clear-store";
import ThemeSchemes from "./ThemeSchemes.svelte";
import { loadTabWheelMode, setTabWheelMode, tabWheelMode } from "./tab-wheel-store";
import UnlockVault from "./UnlockVault.svelte";
import { loadVault } from "./vault-store";

let {
  side,
  width,
  choose,
  switchScratchpad,
}: {
  side: PanelFocus["side"];
  /** The panel's own width, the setting's current value. */
  width: number;
  choose: () => Promise<string | undefined>;
  /** Runs `change` with the Scratchpad saved and held, then has it read its folder again; false
   * when it could not save first. */
  switchScratchpad: (change: () => Promise<void>) => Promise<boolean>;
} = $props();
const sections = ["general", "appearance", "browser", "shortcuts", "trash", "about"] as const;
const themes = ["system", "light", "dark"] as const;
let section = $state<(typeof sections)[number]>("general");
let folder = $state<ActiveFolder | null>(null);
/** The folder choices of the folder shown, for the commands on it (`ActiveFolder`). */
const chosen = () => folder?.choices ?? -1;
let error = $state("");
let allowedSites = $state<string[]>([]);
let sitePermissions = $state<SitePermission[]>([]);
let busy = $state(false);
let autostart = $state<boolean | null>(null);
/** The checker's languages by name in the UI language; null until read. */
let spellingNames = $state<string[] | null>(null);
let updates = $state<UpdateStatus | null>(null);
let canRestart = $derived(updates?.phase === "ready" || updates?.phase === "installFailed");
let confirm: ConfirmDialog;
/** The trash inside the notes folder; null while the folder is away. */
let trash = $state<TrashItem[] | null>([]);
/** Where the last restored item went. */
let restored = $state("");
const away = ["noFolder", "folderUnavailable", "folderMissing", "folderUnrecognized"];
/** Bumped when the list is dropped, so an answer still on its way, or a restore or empty that
 * started before, brings no names back. */
let trashLoads = 0;
async function loadTrash() {
  const load = ++trashLoads;
  try {
    const items = await notesTrash();
    if (load === trashLoads) trash = items;
  } catch (e) {
    if (!away.includes((e as { code?: string }).code ?? "")) throw e;
    if (load === trashLoads) trash = null;
  }
}
/** Note names stay out of memory outside the Trash section and while the folder is away (0009). */
function forgetTrash(items: TrashItem[] | null) {
  trashLoads++;
  trash = items;
  restored = "";
}
/** The item's name as the notes list shows it. */
function trashName({ path, folder }: TrashItem) {
  if (path === null) return t("trash.unrecognized");
  const name = path.slice(path.lastIndexOf("/") + 1);
  return folder ? name : name.replace(/\.md$/i, "");
}
/** Where it was; for an entry whose item cannot be told, where it is, to look at in File Explorer. */
function trashFolder({ id, path }: TrashItem) {
  if (path === null) return `.docdock/trash/${id}`;
  const at = path.lastIndexOf("/");
  return at < 0 ? t("trash.root") : path.slice(0, at);
}
async function restore(item: TrashItem) {
  restored = "";
  const load = trashLoads;
  const issued = chosen();
  await action(async () => {
    try {
      const path = await notesTrashRestore(issued, item.id);
      if (load === trashLoads) restored = path;
    } finally {
      if (load === trashLoads) await loadTrashSection();
    }
  });
}
async function emptyTrash() {
  const issued = chosen();
  const ids = trash?.map((item) => item.id) ?? [];
  const count = ids.length;
  const text = count === 1 ? t("trash.emptyOne") : t("trash.emptyMany", { count });
  if (!(await confirm.ask(t("trash.emptyTitle"), text, t("trash.emptyConfirm"), undefined, true)))
    return;
  restored = "";
  const load = trashLoads;
  await action(async () => {
    try {
      await notesTrashEmpty(issued, ids);
    } finally {
      if (load === trashLoads) await loadTrashSection();
    }
  });
}
/** Restoring or emptying the trash changes which images are unused, and sending images away fills it. */
async function loadTrashSection() {
  await Promise.all([loadTrash(), loadImages()]);
}
$effect(() => {
  if (section !== "trash") {
    forgetTrash([]);
    forgetImages(undefined);
    return;
  }
  restored = "";
  void action(loadTrashSection);
});

/** Undefined while loading, null while the folder is away. */
let images = $state<UnusedImages | null>();
let selected = $state<string[]>([]);
let imageLoads = 0;
/** The folder choices the shown images were listed under, which sending them away passes. */
let imagesChosen = -1;
function forgetImages(value: null | undefined) {
  imageLoads++;
  images = value;
  selected = [];
}
async function loadImages() {
  const load = ++imageLoads;
  const listedUnder = chosen();
  try {
    const items = await notesUnusedImages();
    if (load !== imageLoads) return;
    imagesChosen = listedUnder;
    const available = new Set(items.paths);
    selected =
      images?.folderId === items.folderId ? selected.filter((path) => available.has(path)) : [];
    images = items;
  } catch (e) {
    if (load !== imageLoads) return;
    forgetImages(null);
    if (!away.includes((e as { code?: string }).code ?? "")) throw e;
  }
}
function recycleImages() {
  if (!images || selected.length === 0) return;
  const { folderId } = images;
  const paths = [...selected];
  void action(async () => {
    try {
      await notesRecycleImages(imagesChosen, folderId, paths);
    } finally {
      if (section === "trash") await loadTrashSection();
    }
  });
}

$effect(() => {
  if (section !== "about") return;
  updates = null;
  let disposed = false;
  let reported = false;
  let unlisten: (() => void) | undefined;
  void (async () => {
    const stop = await onUpdateState((status) => {
      if (disposed) return;
      reported = true;
      updates = status;
    });
    if (disposed) {
      stop();
      return;
    }
    unlisten = stop;
    const initial = await updateStatus();
    // A transition received during the read takes precedence over the snapshot.
    if (!disposed && !reported) updates = initial;
  })().catch((e) => {
    if (!disposed) error = errorText(e);
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
});
async function action(work: () => Promise<void>) {
  busy = true;
  error = "";
  try {
    await work();
  } catch (e) {
    error = errorText(e);
  } finally {
    busy = false;
  }
}
/** A failed choice leaves the theme as it was; the clicked radio must not stay checked. */
function resetTheme() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="theme"]'))
    input.checked = input.value === appearance.theme;
}
/** Note text's font and size; `null` until read. */
let noteText = $state<NoteTextStyle | null>(null);
/** The installed families; empty until listed, or when they cannot be. */
let families = $state<string[]>([]);
let familiesFailed = $state(false);
function setNoteText(change: Partial<NoteTextStyle>) {
  if (!noteText) return;
  const next = { ...noteText, ...change };
  return action(async () => {
    const text = await appSetNoteText(next);
    // Before the palette editor reads its default hues again, whichever arrives first of this
    // answer and the panel's `note-text` event.
    applyNoteText(text);
    noteText = text;
  }).finally(resetTextSize);
}
/**
 * Saves the palette without disabling the section, which would close a color picker still open
 * while its color is saved as it changes.
 */
function savePalette(palette: PaletteColor[] | null) {
  if (!noteText) return;
  appSetNoteText({ ...noteText, palette }).then(
    (text) => {
      noteText = text;
    },
    (e) => {
      error = errorText(e);
    },
  );
}
/** A failed choice leaves the size as it was; the clicked radio must not stay checked. */
function resetTextSize() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="text-size"]'))
    input.checked = input.value === noteText?.size;
}
function resetNotePreview() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="note-preview"]'))
    input.checked = input.value === $notePreviewMode;
}
function resetTaskFormat() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="task-format"]'))
    input.checked = input.value === $taskPreferences?.format;
}
function resetLinkDestination() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="link-destination"]'))
    input.checked = input.value === $linkDestination;
}
function resetTabWheel() {
  for (const input of document.querySelectorAll<HTMLInputElement>('input[name="tab-wheel"]'))
    input.checked = input.value === $tabWheelMode;
}
let missingDates = $state<number | null>(null);
let datesNotice = $state("");
let datesLoads = 0;
async function refreshFolder() {
  const load = ++datesLoads;
  const next = await notesFolder();
  if (load !== datesLoads) return;
  if (folder?.path !== next?.path || next?.state !== "available") datesNotice = "";
  folder = next;
  missingDates = null;
  if (next?.state !== "available") return;
  const count = await notesMissingDates(next.choices);
  if (load === datesLoads) missingDates = count;
}
/** Each space keeps its own Scratchpad file: asks before the Scratchpad shows another one. */
function makePrimary(space: Space) {
  return action(async () => {
    const how = await primaryChange($spaces, space.id, spacesHasScratchpad);
    if (how.kind === "none") return;
    if (how.kind === "ask") {
      const named = (id: string | null) => $spaces.spaces.find((each) => each.id === id);
      // The path tells apart spaces whose folders share a name.
      const where = (each?: Space) => (each ? `${each.name} (${each.folder})` : "");
      const away = how.unavailable.map((id) =>
        t("spaces.primaryUnavailable", { name: named(id)?.name ?? "" }),
      );
      const text = [
        t("spaces.primaryConfirm", { name: where(space), current: where(named($spaces.primary)) }),
        ...away,
      ].join(" ");
      if (!(await confirm.ask(t("spaces.primaryTitle"), text, t("spaces.makePrimary")))) return;
    }
    const changed = await switchScratchpad(async () => {
      spaces.set(await spacesSetPrimary(space.id));
    });
    if (!changed) error = t("scratchpad.exitBusy");
  });
}
/** Only the settings forget the space; its folder stays as it is. */
async function removeSpace(space: Space) {
  const text = t("spaces.removeConfirm", { name: space.name });
  if (!(await confirm.ask(t("spaces.remove"), text, t("spaces.removeAction")))) return;
  await action(async () => spaces.set(await spacesRemove(space.id)));
}
function renameSpace(space: Space, field: HTMLInputElement) {
  const name = field.value.trim();
  if (!name) {
    field.value = space.name;
    return;
  }
  if (name !== space.name) void action(async () => spaces.set(await spacesRename(space.id, name)));
}
/** The active space's vault also unlocks from Notes, which reads it from the shared store. */
function changeVault(space: Space, change: (id: string) => Promise<unknown>) {
  return action(async () => {
    await change(space.id);
    await loadSpaces();
    if (space.id === $spaces.active) await loadVault();
  });
}
function addDates() {
  return action(async () => {
    const current = folder?.path;
    const issued = chosen();
    const count = await notesMissingDates(issued);
    if (!count || folder?.path !== current || folder?.state !== "available") return;
    if (!(await confirm.ask(t("dates.add"), t("dates.confirm", { count }), t("dates.add")))) return;
    if (folder?.path !== current || folder?.state !== "available") return;
    const report = await notesBackfillDates(issued);
    if (folder?.path === current) datesNotice = backfillNotice(report);
    await refreshFolder();
  });
}
onMount(() => {
  void appNoteText().then(
    (text) => {
      noteText = text;
    },
    (e) => {
      error = errorText(e);
    },
  );
  void appFonts().then(
    (names) => {
      families = names;
    },
    () => {
      familiesFailed = true;
    },
  );
  const noteTextChanged = onNoteText((text) => {
    noteText = text;
  });
  void loadNoteSearchSuggestions().catch((e) => {
    error = errorText(e);
  });
  void loadNotePreviewMode().catch((e) => {
    error = errorText(e);
  });
  void loadTaskPreferences().catch((e) => {
    error = errorText(e);
  });
  void loadEscapeClearsSearch().catch((e) => {
    error = errorText(e);
  });
  void loadTabWheelMode().catch((e) => {
    error = errorText(e);
  });
  void loadLinkDestination().catch((e) => {
    error = errorText(e);
  });
  void action(async () => {
    allowedSites = await blockingSites();
    sitePermissions = await permissionList();
    await refreshFolder();
    await loadSpaces();
    await loadVault();
    await loadSpelling();
    const names = new Intl.DisplayNames(document.documentElement.lang || "en", {
      type: "language",
    });
    spellingNames = (await spellingLanguages()).map((tag) => names.of(tag) ?? tag);
  });
  const notesChanged = onNotesChanged(() => {
    void refreshFolder()
      .then(() => {
        if (folder?.state !== "available") {
          forgetTrash(null);
          if (section === "trash") forgetImages(null);
        } else if (section === "trash") return loadTrashSection();
      })
      .catch((e) => {
        error = errorText(e);
      });
  });
  let disposed = false;
  let unlisten: (() => void) | undefined;
  void (async () => {
    const stop = await onAutostartChanged((enabled) => {
      autostart = enabled;
    });
    if (disposed) {
      stop();
      return;
    }
    unlisten = stop;
    const initial = await appAutostart();
    // A change reported while this read was in flight is newer.
    if (autostart === null) autostart = initial;
  })().catch((e) => {
    if (!disposed) error = errorText(e);
  });
  return () => {
    disposed = true;
    unlisten?.();
    void notesChanged.then((stop) => stop());
    void noteTextChanged.then((stop) => stop());
  };
});
</script>


<ConfirmDialog bind:this={confirm} />

<section aria-label={t("preferences.title")}>
  <h1>{t("preferences.title")}</h1>
  <nav aria-label={t("preferences.title")}>
    {#each sections as item}
      <button class:active={section === item} aria-pressed={section === item} onclick={() => { section = item; }}>{t(`preferences.${item}`)}</button>
    {/each}
  </nav>
  {#if error}<p role="alert">{error}</p>{/if}
  <section class="settings" aria-label={t(`preferences.${section}`)}>
    {#if section === "general"}
      <div class="setting">
        <h3>{t("spaces.label")}</h3>
        {#if $spaces.spaces.length === 0}
          <p class="path">{t("notes.chooseHint")}</p>
          <Button variant="neutral" disabled={busy} onclick={() => action(async () => { error = (await choose()) ?? ""; await refreshFolder(); })}>{t("notes.choose")}</Button>
        {:else}
          <p>{t("spaces.hint")}</p>
          <p>{t("vault.hint")}</p>
          <ul class="spaces">
            {#each $spaces.spaces as space, index (space.id)}
              {@const active = space.id === $spaces.active}
              {@const primary = space.id === $spaces.primary}
              <li>
                <div class="space-head">
                  <TextField value={space.name} aria-label={t("spaces.name")} disabled={busy} onchange={(event) => renameSpace(space, event.currentTarget)} />
                  <IconButton quiet icon="arrowUp" label={t("spaces.moveUp")} disabled={busy || index === 0} onclick={() => action(async () => spaces.set(await spacesMove(space.id, index - 1)))} />
                  <IconButton quiet icon="arrowDown" label={t("spaces.moveDown")} disabled={busy || index === $spaces.spaces.length - 1} onclick={() => action(async () => spaces.set(await spacesMove(space.id, index + 1)))} />
                  <IconButton quiet icon="x" label={t(active || primary ? "spaces.removeHint" : "spaces.remove")} disabled={busy || active || primary} onclick={() => removeSpace(space)} />
                </div>
                {#if primary || active}
                  <p class="tags">{#if primary}<span>{t("spaces.primary")}</span>{/if}{#if active}<span>{t("spaces.active")}</span>{/if}</p>
                {/if}
                <p class="path">{space.folder}</p>
                {#if active && folder && folder.state !== "available"}<p role="alert">{t(folderNotice(folder.state))}</p><UnlockVault />{/if}
                {#if space.vaultFile}<p class="path">{t("vault.label")}: {space.vaultFile}</p>{/if}
                <div class="space-actions">
                  {#if active}<Button variant="neutral" disabled={busy} onclick={() => action(async () => { error = (await choose()) ?? ""; await refreshFolder(); })}>{t("notes.choose")}</Button>{/if}
                  {#if !primary}<Button variant="neutral" disabled={busy} onclick={() => makePrimary(space)}>{t("spaces.makePrimary")}</Button>{/if}
                  <Button variant="neutral" disabled={busy} onclick={() => changeVault(space, vaultChoose)}>{t("vault.choose")}</Button>
                  {#if space.vaultFile}<Button variant="neutral" disabled={busy} onclick={() => changeVault(space, vaultClear)}>{t("vault.clear")}</Button>{/if}
                </div>
              </li>
            {/each}
          </ul>
          <Button variant="neutral" disabled={busy} onclick={() => action(async () => spaces.set(await spacesAdd()))}>{t("spaces.add")}</Button>
        {/if}
      </div>
      <div class="setting"><h3>{t("order.label")}</h3><NoteOrder preferences /><p>{t("order.search")}</p></div>
      <div class="setting">
        <label><input type="checkbox" checked={$relativeDates} disabled={busy || $noteOrderBusy} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $relativeDates; void action(() => setRelativeDates(enabled)); }} />{t("preferences.relativeDates")}</label>
      </div>
      <div class="setting">
        <label><input type="checkbox" checked={$autoCollapseSections} disabled={busy || $noteOrderBusy} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $autoCollapseSections; void action(() => setAutoCollapseSections(enabled)); }} />{t("preferences.autoCollapseSections")}</label>
        <p>{t("preferences.autoCollapseSectionsHint")}</p>
      </div>
      <div class="setting">
        <label><input type="checkbox" checked={$recordFrontmatterDates} disabled={busy || $noteOrderBusy} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $recordFrontmatterDates; void action(() => setRecordFrontmatterDates(enabled)); }} />{t("preferences.recordFrontmatterDates")}</label>
        {#if missingDates !== null}
          <p>{t("dates.missing", { count: missingDates })}</p>
          {#if missingDates > 0}<Button variant="neutral" disabled={busy} onclick={addDates}>{t("dates.add")}</Button>{/if}
        {/if}
        {#if datesNotice}<p role="status">{datesNotice}</p>{/if}
      </div>
      <fieldset disabled={busy || $notePreviewMode === null}>
        <legend>{t("preferences.notePreview")}</legend>
        {#each notePreviewModes as mode}
          <label><input type="radio" name="note-preview" value={mode} checked={$notePreviewMode === mode} onchange={() => action(() => setNotePreviewMode(mode).catch((e) => { resetNotePreview(); throw e; }))} />{t(`preferences.notePreview.${mode}`)}</label>
        {/each}
        <p class="hint">{t("preferences.notePreviewHint")}</p>
      </fieldset>
      <fieldset disabled={busy || $taskPreferences === null}>
        <legend>{t("preferences.taskFormat")}</legend>
        {#each ["emoji", "dataview"] as const as format}
          <label><input type="radio" name="task-format" value={format} checked={$taskPreferences?.format === format} onchange={() => action(() => setTaskPreferences($taskPreferences!, { format }).catch((e) => { resetTaskFormat(); throw e; }))} />{t(`preferences.taskFormat.${format}`)}</label>
        {/each}
        <p class="hint">{t("preferences.taskFormatHint")}</p>
      </fieldset>
      <div class="setting">
        <label><input type="checkbox" checked={$noteSearchSuggestions === true} disabled={busy || $noteSearchSuggestions === null} aria-describedby="note-search-suggestions-hint" onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $noteSearchSuggestions === true; void action(() => setNoteSearchSuggestions(enabled)); }} />{t("preferences.noteSearchSuggestions")}</label>
        <p id="note-search-suggestions-hint">{t("preferences.noteSearchSuggestionsHint")}</p>
      </div>
      <div class="setting">
        <label><input type="checkbox" checked={$escapeClearsSearch === true} disabled={busy || $escapeClearsSearch === null} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $escapeClearsSearch === true; void action(() => setEscapeClearsSearch(enabled)); }} />{t("preferences.escapeClearsSearch")}</label>
      </div>
      <div class="setting">
        <label><input type="checkbox" checked={$spellingOn} disabled={busy} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = $spellingOn; void action(() => setSpelling(enabled)); }} />{t("preferences.spelling")}</label>
        {#if spellingNames}<p>{spellingNames.length > 0 ? t("preferences.spellingLanguages", { languages: spellingNames.join(", ") }) : t("preferences.spellingNone")}</p>{/if}
      </div>
      <fieldset disabled={busy}>
        <legend>{t("preferences.side")}</legend>
        {#each ["left", "right"] as value}
          <label><input type="radio" name="side" checked={side === value} onchange={() => action(() => panelSetSide(value as PanelFocus["side"]))} />{t(`preferences.${value}` as MessageKey)}</label>
        {/each}
      </fieldset>
      <fieldset disabled={busy || $tabWheelMode === null}>
        <legend>{t("preferences.tabWheel")}</legend>
        {#each tabWheelModes as mode}
          <label><input type="radio" name="tab-wheel" value={mode} checked={$tabWheelMode === mode} onchange={() => action(() => setTabWheelMode(mode).catch((e) => { resetTabWheel(); throw e; }))} />{t(`preferences.tabWheel.${mode}`)}</label>
        {/each}
        <p class="hint">{t("preferences.tabWheelHint")}</p>
      </fieldset>
      <div class="setting">
        <label><input type="checkbox" checked={autostart === true} disabled={busy || autostart === null} onchange={(event) => { const enabled = event.currentTarget.checked; event.currentTarget.checked = autostart === true; void action(() => appSetAutostart(enabled)); }} />{t("preferences.autostart")}</label>
      </div>
    {:else if section === "appearance"}
      <fieldset disabled={busy}>
        <legend>{t("preferences.theme")}</legend>
        {#each themes as value}
          <label><input type="radio" name="theme" {value} checked={appearance.theme === value} onchange={() => action(() => chooseTheme(value).catch((e) => { resetTheme(); throw e; }))} />{t(`preferences.${value}`)}</label>
        {/each}
      </fieldset>
      <fieldset disabled={busy || !noteText}>
        <legend>{t("themes.title")}</legend>
        <p class="hint">{t("themes.hint")}</p>
        <ThemeSchemes light={noteText?.lightScheme ?? null} dark={noteText?.darkScheme ?? null} disabled={busy || !noteText} onchange={(change) => setNoteText(change)} />
      </fieldset>
      <fieldset disabled={busy || !noteText}>
        <legend>{t("preferences.noteText")}</legend>
        <p class="hint">{t("preferences.noteTextHint")}</p>
        <div class="font">
          <span>{t("preferences.textFont")}</span>
          <FontChoice label={t("preferences.textFont")} value={noteText?.font ?? null} mono={false} {families} disabled={busy || !noteText} onchange={(font) => setNoteText({ font })} />
        </div>
        <div class="font">
          <span>{t("preferences.codeFont")}</span>
          <FontChoice label={t("preferences.codeFont")} value={noteText?.mono ?? null} mono={true} {families} disabled={busy || !noteText} onchange={(mono) => setNoteText({ mono })} />
        </div>
        {#if familiesFailed}<p class="hint">{t("preferences.fontsUnavailable")}</p>{/if}
        <div class="sizes" role="radiogroup" aria-label={t("preferences.textSize")}>
          <span>{t("preferences.textSize")}</span>
          <div>
            {#each textSizes as size}
              <label><input type="radio" name="text-size" value={size} checked={noteText?.size === size} onchange={() => setNoteText({ size })} />{t(`preferences.textSize.${size}`)}</label>
            {/each}
          </div>
        </div>
        <Button variant="neutral" disabled={busy || !noteText || (noteText.font === null && noteText.mono === null && noteText.size === "default")} onclick={() => setNoteText({ font: null, mono: null, size: "default" })}>{t("preferences.noteTextReset")}</Button>
      </fieldset>
      <fieldset disabled={!noteText}>
        <legend>{t("palette.title")}</legend>
        <p class="hint">{t("palette.hint")}</p>
        <!-- The default hues come from the schemes' tokens: read again when they change. -->
        {#key `${noteText?.lightScheme?.colors.join()}|${noteText?.darkScheme?.colors.join()}`}
          <PaletteEditor palette={noteText?.palette ?? null} disabled={!noteText} onchange={savePalette} />
        {/key}
        <label class="html-colors"><input type="checkbox" checked={noteText?.htmlColors ?? false} disabled={busy || !noteText} onchange={(event) => { const htmlColors = event.currentTarget.checked; event.currentTarget.checked = noteText?.htmlColors ?? false; void setNoteText({ htmlColors }); }} />{t("palette.html")}</label>
      </fieldset>
      <div class="setting">
        <h3>{t("preferences.width")}</h3>
        <p>{t("preferences.widthValue", { width })}</p>
        <p>{t("preferences.widthHint")}</p>
        <Button variant="neutral" disabled={busy} onclick={() => action(() => panelResize(null, true))}>{t("preferences.widthReset")}</Button>
      </div>
    {:else if section === "browser"}
      <fieldset disabled={busy || $linkDestination === null}>
        <legend>{t("preferences.linkDestination")}</legend>
        {#each linkDestinations as destination}
          <label><input type="radio" name="link-destination" value={destination} checked={$linkDestination === destination} onchange={() => action(() => setLinkDestination(destination).catch((e) => { resetLinkDestination(); throw e; }))} />{t(`preferences.linkDestination.${destination}`)}</label>
        {/each}
        <p class="hint">{t("preferences.linkDestinationHint")}</p>
      </fieldset>
      <div class="setting"><SearchProvider /></div>
      <div class="setting">
        <h3>{t("blocking.sites")}</h3>
        <p>{t("blocking.hint")}</p>
        {#if allowedSites.length === 0}<p>{t("blocking.empty")}</p>{:else}
          <ul class="trash">
            {#each allowedSites as site (site)}
              <li><span class="item path">{site}</span><Button variant="neutral" disabled={busy} onclick={() => action(async () => {
                try { await blockingSetAllowed(`https://${site}/`, false); }
                finally { allowedSites = await blockingSites(); blockingRevision.update(value => value + 1); }
              })}>{t("blocking.remove")}</Button></li>
            {/each}
          </ul>
        {/if}
      </div>
      <div class="setting">
        <h3>{t("permission.sites")}</h3>
        <p>{t("permission.hint")}</p>
        {#if sitePermissions.length === 0}<p>{t("permission.empty")}</p>{:else}
          <ul class="trash">
            {#each sitePermissions as entry (entry.site + entry.kind)}
              <li><span class="item"><span class="name">{entry.site}</span><small>{t(`permission.kind.${entry.kind}`)} · {t(entry.decision === "allow" ? "permission.allowed" : "permission.blocked")}</small></span><Button variant="neutral" disabled={busy} onclick={() => action(async () => {
                try { await permissionForget(entry.site, entry.kind); }
                finally { sitePermissions = await permissionList(); }
              })}>{t("blocking.remove")}</Button></li>
            {/each}
          </ul>
        {/if}
      </div>
    {:else if section === "trash"}
      <div class="setting">
        <p>{t("trash.about")}</p>
        {#if trash === null}
          <p>{t("trash.unavailable")}</p>
        {:else if trash.length === 0}
          <p>{t("trash.empty")}</p>
        {:else}
          <ul class="trash">
            {#each trash as item (item.id)}
              <li>
                <div class="item">
                  <span class="name">{trashName(item)}</span>
                  <small>{trashFolder(item)} · <span title={dateTime(item.deleted)}>{relativeDate(item.deleted, Date.now(), document.documentElement.lang || "en")}</span></small>
                </div>
                {#if item.path !== null}<Button variant="neutral" disabled={busy} onclick={() => restore(item)}>{t("trash.restore")}</Button>{/if}
              </li>
            {/each}
          </ul>
          <Button variant="danger" disabled={busy} onclick={emptyTrash}>{t("trash.emptyAction")}</Button>
        {/if}
        {#if restored}<p class="restored" role="status">{t("trash.restored", { path: restored })}</p>{/if}
      </div>
      <div class="setting">
        <h3>{t("unusedImages.title")}</h3>
        {#if images === undefined}
          {#if !error}<p role="status">{t("unusedImages.loading")}</p>{/if}
        {:else if images === null}
          {#if !error}<p>{t("unusedImages.unavailable")}</p>{/if}
        {:else if images.paths.length === 0}
          <p role="status">{t("unusedImages.empty")}</p>
        {:else}
          <p>{t("unusedImages.about")}</p>
          <div class="image-actions">
            <label>
              <input type="checkbox" disabled={busy} checked={selected.length === images.paths.length}
                indeterminate={selected.length > 0 && selected.length < images.paths.length}
                onchange={(event) => { selected = event.currentTarget.checked ? [...(images?.paths ?? [])] : []; }} />
              {t("unusedImages.selectAll")}
            </label>
            <Button variant="neutral" disabled={busy || selected.length === 0} onclick={recycleImages}>{t("unusedImages.send")}</Button>
          </div>
          <ul class="trash image-list">
            {#each images.paths as path (path)}
              {@const slash = path.lastIndexOf("/")}
              <li>
                <label title={path}>
                  <input type="checkbox" value={path} bind:group={selected} disabled={busy} />
                  {#if attachmentKind(path) === "image"}
                    <img src={noteAssetUrl(path)} alt="" loading="lazy" />
                  {:else}
                    <span class="attachment-icon"><Icon name="file" /></span>
                  {/if}
                  <span class="item">
                    <span class="name">{path.slice(slash + 1)}</span>
                    <small>{path.slice(0, slash)}</small>
                  </span>
                </label>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {:else if section === "about"}
      <div class="setting">
        <h3>{t("updates.title")}</h3>
        {#if updates}
          <p>{t("updates.version", { version: updates.version })}</p>
          <p role="status">{t(`updates.${updates.phase}`)}</p>
          {#if updates.lastSuccess !== null}
            <p>{t("updates.lastSuccess", { date: dateTime(updates.lastSuccess) })}</p>
          {/if}
          {#if updates.phase !== "disabled"}
            <div class="update-actions">
              {#if canRestart}
                <Button variant="neutral" disabled={busy} onclick={() => action(updateRestart)}>{t("updates.restart")}</Button>
              {:else}
                <Button variant="neutral" disabled={busy || updates.phase === "checking" || updates.phase === "downloading"} onclick={() => action(updateCheck)}>{t("updates.check")}</Button>
              {/if}
            </div>
          {/if}
        {:else}
          <p role="status">{t("updates.loading")}</p>
        {/if}
      </div>
    {:else}
      <ActivationShortcut />
      <ShortcutList />
    {/if}
  </section>
</section>

<style>
section { flex: 1; min-height: 0; overflow: auto; padding: var(--space-4) var(--panel-inset-right) var(--space-4) var(--panel-inset-left); }
h1 { font-size: var(--font-size-xl); margin: 0 0 var(--space-3); font-weight: 600; }
nav { display: flex; flex-wrap: wrap; gap: var(--space-1); padding-bottom: var(--space-3); border-bottom: 1px solid var(--color-line); }
nav button { font: inherit; color: var(--color-muted); background: transparent; border: 0; border-radius: var(--radius-sm); padding: var(--space-1) var(--space-2); }
nav button:hover, nav button.active { background: var(--color-surface); color: var(--color-fg); }
nav button.active { font-weight: 600; }
.settings { padding: var(--space-4) 0 0; overflow: visible; }
h3, legend { font-size: var(--font-size-md); font-weight: 600; margin: 0 0 var(--space-2); }
p { margin: 0 0 var(--space-3); color: var(--color-muted); }
p[role="alert"] { color: var(--color-danger); }
.path { overflow-wrap: anywhere; }
.setting { padding-bottom: var(--space-4); }
.update-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.spaces { list-style: none; margin: 0 0 var(--space-3); padding: 0; border-top: 1px solid var(--color-line); }
.spaces li { padding: var(--space-2) 0; border-bottom: 1px solid var(--color-line); }
.spaces p { margin: var(--space-1) 0; font-size: var(--font-size-sm); }
.space-head { display: flex; align-items: center; gap: var(--space-1); }
.space-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-2); }
.tags { display: flex; gap: var(--space-1); }
.tags span { padding: 0 var(--space-1); border-radius: var(--radius-sm); background: var(--color-selected); color: var(--color-accent); font-weight: 600; }
fieldset { border: 0; padding: 0; margin: var(--space-4) 0; }
fieldset .hint { margin: var(--space-2) 0 0; }
fieldset .font, fieldset .sizes { display: flex; flex-direction: column; gap: var(--space-1); margin: var(--space-3) 0; }
fieldset .sizes + :global(button) { margin-top: var(--space-1); }
.html-colors { margin-top: var(--space-3); }
label { display: inline-flex; align-items: center; gap: var(--space-1); margin-right: var(--space-4); }
input { accent-color: var(--color-accent); }
.trash { list-style: none; margin: 0 0 var(--space-3); padding: 0; border-top: 1px solid var(--color-line); }
.trash li { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) 0; border-bottom: 1px solid var(--color-line); }
.item { display: flex; flex: 1; flex-direction: column; min-width: 0; }
.name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-muted); font-size: var(--font-size-sm); }
.restored { margin-top: var(--space-3); overflow-wrap: anywhere; }
.image-actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-2); margin-bottom: var(--space-2); }
.image-list li { padding: 0; }
.image-list label { flex: 1; min-width: 0; gap: var(--space-2); margin: 0; padding: var(--space-2) 0; }
.image-list label:has(:checked) { background: var(--color-selected); }
.image-list :is(img, .attachment-icon) { inline-size: calc(var(--size-bar) + var(--space-4)); block-size: var(--size-bar); flex: none; border-radius: var(--radius-sm); background: var(--color-surface); }
.image-list img { object-fit: contain; }
.attachment-icon { display: grid; place-items: center; color: var(--color-muted); }
</style>
