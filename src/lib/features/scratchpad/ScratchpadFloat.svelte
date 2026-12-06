<script lang="ts">
// The Scratchpad in a floating window of its own (decision 0023): a post-it's frame around the
// panel's Scratchpad, which runs the window's own commands. It always edits, so it takes focus
// when clicked, and closes only once its pad is saved.
import { onMount } from "svelte";
import { applyNoteText } from "../../fonts";
import { setLocale, t } from "../../i18n";
import {
  type FloatUpdate,
  floatClose,
  floatDrag,
  floatFinished,
  floatOpenPage,
  floatScratchpadInbox,
  floatScratchpadPromote,
  floatSetCollapsed,
  floatSetOpacity,
  floatSetTextScale,
} from "../../ipc";
import { applyColorScheme } from "../../theme.svelte";
import Button from "../../ui/Button.svelte";
import Notice from "../../ui/Notice.svelte";
import FloatEdges from "../floating/FloatEdges.svelte";
import { latestSender, stepOpacity } from "../floating/opacity";
import type { FloatSession } from "../floating/session";
import TitleBar from "../floating/TitleBar.svelte";
import { fromEditor, stepTextScale, zoomKey } from "../floating/text-scale";
import { floatApi } from "./api";
import Scratchpad from "./Scratchpad.svelte";

let { session }: { session: FloatSession } = $props();

let windowRoot: HTMLElement;
let scratchpad = $state<Scratchpad>();
let locale = $state("en");
let opacity = $state(1);
let textScale = $state(1);
let clickThrough = $state(false);
let revealed = $state(false);
let collapsed = $state(false);
let hovered = $state(false);
let focused = $state(false);
let opacityOpen = $state(false);
// With focus the controls stay in sight, as a post-it's while it edits.
const controls = $derived(revealed || (!clickThrough && (hovered || focused)));
const name = $derived.by(() => {
  void locale;
  return t("scratchpad.label");
});

/** The answer and the channel may arrive in either order: only a newer version counts. */
let latest = -1;
let noteStyle = "";
let revision = -1;
// Requests already seen when the window loaded belong to a page it no longer is.
let finishSeen = 0;
let closeSeen = 0;
let inboxSeen = 0;

function apply(update: FloatUpdate) {
  if (update.version <= latest) return;
  latest = update.version;
  applyColorScheme(update.theme);
  const style = JSON.stringify(update.noteText);
  if (style !== noteStyle) {
    noteStyle = style;
    applyNoteText(update.noteText);
  }
  // While the user is still changing them, the controls keep the latest values they chose.
  if (!opacitySending.busy()) opacity = update.opacity;
  if (!scaleSending.busy()) textScale = update.textScale;
  if (
    update.clickThrough !== clickThrough ||
    (clickThrough && !update.revealed) ||
    (update.collapsed && !collapsed)
  ) {
    opacityOpen = false;
  }
  // A window that starts or stops letting clicks through waits for the pointer to come back.
  if (update.clickThrough !== clickThrough) hovered = false;
  clickThrough = update.clickThrough;
  revealed = update.revealed;
  collapsed = update.collapsed;
  // Its pads or the primary space changed: the Scratchpad reads them again.
  if (update.revision !== revision) {
    const first = revision < 0;
    revision = update.revision;
    if (!first) call(async () => scratchpad?.reloadFolder());
  }
  if (update.inbox !== inboxSeen) {
    inboxSeen = update.inbox;
    call(takeInbox);
  }
  // The exit, or a folder or primary change, waits for the pad to be saved, and no edit follows
  // until it releases the hold.
  if (update.finish !== finishSeen) {
    finishSeen = update.finish;
    const request = update.finish;
    call(async () => floatFinished(request, await hold()));
  }
  if (!update.held && holding) {
    holding = false;
    call(release);
  }
  if (update.closeRequested !== closeSeen) {
    closeSeen = update.closeRequested;
    leave();
  }
}

let calls = Promise.resolve();
/** One at a time, in order: a close never overtakes the save before it. */
function call(run: () => Promise<unknown>) {
  calls = calls.then(run).then(
    () => {},
    () => {},
  );
}

/** The window saved for a hold and takes no edit until it ends. */
let holding = false;
async function hold(): Promise<boolean> {
  if (!scratchpad || !settled()) return false;
  if (holding) return (await scratchpad.flush()) === "saved";
  holding = await scratchpad.prepareFolderSwitch();
  return holding;
}
/** The hold ended: the pad reads its folder again, which may be another primary's, then edits. */
async function release() {
  try {
    await scratchpad?.reloadFolder();
  } finally {
    scratchpad?.finishFolderSwitch();
    append();
  }
}

/** Closes once the pad is saved; the panel's tab edits it again. A failed save keeps it open. */
function leave() {
  call(async () => {
    if (settled() && ((await scratchpad?.prepareExit()) ?? true)) await floatClose();
  });
}

/** Nothing Clipboard sent is still waiting to be added: the window may close or let the app exit. */
function settled() {
  append();
  waiting = pending.length > 0;
  return !waiting;
}
let waiting = $state(false);

/** Text Clipboard sent, appended once the pad takes it: never dropped while the window lives. */
const pending: string[] = [];
let retry: ReturnType<typeof setTimeout> | undefined;
async function takeInbox() {
  pending.push(...(await floatScratchpadInbox()));
  if (pending.length && collapsed) await floatSetCollapsed(false);
  append();
}
function append() {
  clearTimeout(retry);
  while (pending.length) {
    if (!scratchpad || scratchpad.appendText(pending[0]) !== undefined) {
      // Still loading, busy, or its folder away: try again shortly.
      retry = setTimeout(append, 500);
      return;
    }
    pending.shift();
    waiting = pending.length > 0;
  }
}

async function promote(content: string, afterCreate: () => Promise<void>) {
  const promoted = await floatScratchpadPromote(content);
  if (promoted.created) await afterCreate();
  return promoted.problem ?? undefined;
}

// Through the CSSOM: the CSP forbids style attributes.
$effect(() => {
  windowRoot.style.setProperty("--sheet-opacity", String(opacity));
  windowRoot.style.setProperty("--text-zoom", String(textScale));
});

const opacitySending = latestSender(floatSetOpacity);
function setOpacity(value: number) {
  opacity = value;
  void opacitySending.send(value);
}
const scaleSending = latestSender(floatSetTextScale);
function setTextScale(value: number) {
  textScale = value;
  void scaleSending.send(value);
}

function toggleOpacity() {
  opacityOpen = !opacityOpen;
  // A collapsed window has only the title bar's height.
  if (opacityOpen && collapsed) {
    void floatSetCollapsed(false).catch(() => {
      opacityOpen = false;
    });
  }
}

function dismissOpacity(event: PointerEvent) {
  if (opacityOpen && !(event.target as Element).closest(".opacity-control")) opacityOpen = false;
}

/** Ctrl and Alt together are AltGr on layouts such as ABNT2: they do nothing here. */
const altGr = (event: MouseEvent) => event.ctrlKey && event.altKey;

/** Ctrl+wheel sizes the text, Alt+wheel fades; so does the plain wheel over the bar. */
function wheel(event: WheelEvent) {
  if (event.deltaY === 0 || altGr(event)) return;
  const up = event.deltaY < 0;
  if (event.ctrlKey && !event.altKey) {
    event.preventDefault();
    setTextScale(stepTextScale(textScale, up));
    return;
  }
  const overBar = controls && (event.target as Element).closest(".title-bar") !== null;
  if ((event.altKey && !event.ctrlKey) || overBar) {
    event.preventDefault();
    setOpacity(stepOpacity(opacity, up));
  }
}

/** Alt+drag anywhere moves the window, ahead of the editor, which would select instead. */
function altPress(event: PointerEvent) {
  if (event.button !== 0 || !event.altKey || altGr(event)) return;
  // The editor's own controls, such as its search field, sit in its shadow root.
  const own = event
    .composedPath()
    .some((node) => node instanceof Element && node.matches("button, input, .edge, [role='menu']"));
  if (own) return;
  event.preventDefault();
  event.stopPropagation();
  void floatDrag().catch(() => {});
}

/** Ctrl+= / Ctrl+− / Ctrl+0 size the text, ahead of the editor, which always has focus here. */
function zoomKeys(event: KeyboardEvent) {
  const zoom = zoomKey(event, fromEditor(event));
  if (!zoom) return;
  event.preventDefault();
  event.stopPropagation();
  setTextScale(zoom === "reset" ? 1 : stepTextScale(textScale, zoom === "in"));
}

function keydown(event: KeyboardEvent) {
  if (event.key === "Escape" && opacityOpen) opacityOpen = false;
}

onMount(() => {
  locale = session.state.locale;
  setLocale(session.state.locale);
  finishSeen = session.state.finish;
  closeSeen = session.state.closeRequested;
  focused = document.hasFocus();
  apply(session.state);
  session.listen(apply);
  // Not passive: Ctrl+wheel would otherwise zoom the page itself.
  windowRoot.addEventListener("wheel", wheel, { passive: false });
  return () => {
    clearTimeout(retry);
    windowRoot.removeEventListener("wheel", wheel);
  };
});
</script>

<svelte:window
  onkeydowncapture={zoomKeys}
  onkeydown={keydown}
  onfocus={() => { focused = true; }}
  onblur={() => { focused = false; }}
/>

<div
  class="float"
  class:active={controls}
  bind:this={windowRoot}
  role="group"
  aria-label={name}
  onpointerenter={() => { hovered = true; }}
  onpointermove={() => { hovered = true; }}
  onpointerleave={() => { hovered = false; opacityOpen = false; }}
  onpointerdowncapture={(event) => { dismissOpacity(event); altPress(event); }}
>
  <div class="sheet" class:collapsed>
    <div class="content" hidden={collapsed}>
      {#if waiting}
        <div class="waiting">
          <Notice icon="alert">
            {t("scratchpad.inboxWaiting")}
            {#snippet actions()}
              <Button variant="neutral" onclick={() => { pending.length = 0; waiting = false; }}>{t("postIt.discard")}</Button>
            {/snippet}
          </Notice>
        </div>
      {/if}
      <Scratchpad
        bind:this={scratchpad}
        active={!collapsed}
        api={floatApi}
        floating
        onpromote={promote}
        onopenpage={floatOpenPage}
      />
    </div>
  </div>
  <TitleBar
    {name}
    shown={controls}
    {opacity}
    {clickThrough}
    {locale}
    {collapsed}
    gone={false}
    editing
    status=""
    {textScale}
    onresettext={() => setTextScale(1)}
    onopacity={setOpacity}
    opacityOpen={opacityOpen && !collapsed}
    ontoggleopacity={toggleOpacity}
    canCollapse
    canClickThrough
    ontoggle={() => void floatSetCollapsed(!collapsed).catch(() => {})}
    onedit={() => {}}
    onpanel={leave}
    onfit={() => {}}
    onclose={leave}
  />
  {#if !clickThrough || revealed}<FloatEdges horizontalOnly={collapsed} />{/if}
</div>

<style>
  :global(body:has(> .float)) {
    background: transparent;
  }

  /* `--pad` is the transparent gutter around the sheet, `SHADOW_PAD` in `floats.rs`. */
  .float {
    --pad: var(--space-2);
    /* Matches floats::TITLE_HEIGHT (28 logical px), including the top border. */
    --title-height: var(--size-control);
    position: fixed;
    inset: 0;
  }

  .sheet {
    position: absolute;
    inset: var(--pad);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: calc(var(--title-height) - 1px) 0 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-fg);
    opacity: var(--sheet-opacity);
    transition: filter var(--duration);
  }

  .sheet.collapsed {
    padding: 0;
  }

  /* As a post-it's: the hairline and soft shadow show where the window ends. */
  .float.active .sheet {
    filter: drop-shadow(0 0 1px var(--color-float-ring))
      drop-shadow(0 1px var(--space-1) var(--color-float-shadow));
  }

  /* The panel's Scratchpad, inset to the sheet; its tools and dots on the sheet's color. */
  .content {
    --panel-inset-left: var(--space-2);
    --panel-inset-right: var(--space-2);
    --color-bg: var(--color-surface);
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .waiting :global(.notice) {
    flex-wrap: wrap;
  }

  .content[hidden] {
    display: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .sheet {
      transition: none;
    }
  }
</style>
