<script lang="ts">
import { onMount, tick } from "svelte";
import Clipboard from "./lib/features/clipboard/Clipboard.svelte";
import { fromEditor, type ZoomKey, zoomKey } from "./lib/features/floating/text-scale";
import Notes from "./lib/features/notes/Notes.svelte";
import ShortcutSheet from "./lib/features/notes/ShortcutSheet.svelte";
import {
  activation,
  dismissActivationNotice,
  loadActivation,
  watchActivation,
} from "./lib/features/preferences/activation.svelte";
import Preferences from "./lib/features/preferences/Preferences.svelte";
import { loadTabWheelMode, tabWheelMode } from "./lib/features/preferences/tab-wheel-store";
import Scratchpad from "./lib/features/scratchpad/Scratchpad.svelte";
import EdgeTab from "./lib/features/tab/EdgeTab.svelte";
import Tasks from "./lib/features/tasks/Tasks.svelte";
import { stepTextSize } from "./lib/fonts";
import { errorText, t } from "./lib/i18n";
import {
  appNoteText,
  appSetNoteText,
  exitReady,
  floatingEditCurrent,
  floatingFinishEdits,
  floatingReleaseEdits,
  onExitCancelled,
  onExitRequested,
  onPanelFocus,
  onPanelHidden,
  onPanelNote,
  onPanelOpenPage,
  onPanelPinned,
  onPanelSearch,
  onPanelTabShape,
  onScratchpadPromote,
  onScratchpadToPanel,
  onSelectTab,
  onToggleMode,
  onWebState,
  onWebVisible,
  type PageArticle,
  type PageState,
  type PanelFocus,
  panelActivate,
  panelClose,
  panelResize,
  panelSetPinned,
  panelTabShape,
  type ScratchpadPromoted,
  scratchpadFinishFloat,
  scratchpadPromoted,
  scratchpadSendFloat,
  type TabShape,
  type TabSize,
  webHistory,
  webReader,
  webSetVisible,
} from "./lib/ipc";
import {
  createWheelStepper,
  isTabDrag,
  type PanelTab,
  panelTabs,
  shortcutTab,
  stepTab,
  tabOverflow,
  wheelTabDelta,
} from "./lib/panel-tabs";
import IconButton from "./lib/ui/IconButton.svelte";
import Notice from "./lib/ui/Notice.svelte";

// Reactive, so the Tasks tab follows its sources once Notes mounts.
let notes: Notes = $state(undefined as unknown as Notes);
let scratchpad: Scratchpad;
let clipboard: Clipboard;
let tasks: Tasks;
let shortcutSheet: ShortcutSheet;
let headerBar: HTMLElement;
let tabBar: HTMLElement;
let tabScrollWidth = $state(0);
let tabClientWidth = $state(0);
let tabScrollLeft = $state(0);
const overflow = $derived(tabOverflow(tabScrollLeft, tabScrollWidth, tabClientWidth));
let tabDrag: { id: number; x: number; left: number; moved: boolean } | null = null;
let suppressTabClick = false;

function measureTabs() {
  tabScrollWidth = tabBar.scrollWidth;
  tabClientWidth = tabBar.clientWidth;
  tabScrollLeft = tabBar.scrollLeft;
}

function revealTab() {
  tabBar
    .querySelector<HTMLElement>("button.active")
    ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  measureTabs();
}

$effect(() => {
  activeTab;
  preferences;
  // Includes changes from the native page and failed exit, as well as switchTab.
  void tick().then(revealTab);
});

function tabPointerDown(event: PointerEvent) {
  if (event.button !== 0 || !event.isPrimary) return;
  suppressTabClick = false;
  tabDrag = { id: event.pointerId, x: event.clientX, left: tabBar.scrollLeft, moved: false };
  // Capture on the original button so releasing a plain click still activates that button.
  (event.target as HTMLElement).setPointerCapture(event.pointerId);
}

function tabPointerMove(event: PointerEvent) {
  if (!tabDrag || tabDrag.id !== event.pointerId) return;
  tabDrag.moved ||= isTabDrag(tabDrag.x, event.clientX);
  if (!tabDrag.moved) return;
  event.preventDefault();
  tabBar.scrollLeft = tabDrag.left + tabDrag.x - event.clientX;
}

function tabPointerEnd(event: PointerEvent) {
  if (!tabDrag || tabDrag.id !== event.pointerId) return;
  suppressTabClick = event.type === "pointerup" && tabDrag.moved;
  tabDrag = null;
}

function tabClick(event: MouseEvent) {
  if (suppressTabClick && event.detail > 0) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }
  suppressTabClick = false;
}

function scrollTabs(direction: -1 | 1) {
  tabBar.scrollBy({ left: (direction * tabBar.clientWidth) / 2 });
}
/** The edge tab, drawn beside the panel once Rust gives its shape. */
let tab = $state<TabShape | null>(null);
/** The panel's own width, without the strip beside it where the tab shows. */
let width = $state(0);
let pinned = $state(false);
let activeTab = $state<PanelTab>("notes");
let previousTab: PanelTab = "notes";
let preferences = $state(false);
let page = $state<PageState | null>(null);
/** The reader view's article: the page window stays hidden while it is shown. */
let article = $state<PageArticle | null>(null);
/**
 * Changes when the reader view ends, the page is shown or hidden, or its URL changes, so an article
 * still being read is dropped. Rust drops it after a navigation to another document or a reload.
 */
let readerTurn = 0;
function closeReader() {
  article = null;
  readerTurn++;
}
let extracting = $state(false);
let exiting = false;
let error = $state("");
/**
 * Ctrl+= / Ctrl+− / Ctrl+0 step note text's size in Preferences, which the floating windows' own
 * sizes multiply. One at a time, each from the size kept.
 */
let sizing = Promise.resolve();
function sizeText(zoom: ZoomKey) {
  sizing = sizing.then(() =>
    action(
      appNoteText().then((text) => {
        const size = zoom === "reset" ? "default" : stepTextSize(text.size, zoom === "in");
        return size === text.size ? text : appSetNoteText({ ...text, size });
      }),
    ),
  );
}
async function action(work: Promise<unknown>) {
  try {
    error = "";
    await work;
  } catch (e) {
    error = errorText(e);
  }
}
/** Rust reports it: polling also sees the page window, which DOM focus events cannot. */
let focus = $state<PanelFocus>({ focused: false, side: "right" });

$effect(() => {
  if (preferences || activeTab === "browser") shortcutSheet?.close();
});

let switching = false;
let targetTab: PanelTab | null = null;
let pendingSwitch: { next: PanelTab; shouldFocus: boolean } | null = null;
function currentTab() {
  return pendingSwitch?.next ?? targetTab ?? activeTab;
}

function stepCurrentTab(step: 1 | -1, shouldFocus: boolean) {
  void action(switchTab(stepTab(currentTab(), step), { shouldFocus }));
}

const wheelStepper = createWheelStepper();
function headerWheel(event: WheelEvent) {
  if (
    activation.recording ||
    exiting ||
    document.querySelector("dialog[open], [popover]:popover-open")
  )
    return;
  const delta = wheelTabDelta($tabWheelMode ?? "modifier", event);
  if (!delta) return;
  event.preventDefault();
  const next = wheelStepper.step(currentTab(), delta, event.timeStamp);
  if (next) void action(switchTab(next, { shouldFocus: focus.focused }));
}

onMount(() => {
  let disposeDev: (() => void) | undefined;
  let disposed = false;
  if (import.meta.env.DEV) {
    void import("./lib/features/tweak-panel/install").then(({ install }) => {
      const target = document.querySelector("main");
      if (disposed || !target) return;
      disposeDev = install(target);
    });
  }
  const clipboardFailed = () => {
    error = t("error.clipboard");
  };
  window.addEventListener("clipboard-failed", clipboardFailed);
  // Not passive: prevented wheel over the top bar must never scroll inner content.
  headerBar.addEventListener("wheel", headerWheel, { passive: false });
  const tabObserver = new ResizeObserver(revealTab);
  tabObserver.observe(tabBar);
  for (const button of tabBar.children) tabObserver.observe(button);
  // The tab is drawn at the size Rust shaped the window to, never ahead of it. Listening starts
  // before the query, and a size reported meanwhile wins over the query's older answer.
  let reported: TabSize | undefined;
  const reshaped = onPanelTabShape((size) => {
    reported = size;
    if (tab) tab = { ...tab, ...size };
  });
  void reshaped
    .catch(() => {})
    .then(() => panelTabShape())
    .then((shape) => {
      tab = { ...shape, ...reported };
    })
    .catch(() => {});
  const activationChanged = watchActivation();
  void action(loadActivation());
  void loadTabWheelMode().catch(() => {});
  const cancelled = onExitCancelled(() => {
    void floatingReleaseEdits(true).catch(() => {});
    exiting = false;
    document.body.inert = false;
  });
  const exit = onExitRequested((id) => {
    if (exiting) return;
    exiting = true;
    document.body.inert = true;
    void (async () => {
      let saved = false;
      try {
        const notesSaved = await notes.prepareExit();
        const scratchpadSaved = notesSaved ? await scratchpad.prepareExit() : false;
        if (notesSaved && !scratchpadSaved) {
          closeReader();
          await webSetVisible(false);
          activeTab = "scratchpad";
          preferences = false;
        }
        // Post-its editing save last, and no edit begins in them afterwards; one that cannot
        // keeps the app open. A failed exit lets edits begin again (`exit_ready`).
        const floatingSaved = notesSaved && scratchpadSaved && (await floatingFinishEdits(true));
        if (notesSaved && scratchpadSaved && !floatingSaved) error = t("floating.unsaved");
        saved = floatingSaved;
        await exitReady(id, saved);
      } catch (e) {
        saved = false;
        error = errorText(e);
        await exitReady(id, false).catch(() => {});
      } finally {
        if (!saved) {
          exiting = false;
          document.body.inert = false;
        }
      }
    })();
  });
  const stop = onPanelFocus((value) => {
    focus = value;
  });
  const promoteFloat = onScratchpadPromote((request, content) => {
    void promoteFromFloat(request, content);
  });
  // The floating Scratchpad's folder is unlocked or trusted here.
  const toScratchpad = onScratchpadToPanel(() => {
    void action(
      (async () => {
        await panelActivate();
        await switchTab("scratchpad", { shouldFocus: true });
      })(),
    );
  });
  // A post-it's or the floating Scratchpad's web link, to show in Browser: the page's arrival
  // switches the tab (`onWebVisible`).
  const openPage = onPanelOpenPage((url) => {
    void action(
      (async () => {
        await panelActivate();
        await notes.openUrl(url);
      })(),
    );
  });
  const unpinned = onPanelPinned((value) => {
    pinned = value;
  });
  const state = onWebState((value) => {
    // A route change keeps the document, which Rust's check misses.
    if (value?.url !== page?.url) readerTurn++;
    page = value;
    // The page window is gone.
    if (!value) closeReader();
  });
  const visible = onWebVisible((value) => {
    // Entering the reader view hides the page but stays in Browser.
    if (!value && article) return;
    // A page opened from the bar or a link replaces the reader view.
    closeReader();
    if (value) {
      activeTab = "browser";
      preferences = false;
    } else if (activeTab === "browser") {
      activeTab = "notes";
    }
  });
  const toggle = onToggleMode((step) => stepCurrentTab(step, true));
  const select = onSelectTab((index) => {
    const next = panelTabs[index];
    if (next && !document.querySelector("dialog[open]"))
      void action(switchTab(next, { shouldFocus: true }));
  });
  // A post-it asked to act on its note, as its card menu does, or to edit it; the panel already
  // took focus unless the action needs none. One from a folder no longer chosen leaves the panel
  // as it is.
  const noteAction = onPanelNote((request) => {
    void action(
      floatingEditCurrent(request.epoch).then(async (current) => {
        if (!current) return;
        if (request.summoned && (activeTab !== "notes" || preferences || article))
          await switchTab("notes", { shouldFocus: true });
        await tick();
        await notes.noteAction(request);
      }),
    );
  });
  const hidden = onPanelHidden(() => {
    shortcutSheet?.close();
    wheelStepper.reset();
  });
  const search = onPanelSearch((toggle) => {
    shortcutSheet?.close();
    if (preferences) {
      void action(
        switchTab("notes", { shouldFocus: true })
          .then(() => tick())
          .then(() => notes.focusSearch()),
      );
      return;
    }
    if (activeTab === "scratchpad") {
      if (toggle && scratchpad.containsFocus()) void action(scratchpad.handleEscape());
      else scratchpad.focus();
    } else if (activeTab === "clipboard") {
      if (toggle && clipboard.searchFocused()) void action(panelClose());
      else clipboard.focusSearch();
    } else if (activeTab === "tasks") {
      if (toggle && tasks.searchFocused()) void action(panelClose());
      else tasks.focusSearch();
    }
  });
  const shortcut = (event: KeyboardEvent) => {
    if (activation.recording) return;
    const directTab = shortcutTab(event);
    if (directTab && !document.querySelector("dialog[open]")) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!event.repeat) void action(switchTab(directTab, { shouldFocus: true }));
      return;
    }
    if (
      !event.isComposing &&
      event.ctrlKey &&
      !event.shiftKey &&
      !event.altKey &&
      !event.metaKey &&
      !event.repeat &&
      event.key === ","
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      void action(togglePreferences());
      return;
    }
    const zoom = zoomKey(event, fromEditor(event));
    if (zoom) {
      event.preventDefault();
      event.stopImmediatePropagation();
      sizeText(zoom);
      return;
    }
    if (
      !event.isComposing &&
      event.ctrlKey &&
      event.shiftKey &&
      !event.altKey &&
      !event.metaKey &&
      event.key.toLowerCase() === "d"
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!event.repeat) togglePin();
      return;
    }
    if (
      preferences &&
      event.key === "Escape" &&
      !event.isComposing &&
      // An open menu or dialog takes its own Esc.
      !(
        event.target instanceof Element &&
        event.target.closest("[popover]:popover-open, dialog[open]")
      )
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      void action(switchTab(previousTab, { shouldFocus: true }));
      return;
    }
    if (
      event.isComposing ||
      !event.ctrlKey ||
      event.altKey ||
      event.metaKey ||
      event.key !== "Tab" ||
      document.querySelector("dialog[open]")
    )
      return;
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat) {
      stepCurrentTab(event.shiftKey ? -1 : 1, true);
    }
  };
  window.addEventListener("keydown", shortcut, true);
  return () => {
    disposed = true;
    disposeDev?.();
    tabObserver.disconnect();
    headerBar.removeEventListener("wheel", headerWheel);
    window.removeEventListener("clipboard-failed", clipboardFailed);
    window.removeEventListener("keydown", shortcut, true);
    for (const listener of [
      stop,
      promoteFloat,
      toScratchpad,
      openPage,
      unpinned,
      state,
      visible,
      toggle,
      select,
      hidden,
      search,
      noteAction,
      exit,
      cancelled,
      activationChanged,
      reshaped,
    ])
      void listener.then((unlisten) => unlisten());
  };
});

async function switchTab(next: PanelTab, { shouldFocus = true }: { shouldFocus?: boolean } = {}) {
  if (switching) {
    pendingSwitch = { next, shouldFocus };
    return true;
  }
  switching = true;
  try {
    let current: { next: PanelTab; shouldFocus: boolean } | null = { next, shouldFocus };
    while (current) {
      pendingSwitch = null;
      const { next: target, shouldFocus: focusTarget } = current;
      targetTab = target;
      if (activeTab === "notes" && target !== "notes" && !(await notes.leaveEditor())) {
        pendingSwitch = null;
        return false;
      }
      if (activeTab === "scratchpad" && target !== "scratchpad") void scratchpad.flush();
      closeReader();
      const prev = activeTab;
      activeTab = target;
      preferences = false;
      if (target === "browser" || prev === "browser") await webSetVisible(target === "browser");
      await tick();
      if (!pendingSwitch) {
        if (focusTarget) {
          if (target === "browser") notes.focusSearch();
          else if (target === "scratchpad") scratchpad.focus();
          else if (target === "clipboard") clipboard.focusSearch();
          else if (target === "tasks") tasks.focusSearch();
        } else if (target === "scratchpad") {
          scratchpad.measure();
        }
      }
      current = pendingSwitch;
    }
    return true;
  } finally {
    targetTab = null;
    switching = false;
  }
}

/** Shows a task's note in Notes, opened for editing as a promoted note is. */
async function openTaskNote(path: string) {
  if (!(await switchTab("notes", { shouldFocus: false }))) return;
  await tick();
  await notes.openPromoted(path);
}

async function togglePreferences() {
  if (preferences) return switchTab(previousTab, { shouldFocus: true });
  if (activeTab === "notes" && !(await notes.leaveEditor())) return false;
  if (activeTab === "scratchpad") void scratchpad.flush();
  previousTab = activeTab;
  closeReader();
  await webSetVisible(false);
  preferences = true;
  return true;
}

/** A primary space change (0017): the Scratchpad saves first and reads the new primary's file after. */
async function switchScratchpad(change: () => Promise<void>): Promise<boolean> {
  // Floating, its window saves and holds its edits; it reads the new primary once released.
  if (scratchpad.isFloated()) {
    try {
      if (!(await scratchpadFinishFloat())) return false;
      await change();
    } finally {
      await floatingReleaseEdits(false);
    }
    return true;
  }
  if (!(await scratchpad.prepareFolderSwitch())) return false;
  try {
    await change();
    // Held read-only until the new primary's text is in: typing before would edit the old one's.
    await scratchpad.reloadFolder();
  } finally {
    scratchpad.finishFolderSwitch();
  }
  return true;
}

/** The floating Scratchpad's promotion: the panel creates and opens the note, then answers it. */
async function promoteFromFloat(request: number, content: string) {
  let answered = false;
  const answer = async (promoted: ScratchpadPromoted) => {
    if (answered) return;
    answered = true;
    await scratchpadPromoted(request, promoted);
  };
  try {
    await panelActivate();
    const problem = await promoteFromScratchpad(content, () =>
      answer({ created: true, problem: null }),
    );
    await answer({ created: false, problem: problem ?? null });
  } catch (e) {
    await answer({ created: false, problem: errorText(e) });
  }
}

async function promoteFromScratchpad(
  content: string,
  afterCreate: () => Promise<void>,
): Promise<string | undefined> {
  const result = await notes.promoteNote(content);
  if ("blocked" in result) {
    await switchTab("notes", { shouldFocus: true });
    return;
  }
  if ("error" in result) return result.error;
  await afterCreate();
  await switchTab("notes", { shouldFocus: false });
  await notes.openPromoted(result.path);
}

async function sendToScratchpad(text: string): Promise<string | undefined> {
  // Floating, the Scratchpad takes it in its window (decision 0023).
  if (scratchpad.isFloated() && (await scratchpadSendFloat(text))) return;
  const problem = scratchpad.appendText(text);
  if (problem) return problem;
  await switchTab("scratchpad", { shouldFocus: true });
}

async function createNoteFromClipboard(text: string): Promise<string | undefined> {
  const result = await notes.promoteNote(text);
  if ("blocked" in result) {
    await switchTab("notes", { shouldFocus: true });
    return;
  }
  if ("error" in result) return result.error;
  await switchTab("notes", { shouldFocus: false });
  await notes.openPromoted(result.path);
}

/** Back and forward show the page they reach, leaving the reader view. */
async function history(back: boolean) {
  if (article) {
    closeReader();
    await webSetVisible(true);
  }
  await webHistory(back);
}
async function toggleReader() {
  if (article) {
    closeReader();
    return webSetVisible(true);
  }
  if (extracting) return;
  extracting = true;
  const turn = readerTurn;
  try {
    const found = await webReader();
    // Another page or mode was shown while the page was read.
    if (!found || turn !== readerTurn) return;
    article = found;
    await webSetVisible(false);
  } finally {
    extracting = false;
  }
}
/** Dragging the inner edge: the window moves under the pointer, so only screen positions count. */
let drag: { x: number; width: number } | null = null;
let frame = 0;
let pendingWidth = 0;
function dragWidth(event: PointerEvent) {
  if (!drag) return 0;
  const moved = event.screenX - drag.x;
  return drag.width + (focus.side === "right" ? -moved : moved);
}
function resizeStart(event: PointerEvent) {
  if (event.button !== 0) return;
  event.preventDefault();
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  drag = { x: event.screenX, width };
  pendingWidth = 0;
}
function resizeMove(event: PointerEvent) {
  if (!drag) return;
  pendingWidth = dragWidth(event);
  // One resize per frame: each one moves two native windows.
  frame ||= requestAnimationFrame(() => {
    frame = 0;
    if (drag) void action(panelResize(pendingWidth, false));
  });
}
/** Idempotent: pointerup, a lost capture or a lost focus may each end the same drag. */
function resizeEnd(event?: PointerEvent) {
  if (!drag) return;
  const width = event?.type === "pointerup" ? dragWidth(event) : pendingWidth || drag.width;
  drag = null;
  cancelAnimationFrame(frame);
  frame = 0;
  void action(panelResize(width, true));
}
function resizeKey(event: KeyboardEvent) {
  const step = event.shiftKey ? 50 : 10;
  const wider = focus.side === "right" ? "ArrowLeft" : "ArrowRight";
  const narrower = focus.side === "right" ? "ArrowRight" : "ArrowLeft";
  if (event.key !== wider && event.key !== narrower) return;
  event.preventDefault();
  void action(panelResize(width + (event.key === wider ? step : -step), true));
}
function togglePin() {
  pinned = !pinned;
  void action(panelSetPinned(pinned));
}
</script>

<svelte:window
  onpointerdown={panelActivate}
  onblur={() => resizeEnd()}
  onkeydowncapture={(event) => {
    if (!preferences && activeTab !== "browser" && !notes?.isNoteDialogOpen())
      shortcutSheet?.shortcut(event);
  }}
/>

{#if tab}<EdgeTab shape={tab} side={focus.side} focused={focus.focused} {pinned} />{/if}
<main
  class="panel"
  class:left={focus.side === "left"}
  style:--tab-depth={tab ? `${tab.depth}px` : undefined}
  bind:clientWidth={width}
>
  <!-- Inside the panel, whose frame variables keep the sheet to it. -->
  <ShortcutSheet bind:this={shortcutSheet} />
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="resize"
    role="separator"
    aria-orientation="vertical"
    aria-label={t("app.resize")}
    title={t("app.resize")}
    tabindex="0"
    onpointerdown={resizeStart}
    onpointermove={resizeMove}
    onpointerup={resizeEnd}
    onpointercancel={() => resizeEnd()}
    onlostpointercapture={() => resizeEnd()}
    ondblclick={() => action(panelResize(null, true))}
    onkeydown={resizeKey}
  ></div>
  <header bind:this={headerBar}>
    <div class="tabs">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <nav aria-label={t("app.mode")} bind:this={tabBar} onscroll={measureTabs} onpointerdown={tabPointerDown} onpointermove={tabPointerMove} onpointerup={tabPointerEnd} onpointercancel={tabPointerEnd} onlostpointercapture={tabPointerEnd} onclickcapture={tabClick}>
      <button class:active={activeTab === "notes" && !preferences} aria-pressed={activeTab === "notes" && !preferences} title={t("web.notesShortcut")} onclick={() => action(switchTab("notes"))}>{t("web.notes")}</button>
      <button class:active={activeTab === "tasks" && !preferences} aria-pressed={activeTab === "tasks" && !preferences} title={t("web.tasksShortcut")} onclick={() => action(switchTab("tasks"))}>{t("web.tasks")}</button>
      <button class:active={activeTab === "scratchpad" && !preferences} aria-pressed={activeTab === "scratchpad" && !preferences} title={t("web.scratchpadShortcut")} onclick={() => action(switchTab("scratchpad"))}>{t("web.scratchpad")}</button>
      <button class:active={activeTab === "clipboard" && !preferences} aria-pressed={activeTab === "clipboard" && !preferences} title={t("web.clipboardShortcut")} onclick={() => action(switchTab("clipboard"))}>{t("web.clipboard")}</button>
      <button class:active={activeTab === "browser" && !preferences} aria-pressed={activeTab === "browser" && !preferences} title={t("web.browserShortcut")} onclick={() => action(switchTab("browser"))}>{t("web.browser")}</button>
    </nav>
    {#if overflow.before}<button class="tab-scroll before" aria-label={t("web.previousTabs")} title={t("web.previousTabs")} onclick={() => scrollTabs(-1)}><span></span></button>{/if}
    {#if overflow.after}<button class="tab-scroll after" aria-label={t("web.nextTabs")} title={t("web.nextTabs")} onclick={() => scrollTabs(1)}><span></span></button>{/if}
    </div>
    <div class="header-actions trailing">
      <IconButton quiet icon="settings" label={t("preferences.shortcutTooltip")} pressed={preferences} onclick={() => action(togglePreferences())} />
      <IconButton quiet icon="pin" label={t(pinned ? "app.unpinShortcut" : "app.pinShortcut")} pressed={pinned} onclick={togglePin} />
    </div>
  </header>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if activation.failed}
    <Notice icon="alert">
      {t(activation.shortcut ? "notice.activationFailed" : "notice.activationNone", { failed: activation.failed, shortcut: activation.shortcut ?? "" })}
      {#snippet actions()}<IconButton quiet icon="x" label={t("search.close")} onclick={dismissActivationNotice} />{/snippet}
    </Notice>
  {/if}
  {#if preferences}<Preferences side={focus.side} {width} choose={() => notes.choose()} switchScratchpad={switchScratchpad} />{/if}
  <Scratchpad
    bind:this={scratchpad}
    active={!preferences && activeTab === "scratchpad"}
    choose={() => notes.choose()}
    exclusive={(run) => notes.exclusive(run)}
    onfoldertrusted={() => notes.reloadFolderState()}
    onpromote={promoteFromScratchpad}
    onopenpage={(url) => notes.openUrl(url)}
  />
  <Clipboard
    bind:this={clipboard}
    active={!preferences && activeTab === "clipboard"}
    onsendscratchpad={sendToScratchpad}
    oncreatenote={createNoteFromClipboard}
  />
  <Tasks
    bind:this={tasks}
    active={!preferences && activeTab === "tasks"}
    sources={() => notes?.taskSources() ?? null}
    ontoggle={(task, today, format) => notes.toggleListedTask(task, today, format)}
    onupdate={(task, changes, format) => notes.updateListedTask(task, changes, format)}
    onadd={(line) => notes.appendTask(line)}
    onopen={(path) => void action(openTaskNote(path))}
  />
  <Notes
    bind:this={notes}
    bind:article
    browser={activeTab === "browser"}
    inactive={preferences || activeTab === "tasks" || activeTab === "scratchpad" || activeTab === "clipboard"}
    pageUrl={page?.url ?? ""}
    canGoBack={page?.canGoBack ?? false}
    canGoForward={page?.canGoForward ?? false}
    readerDisabled={!page?.url || extracting}
    onback={() => void action(history(true))}
    onforward={() => void action(history(false))}
    onreader={() => void action(toggleReader())}
    shortcutOpen={() => shortcutSheet?.isOpen() ?? false}
    beforeChoose={async () => {
      const ok = await scratchpad.prepareFolderSwitch();
      if (!ok) {
        closeReader();
        await webSetVisible(false);
        activeTab = "scratchpad";
        preferences = false;
      }
      return ok;
    }}
    afterChoose={() => scratchpad.finishFolderSwitch()}
    onfolderchange={() => scratchpad.reloadFolder()}
  />
</main>

<style>
  /*
   * The window reaches beyond the panel on its inner side by the edge tab's depth, a strip where
   * only the tab shows: the panel keeps to its side of it, and what the viewport would place, such
   * as menus and dialogs, keeps to the panel through `--frame-left`, `--frame-right` and
   * `--panel-width`. The tab draws the inner edge's line and focus band.
   */
  :global(body:has(> main.panel)) {
    background: transparent;
  }

  main {
    --frame-left: var(--tab-depth, 0px);
    --frame-right: 0px;
    --panel-width: calc(100dvw - var(--frame-left) - var(--frame-right));
    --panel-inset-left: calc(var(--space-4) + var(--space-2));
    --panel-inset-right: var(--space-3);
    position: relative;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    height: 100%;
    margin: 0 var(--frame-right) 0 var(--frame-left);
    background: var(--color-bg);
  }

  main.left {
    --frame-left: 0px;
    --frame-right: var(--tab-depth, 0px);
  }

  /* Over the inner edge, where the page window leaves a strip of the UI uncovered. */
  .resize {
    position: absolute;
    z-index: 3;
    top: 0;
    bottom: 0;
    left: 0;
    width: 6px;
    cursor: ew-resize;
    touch-action: none;
  }

  main.left .resize {
    right: 0;
    left: auto;
  }

  .resize:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }

  header {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    height: var(--size-bar);
    padding: 0 var(--panel-inset-right) 0 var(--panel-inset-left);
    border-bottom: 1px solid var(--color-line);
  }

  .header-actions {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
  }

  .header-actions.trailing {
    margin-left: auto;
  }

  p {
    color: var(--color-danger);
    margin: 0 var(--space-3);
  }

  .tabs {
    position: relative;
    flex: 0 1 auto;
    min-width: 0;
  }
  nav {
    display: flex;
    gap: var(--space-1);
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding-inline: var(--space-3);
    touch-action: pan-y;
    user-select: none;
  }
  nav::-webkit-scrollbar { display: none; }
  .tab-scroll {
    position: absolute;
    top: 0;
    bottom: 0;
    width: var(--space-3);
    padding: 0;
    border: 0;
    background: var(--color-bg);
    color: var(--color-muted);
    display: grid;
    place-items: center;
  }
  .tab-scroll:hover { color: var(--color-fg); }
  .tab-scroll.before { left: 0; }
  .tab-scroll.after { right: 0; }
  .tab-scroll span {
    width: 0;
    height: 0;
    border-block: var(--space-1) solid transparent;
  }
  .before span { border-right: var(--space-1) solid currentColor; }
  .after span { border-left: var(--space-1) solid currentColor; }
  nav button {
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-muted);
    padding: var(--space-1);
    font: inherit;
    font-size: var(--font-size-sm);
    min-width: 0;
    flex: none;
    white-space: nowrap;
  }
  nav button.active {
    background: var(--color-surface);
    color: var(--color-fg);
    font-weight: 600;
    flex-shrink: 0;
  }
  header :global(button[aria-pressed="true"]) { background: var(--color-surface); color: var(--color-fg); }
</style>
