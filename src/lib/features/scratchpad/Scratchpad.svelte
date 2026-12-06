<script lang="ts">
import type { EditorState } from "@codemirror/state";
import { onMount, tick } from "svelte";
import { on } from "svelte/events";
import { errorText, type MessageKey, t } from "../../i18n";
import {
  floatScratchpadToPanel,
  type LinkDestination,
  type OpenNote,
  onPanelHidden,
  onScratchpadChanged,
  onScratchpadFloating,
  panelClose,
  type ScratchpadFolder,
  scratchpadBringBack,
  scratchpadFloat,
  scratchpadFloating,
  scratchpadTrust,
} from "../../ipc";
import Button from "../../ui/Button.svelte";
import Icon from "../../ui/Icon.svelte";
import Menu from "../../ui/Menu.svelte";
import { type Autosave, type AutosaveState } from "../notes/autosave";
import type { EditorLink } from "../notes/editor-links";
import { type FolderGone, folderNotice } from "../notes/folder-state";
import { linkDestination, menuDestinations } from "../notes/link-actions";
import MarkdownEditor from "../notes/MarkdownEditor.svelte";
import { spaces } from "../notes/spaces-store";
import UnlockVault from "../preferences/UnlockVault.svelte";
import { panelApi, type ScratchpadApi } from "./api";
import { appendDraftEdit } from "./draft";
import { scratchpadSyncAction } from "./folder-sync";
import { createPadSession, type PadSession, switchPadAfterFlush } from "./session";

let {
  active = false,
  api = panelApi,
  floating = false,
  choose,
  exclusive,
  onfoldertrusted,
  onpromote,
  onopenpage,
}: {
  active?: boolean;
  /** The panel's commands, or the floating window's own. */
  api?: ScratchpadApi;
  /** In the floating window (decision 0023): its folder is chosen, trusted and unlocked in the panel. */
  floating?: boolean;
  choose?: () => Promise<string | undefined>;
  /** Runs a trust of the primary space as Notes runs a choice, after its work under way. */
  exclusive?: <T>(run: () => Promise<T>) => Promise<T | undefined>;
  onfoldertrusted?: () => Promise<void>;
  onpromote: (content: string, afterCreate: () => Promise<void>) => Promise<string | undefined>;
  /** Opens a web link in the panel's Browser tab, from the floating window too. */
  onopenpage?: (url: string) => Promise<void>;
} = $props();

/** The panel's tab while the Scratchpad floats in its own window: it then edits nothing. */
let floated = $state(false);
/** The tab saves its text before the window opens. */
let floatingOut = $state(false);

/** The primary space's folder, which holds the Scratchpad whichever space is active (0017). */
let folder = $state<ScratchpadFolder | null>(null);
const ready = $derived(folder?.state === "available");
const primaryName = $derived(
  $spaces.spaces.find((space) => space.id === folder?.space)?.name ?? "",
);
let opened = $state<OpenNote | null>(null);
const pads = [1, 2, 3, 4, 5];
let selectedPad = $state(1);
let contents = $state<boolean[]>(pads.map(() => false));
let raw = $state("");
let session: PadSession | null = null;
const editorStates = new Map<number, { version: string; folder: string; state: EditorState }>();
let initialState = $state.raw<EditorState>();
let selectionError = $state("");
let selectionReady = false;
let syncAfterUnlock = false;
let status = $state<AutosaveState>("saved");
let error = $state("");
let resolving = $state(false);
let promoting = $state(false);
let folderSwitching = $state(false);
let updated = $state(false);
let copied = $state(false);
let copyTimer: ReturnType<typeof setTimeout> | undefined;
let folderGone = $state<FolderGone | null>(null);

const goneText: Record<FolderGone, MessageKey> = {
  unavailable: "editor.folderUnavailable",
  missing: "editor.folderMissing",
  unrecognized: "editor.folderUnrecognized",
};
const goneCodes: Record<string, FolderGone> = {
  folderUnavailable: "unavailable",
  folderMissing: "missing",
  folderUnrecognized: "unrecognized",
};

let editorCore = $state<MarkdownEditor>();
let container = $state<HTMLElement>();
let saving: Autosave | null = null;
let generation = 0;
let revision = 0;

function dirty(): boolean {
  return saving !== null && saving.unsaved() !== null;
}

function failure(cause: unknown): string {
  const code = typeof cause === "object" && cause !== null && "code" in cause ? cause.code : null;
  const gone = Object.hasOwn(goneCodes, String(code)) ? goneCodes[String(code)] : undefined;
  if (gone) {
    folderGone = gone;
    return "";
  }
  return errorText(cause);
}

let linkMenu: Menu;
let menuLink = $state.raw<{ url: URL; destinations: LinkDestination[] }>();
/** Counts link menu requests, so a closing or a newer request drops one still asking. */
let linkMenuRequest = 0;
function closeLinkMenu() {
  linkMenuRequest++;
  if (!menuLink) return;
  menuLink = undefined;
  linkMenu?.close();
}
/** The destinations this Scratchpad has: the panel's browser only where it can reach it. */
async function destinations(url: URL) {
  const all = menuDestinations(url, await api.linkDestination());
  return onopenpage ? all : all.filter((destination) => destination === "system");
}
async function openLinkMenu(
  event: MouseEvent | KeyboardEvent,
  link: EditorLink,
  from: HTMLElement,
  at?: { x: number; y: number },
) {
  if (!("url" in link)) return;
  const { url } = link;
  event.preventDefault();
  event.stopPropagation();
  if (!at) {
    const rect = from.getBoundingClientRect();
    at =
      event instanceof MouseEvent
        ? { x: event.clientX, y: event.clientY }
        : { x: rect.left, y: rect.bottom };
  }
  const request = ++linkMenuRequest;
  let target: typeof menuLink;
  try {
    target = { url, destinations: await destinations(url) };
  } catch (e) {
    if (request === linkMenuRequest) error = errorText(e);
    return;
  }
  if (request !== linkMenuRequest) return;
  menuLink = target;
  await tick();
  if (menuLink === target && from.isConnected) linkMenu.show({ at, from });
}
function openIn(destination: LinkDestination, url: URL) {
  const opening =
    destination === "builtIn" && onopenpage ? onopenpage(url.href) : api.openExternal(url.href);
  void opening.catch((e) => {
    error = errorText(e);
  });
}
/** A link the editor opened with Ctrl, Shift or a middle click. */
function openLink(link: EditorLink, choice: "preferred" | "other") {
  if (!("url" in link)) return;
  const { url } = link;
  void api
    .linkDestination()
    .then((preferred) => openIn(linkDestination(url, choice, preferred), url))
    .catch((e) => {
      error = errorText(e);
    });
}

function clearState() {
  saving?.stop();
  saving = null;
  opened = null;
  raw = "";
  session = null;
  initialState = undefined;
  selectionError = "";
  status = "saved";
  error = "";
  updated = false;
  folderGone = null;
  copied = false;
  clearTimeout(copyTimer);
  closeLinkMenu();
}

/** Each autosave binds its pad, folder and evolving disk version for its whole lifetime. */
function setupAutosave(baseVersion: string, from: string) {
  saving?.stop();
  status = "saved";
  error = "";
  session = createPadSession(selectedPad, from, baseVersion, api.save, (next, cause) => {
    revision++;
    status = next;
    if (next === "saved") folderGone = null;
    error = cause ? failure(cause) : "";
  });
  saving = session.saving;
}

/** The latest load while it is under way: the editor takes no edits until it completed; older ones
 * that never answer do not hold it. */
let loading = $state(0);
function locked() {
  return busy() || folderSwitching || floatingOut;
}
/** What defers a sync. A folder switch does not: its reload is the sync that brings the new text in. */
function busy() {
  return promoting || resolving || loading !== 0;
}

async function refreshContents() {
  const current = generation;
  try {
    const result = await api.contents();
    if (current === generation && result.folder === folder?.path) contents = result.contents;
  } catch {
    // Indicators are best-effort; they must never block opening or saving the current draft.
  }
}

async function switchPad(pad: number) {
  if (
    pad === selectedPad ||
    locked() ||
    !opened ||
    folderGone ||
    status === "conflict" ||
    status === "error"
  )
    return;
  const current = ++generation;
  loading = current;
  closeLinkMenu();
  try {
    // The old autosave keeps its pad and base until all pending writes finish. A failure leaves
    // the old editor (including its undo history) in place, with the existing save notice.
    const note = await switchPadAfterFlush(session, pad, api.open, () => current === generation);
    if (!note) return;
    const state = editorCore?.getView()?.state;
    if (state && session)
      editorStates.set(session.pad, {
        state,
        version: session.version,
        folder: session.folder,
      });
    if (note.folder !== folder?.path) editorStates.clear();
    const remembered = editorStates.get(pad);
    contents[selectedPad - 1] = Boolean(raw.trim());
    clearState();
    selectedPad = pad;
    opened = note;
    raw = note.text;
    setupAutosave(note.version, note.folder);
    initialState =
      remembered?.version === note.version && remembered.folder === note.folder
        ? remembered.state
        : undefined;
    try {
      await api.select(pad);
    } catch (e) {
      selectionError = errorText(e);
    }
    if (note.folder !== folder?.path) scheduleReload();
    else void refreshContents();
  } catch (e) {
    if (current === generation) error = failure(e);
  } finally {
    if (loading === current) loading = 0;
    reloadAfterUnlock();
    await tick();
    if (active && current === generation) editorCore?.focus();
  }
}

function stepPad(direction: number) {
  void switchPad(((selectedPad - 1 + direction + pads.length) % pads.length) + 1);
}
/**
 * Shows the Scratchpad of `value`. Unsaved text is never cleared: it is saved first, to the folder it
 * was read from, and if that fails it stays, with its notice, and nothing is replaced.
 */
async function loadFolder(value: ScratchpadFolder | null) {
  const current = ++generation;
  loading = current;
  try {
    const pending = saving && saving.unsaved() !== null ? saving : null;
    if (pending && (await pending.flush()) !== "saved") return;
    if (current !== generation) return;
    folder = value;
    editorStates.clear();
    clearState();
    contents = pads.map(() => false);
    if (value?.state !== "available" || floated) return;
    const note = await api.open(selectedPad);
    if (current !== generation) return;
    opened = note;
    raw = note.text;
    setupAutosave(note.version, note.folder);
    // The primary changed between the two reads: read the folder again, so both agree.
    if (note.folder !== value.path) scheduleReload();
    else void refreshContents();
  } catch (e) {
    if (current === generation) error = failure(e);
  } finally {
    if (loading === current) loading = 0;
    reloadAfterUnlock();
  }
}

function reloadAfterUnlock() {
  if (!locked() && syncAfterUnlock) {
    syncAfterUnlock = false;
    scheduleReload();
  }
}

let reloading: Promise<void> | null = null;
let again = false;

function scheduleReload() {
  if (reloading) {
    again = true;
    return;
  }
  reloading = (async () => {
    do {
      again = false;
      try {
        await syncWithDisk();
      } catch (e) {
        if (opened) error = failure(e);
        else error = errorText(e);
      }
    } while (again);
    reloading = null;
  })();
}

async function syncWithDisk() {
  // The window edits: the tab only follows its folder's state, to unlock or trust it.
  if (floated) {
    const value = await api.folder();
    if (floated) folder = value;
    return;
  }
  if (!selectionReady || busy()) {
    syncAfterUnlock = true;
    return;
  }
  const current = generation;
  const editRevision = revision;
  const stale = () => {
    if (current !== generation) again = true;
    return current !== generation;
  };
  const value = await api.folder();
  if (busy()) {
    syncAfterUnlock = true;
    return;
  }
  if (stale()) return;
  switch (scratchpadSyncAction(folder, folderGone, value, opened !== null, dirty())) {
    case "switch":
      await loadFolder(value);
      return;
    case "keep":
      generation++;
      folder = value;
      folderGone = value && value.state !== "available" ? value.state : "unavailable";
      error = "";
      revision++;
      closeLinkMenu();
      return;
    case "close":
    case "open":
      await loadFolder(value);
      return;
    case "resume":
      folder = value;
      folderGone = null;
      saving?.retry();
      break;
    case "reload":
      // Same folder; whether its space is the active one may have changed.
      folder = value;
      break;
  }
  if (!opened) {
    await loadFolder(value);
    return;
  }
  void refreshContents();
  if (locked()) {
    syncAfterUnlock = true;
    return;
  }
  if (stale() || dirty() || status !== "saved") return;
  const note = await api.open(selectedPad);
  if (locked()) {
    syncAfterUnlock = true;
    return;
  }
  if (
    stale() ||
    editRevision !== revision ||
    dirty() ||
    resolving ||
    promoting ||
    status !== "saved"
  )
    return;
  // Another folder with the same text, as after a primary change back and forth, rebinds the saves.
  if (note.version !== session?.version || note.folder !== session?.folder) {
    const changed = note.text !== raw;
    revision++;
    setupAutosave(note.version, note.folder);
    editorCore?.reloadText(note.text);
    raw = note.text;
    updated = changed;
  }
}

async function resolve(keep: boolean) {
  if (resolving || promoting || !opened) return;
  resolving = true;
  try {
    const disk = await api.open(selectedPad);
    if (keep) {
      saving?.stop();
      setupAutosave(disk.version, disk.folder);
      saving?.edit(raw);
      await saving?.flush();
    } else {
      revision++;
      setupAutosave(disk.version, disk.folder);
      editorCore?.reloadText(disk.text);
      raw = disk.text;
      updated = false;
    }
  } catch (e) {
    error = failure(e);
  } finally {
    resolving = false;
    reloadAfterUnlock();
  }
}

async function discardChanges() {
  if (resolving || promoting) return;
  saving?.stop();
  // Discarded: the load that follows has nothing to save first.
  saving = null;
  if (folder?.state === "available") {
    await loadFolder(folder);
  } else {
    await loadFolder(await api.folder().catch(() => folder));
  }
}

async function trustFolder() {
  try {
    error = "";
    const space = folder?.space ?? "";
    const current = generation;
    if (!exclusive || !onfoldertrusted) return;
    const next = await exclusive(() => scratchpadTrust(space));
    if (next === undefined) {
      error = t("notes.exitBusy");
      return;
    }
    if (floated) {
      folder = next;
      await onfoldertrusted();
      return;
    }
    // The primary changed meanwhile: what this answer names is no longer what is shown.
    if (current !== generation) {
      scheduleReload();
      await onfoldertrusted();
      return;
    }
    if (opened && dirty()) {
      folder = next;
      folderGone = null;
      saving?.retry();
    } else if (opened && next && folder?.path === next.path && next.state === "available") {
      folder = next;
      folderGone = null;
      scheduleReload();
    } else {
      await loadFolder(next);
    }
    await onfoldertrusted();
  } catch (e) {
    error = errorText(e);
  }
}

async function chooseFolder() {
  if (choose) error = (await choose()) ?? "";
}

function toPanel() {
  void floatScratchpadToPanel().catch((e) => {
    error = errorText(e);
  });
}

/** The tab hands its pads to a window of their own, once its text is saved. */
async function floatOut() {
  if (floating || floated || locked()) return;
  floatingOut = true;
  editorCore?.setReadOnly(true);
  error = "";
  try {
    if (opened && (await flush()) !== "saved") return;
    await scratchpadFloat();
    setFloated(true);
  } catch (e) {
    error = errorText(e);
  } finally {
    floatingOut = false;
    editorCore?.setReadOnly(locked());
  }
}

/** The Scratchpad floats now, or came back to the tab, which then reads its pad again. */
function setFloated(next: boolean) {
  if (next === floated) return;
  floated = next;
  generation++;
  if (next) {
    // Only the window saves now.
    saving?.stop();
    saving = null;
    editorStates.clear();
    clearState();
    scheduleReload();
    return;
  }
  // The window may have chosen another pad.
  void api
    .selected()
    .then((pad) => {
      if (!floated) selectedPad = pad;
    })
    .catch(() => {})
    .finally(scheduleReload);
}

function act(run: () => Promise<void>) {
  error = "";
  void run().catch((e) => {
    error = errorText(e);
  });
}

async function copyAll() {
  if (!raw) return;
  try {
    error = "";
    await api.copy(raw);
    copied = true;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied = false;
    }, 1500);
  } catch (e) {
    error = errorText(e);
  }
}

function clearDraft() {
  if (!opened || locked()) return;
  editorCore?.clear();
}

async function promote() {
  if (!opened || !raw.trim() || locked() || folderGone) return;
  const content = raw;
  promoting = true;
  editorCore?.setReadOnly(true);
  error = "";
  try {
    const problem = await onpromote(content, async () => {
      if (raw === content && editorCore?.clear({ refocus: false, allowReadOnly: true })) {
        await saving?.flush();
      }
    });
    if (problem) error = problem;
  } catch (e) {
    error = failure(e);
  } finally {
    promoting = false;
    editorCore?.setReadOnly(locked());
    reloadAfterUnlock();
  }
}

const saveText = $derived(
  status === "saved"
    ? t("editor.saved")
    : status === "saving" || status === "pending"
      ? t("editor.saving")
      : "",
);

$effect(() => {
  if (opened) editorCore?.setReadOnly(locked());
});

$effect(() => {
  if (active && opened) {
    requestAnimationFrame(() => editorCore?.measure());
  }
});

export function measure() {
  if (opened) editorCore?.measure();
}

export function focus() {
  void tick().then(() => {
    if (opened) {
      editorCore?.measure();
      editorCore?.focus();
    } else {
      container?.querySelector<HTMLElement>("button")?.focus({ preventScroll: true });
    }
  });
}

export function containsFocus(): boolean {
  const current = document.activeElement;
  return Boolean(editorCore?.hasFocus() || (current && container?.contains(current)));
}

export async function flush(): Promise<AutosaveState> {
  if (!opened || !saving) return "saved";
  return saving.flush();
}

/** The Scratchpad floats in its own window: text sent to it goes there. */
export function isFloated(): boolean {
  return floated;
}

export async function prepareExit(): Promise<boolean> {
  if (promoting || resolving || folderSwitching) {
    error = t("scratchpad.exitBusy");
    return false;
  }
  if (!opened) return true;
  return (await flush()) === "saved";
}

export async function prepareFolderSwitch(): Promise<boolean> {
  if (promoting || resolving || folderSwitching) {
    error = t("scratchpad.exitBusy");
    return false;
  }
  folderSwitching = true;
  editorCore?.setReadOnly(true);
  if (!opened) return true;
  const saved = (await flush()) === "saved";
  if (!saved) {
    finishFolderSwitch();
  }
  return saved;
}

export function finishFolderSwitch() {
  folderSwitching = false;
  editorCore?.setReadOnly(locked());
  reloadAfterUnlock();
}

export async function reloadFolder() {
  scheduleReload();
  while (reloading) await reloading;
}

export function appendText(addition: string): string | undefined {
  if (locked()) return t("scratchpad.exitBusy");
  if (folderGone) return t(goneText[folderGone]);
  if (!opened)
    return t(
      folder && folder.state !== "available"
        ? folderNotice(folder.state)
        : !folder
          ? "error.noFolder"
          : "scratchpad.exitBusy",
    );
  const edit = appendDraftEdit(raw, addition);
  if (!edit) return undefined;
  return editorCore?.appendText(edit) ? undefined : t("scratchpad.exitBusy");
}

export async function handleEscape() {
  // The floating window stays: Esc only saves.
  if (floating) {
    await flush();
    return;
  }
  if (!opened || (await flush()) === "saved") {
    await panelClose();
  }
}

onMount(() => {
  // The floating window hears of changes through its channel instead (`reloadFolder`).
  const scratchChanged = floating ? null : onScratchpadChanged(scheduleReload);
  const floats = floating ? null : onScratchpadFloating(setFloated);
  const hidden = floating
    ? null
    : onPanelHidden(() => {
        closeLinkMenu();
        copied = false;
        clearTimeout(copyTimer);
        if (opened) void flush();
      });
  // Only if no later read replaced what is shown meanwhile, as after a primary change.
  const first = generation;
  void Promise.all([api.folder(), api.selected(), floating ? false : scratchpadFloating()])
    .then(([value, pad, floats]) => {
      selectedPad = pad;
      floated = floated || floats;
      selectionReady = true;
      if (first === generation) return loadFolder(value);
      scheduleReload();
    })
    .catch((e) => {
      selectionReady = true;
      error = errorText(e);
      reloadAfterUnlock();
    });
  return () => {
    clearTimeout(copyTimer);
    saving?.stop();
    void scratchChanged?.then((stop) => stop());
    void floats?.then((stop) => stop());
    void hidden?.then((stop) => stop());
  };
});
</script>

<svelte:window
  onkeydowncapture={(event) => {
    if (active && event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey &&
      !event.isComposing && (event.key === "PageUp" || event.key === "PageDown") &&
      !document.querySelector("dialog[open], [popover]:popover-open")) {
      event.preventDefault();
      event.stopPropagation();
      stepPad(event.key === "PageUp" ? -1 : 1);
    }
  }}
  onkeydown={(event) => {
    if (
      active &&
      !event.defaultPrevented &&
      !event.isComposing &&
      event.key === "Escape" &&
      !document.querySelector("dialog[open], [popover]:popover-open")
    ) {
      event.preventDefault();
      void handleEscape();
    }
  }}
/>

<Menu bind:this={linkMenu} label={t("link.menu")} ontoggle={(open) => { if (!open) menuLink = undefined; }}>
  {#if menuLink}
    {@const target = menuLink}
    {#each target.destinations as destination (destination)}
      <button role="menuitem" tabindex="-1" onclick={() => openIn(destination, target.url)}>{t(destination === "system" ? "link.openBrowser" : floating ? "link.openPanel" : "link.openHere")}</button>
    {/each}
    <button role="menuitem" tabindex="-1" onclick={() => void api.copy(target.url.href).catch((e) => { error = errorText(e); })}>{t("link.copy")}</button>
  {/if}
</Menu>

<section bind:this={container} class="scratchpad" class:floating hidden={!active} aria-label={t("scratchpad.label")}>
  {#if floated}
    <div class="empty">
      <p>{t("scratchpad.floating")}</p>
      <div class="actions">
        <Button onclick={() => act(scratchpadFloat)}>{t("scratchpad.show")}</Button>
        <Button variant="neutral" onclick={() => act(scratchpadBringBack)}>{t("scratchpad.bringBack")}</Button>
      </div>
      {#if folder && folder.state !== "available"}
        <p>{t(folderNotice(folder.state))}</p>
        <UnlockVault space={folder.space} />
        {#if folder.state === "unrecognized"}<Button variant="neutral" onclick={trustFolder}>{t("notes.trust")}</Button>{/if}
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  {:else if opened}
    <div class="tools">
      <button type="button" class="action" class:copied disabled={raw.length === 0} onclick={copyAll}>
        <Icon name={copied ? "check" : "copy"} />
        <span>{t(copied ? "scratchpad.copied" : "scratchpad.copyAll")}</span>
      </button>
      <button type="button" class="action" disabled={raw.length === 0 || locked()} onclick={clearDraft}>
        <Icon name="eraser" />
        <span>{t("scratchpad.clear")}</span>
      </button>
      <button type="button" class="action" disabled={!raw.trim() || locked() || folderGone !== null} onclick={promote}>
        <Icon name="filePlus" />
        <span>{t("scratchpad.promote")}</span>
      </button>
      {#if !floating}
        <button type="button" class="action" disabled={locked() || folderGone !== null || status === "conflict" || status === "error"} onclick={floatOut}>
          <Icon name="pictureInPicture" />
          <span>{t("scratchpad.float")}</span>
        </button>
      {/if}
      {#if saveText && status !== "conflict" && status !== "error" && !folderGone}
        <small class="status" role="status">{saveText}</small>
      {/if}
    </div>
    <div class="editor-shell">
      {#if updated}
        <div class="notice" role="status">
          {t("editor.updated")}
          <button class="discard" onclick={() => editorCore?.undo()}>{t("editor.undo")}</button>
        </div>
      {/if}
      {#if status === "conflict"}
        <div class="notice" role="status">
          <p>{t("scratchpad.conflict")}</p>
          <div class="actions" hidden={folderGone !== null}>
            <Button onclick={() => resolve(true)} disabled={resolving}>{t("editor.keep")}</Button>
            <button class="discard" onclick={() => resolve(false)} disabled={resolving}>{t("editor.discard")}</button>
          </div>
        </div>
      {/if}
      {#if folderGone}
        <div class="notice" role="status">
          <p>{t(goneText[folderGone])}</p>
          <div class="actions">
            {#if floating}
              <Button onclick={toPanel}>{t("postIt.openInPanel")}</Button>
            {:else}
              <UnlockVault space={folder?.space} />
              {#if folderGone === "unrecognized"}<Button onclick={trustFolder}>{t("notes.trust")}</Button>{/if}
            {/if}
            <button class="discard" onclick={discardChanges}>{t("editor.discard")}</button>
          </div>
        </div>
      {/if}
      {#if error}
        <div class="notice">
          <p class="error" role="alert">{error}</p>
          {#if status !== "conflict"}
            <div class="actions">
              <button class="discard" onclick={discardChanges}>{t("editor.discard")}</button>
            </div>
          {/if}
        </div>
      {/if}
      {#key opened}
      <MarkdownEditor
        bind:this={editorCore}
        initialText={opened.text}
        {initialState}
        label={t("scratchpad.pad", { number: selectedPad })}
        placeholder={t("scratchpad.placeholder")}
        path={null}
        frontmatter={false}
        leaveOnCtrlE={false}
        fill
        autofocus={false}
        onleave={() => void handleEscape()}
        onblur={() => queueMicrotask(() => void saving?.flush())}
        onchange={(next) => {
          raw = next;
          updated = false;
          revision++;
          saving?.edit(raw);
        }}
        onlink={openLink}
        onlinkmenu={openLinkMenu}
        onspellerror={(e) => {
          error = errorText(e);
        }}
      />
      {/key}
    </div>
    {#if selectionError}<p class="error" role="alert">{selectionError}</p>{/if}
    <div class="pads" role="group" aria-label={t("scratchpad.label")}
      {@attach (element) => on(element, "wheel", (event) => {
        if (event.deltaY === 0) return;
        event.preventDefault();
        stepPad(event.deltaY > 0 ? 1 : -1);
      }, { passive: false })}>
      {#each pads as pad}
        <button type="button" class="pad" class:current={pad === selectedPad}
          class:filled={pad === selectedPad ? Boolean(raw.trim()) : contents[pad - 1]}
          aria-label={t("scratchpad.pad", { number: pad })}
          title={status === "conflict" || status === "error" ? t("scratchpad.switchBlocked") : t("scratchpad.pad", { number: pad })}
          aria-current={pad === selectedPad ? "true" : undefined}
          disabled={locked() || folderGone !== null || status === "conflict" || status === "error"}
          onclick={() => void switchPad(pad)}><span></span>{#if pad === selectedPad}<i class="tail" aria-hidden="true"><i></i></i>{/if}</button>
      {/each}
    </div>
  {:else if ready}
    {#if error}<p class="error standalone" role="alert">{error}</p>{/if}
  {:else}
    <div class="empty">
      <p>{folder && folder.state !== "available" ? t(folderNotice(folder.state)) : t("notes.chooseHint")}</p>
      {#if folder}<p class="path">{folder.path}</p>{/if}
      {#if folder && !folder.active}<p>{t("spaces.scratchpadPrimary", { name: primaryName })}</p>{/if}
      {#if floating}
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <Button variant="neutral" onclick={toPanel}>{t("postIt.openInPanel")}</Button>
      {:else}
        {#if folder}<UnlockVault space={folder.space} />{/if}
        {#if folder?.state === "unrecognized"}<Button variant="neutral" onclick={trustFolder}>{t("notes.trust")}</Button>{/if}
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <!-- Choosing changes the active space's folder: only when that is where the Scratchpad is. -->
        {#if !folder || folder.active}<Button variant="neutral" onclick={chooseFolder}>{t("notes.choose")}</Button>{/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  section[hidden] {
    display: none;
  }

  .scratchpad {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .tools {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    min-height: var(--size-bar);
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
    background: var(--color-bg);
  }

  .action {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--size-control);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--font-size-sm);
    white-space: nowrap;
    transition:
      background-color var(--duration),
      color var(--duration);
  }

  .action:hover:not(:disabled) {
    background: var(--color-surface);
    color: var(--color-fg);
  }

  .action.copied {
    color: var(--color-accent);
  }

  .action:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .status {
    margin-left: auto;
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    white-space: nowrap;
  }

  .notice {
    flex: none;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-line);
    font-size: var(--font-size-sm);
  }

  .notice p {
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  .discard {
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-fg);
    font: inherit;
    padding: 0 var(--space-2);
    min-height: var(--size-control);
  }

  .error {
    color: var(--color-danger);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }

  .error.standalone {
    margin: 0;
    padding: var(--space-4) var(--panel-inset-right) var(--space-4) var(--panel-inset-left);
  }

  .editor-shell {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    margin: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    --editor-pad-top: var(--space-3);
    --editor-pad-right: var(--space-3);
    --editor-pad-bottom: var(--space-3);
    --editor-pad-left: var(--space-3);
  }

  /* The floating window's own text size (Ctrl+wheel). */
  .floating .editor-shell {
    zoom: var(--text-zoom, 1);
  }

  .pads {
    display: flex;
    flex: none;
    justify-content: center;
    padding: var(--space-1) var(--panel-inset-right) var(--space-1) var(--panel-inset-left);
  }

  /* Narrow buttons keep the dots close; the full height stays easy to click. */
  .pad {
    position: relative;
    display: grid;
    place-items: center;
    width: var(--space-4);
    height: var(--size-control);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-muted);
  }

  .pad:hover:not(:disabled) {
    color: var(--color-fg);
  }

  .pad span {
    box-sizing: border-box;
    width: var(--space-2);
    height: var(--space-2);
    border: 1px solid currentColor;
    border-radius: var(--radius-full);
  }

  .pad.filled span {
    background: currentColor;
  }

  .pad.current {
    color: var(--color-accent);
  }

  .pad.current span {
    width: var(--space-3);
    height: var(--space-3);
  }

  /*
   * A speech bubble's tail from the editor card down toward the current dot: a square turned 45°,
   * in the card's colors, its upper half clipped away so it opens the card's bottom border.
   */
  .tail {
    position: absolute;
    z-index: 1;
    top: calc(-1 * var(--space-1) - 1px);
    left: 50%;
    width: calc(var(--space-3) * 1.5);
    height: var(--space-3);
    overflow: hidden;
    transform: translateX(-50%);
    pointer-events: none;
  }

  .tail i {
    position: absolute;
    top: 0;
    left: 50%;
    box-sizing: border-box;
    width: var(--space-3);
    height: var(--space-3);
    border-right: 1px solid var(--color-line);
    border-bottom: 1px solid var(--color-line);
    background: var(--color-surface);
    transform: translate(-50%, -50%) rotate(45deg);
  }

  .empty {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    align-items: flex-start;
    padding: var(--space-4) var(--panel-inset-right) var(--space-4) var(--panel-inset-left);
  }

  .empty p {
    margin: 0;
    padding: 0;
  }

  .path {
    color: var(--color-muted);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }

  @media (prefers-reduced-motion: reduce) {
    .action {
      transition: none;
    }
  }
</style>
