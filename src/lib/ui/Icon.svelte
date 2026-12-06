<script lang="ts" module>
// Lucide paths (ISC license). Only add icons used by the UI here.
/** Lucide picture-in-picture-2 in two parts, so its small window alone fills. */
export const PIP_FRAME = "M21 9V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10c0 1.1.9 2 2 2h4";
export const PIP_WINDOW =
  "M14 13h6a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2z";
/**
 * Lucide pencil's body, and the gaps its filled form cuts where the outline's eraser line is and
 * across the tip, each a stroke's width, run past the edges so the outline breaks too.
 */
const PENCIL_BODY =
  "M21.174 6.812a1 1 0 0 0-3.986-3.986L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.623l4.353-1.32a2 2 0 0 0 .83-.5z";
const PENCIL_GAPS = "M13.9 3.9l6.2 6.2 M2.8 15.1l6.1 6.1";
/** Each filled pencil's mask needs an id of its own in the page. */
let pencilMasks = 0;
export const FILE_PATH =
  "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z M14 2v4a2 2 0 0 0 2 2h4";
const paths = {
  shield: "M20 13c0 5-8 9-8 9s-8-4-8-9V5l8-3 8 3z",
  shieldOff: "m2 2 20 20 M9.5 2.6 12 2l8 3v8c0 .7-.2 1.4-.4 2 M4 5v8c0 5 8 9 8 9s2.5-1.3 4.7-3.3",
  plus: "M12 5v14 M5 12h14",
  calendar:
    "M8 2v4 M16 2v4 M3 10h18 M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
  repeat: "M17 2l4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 M7 22l-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3",
  search: "M21 21l-4.34-4.34 M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0",
  settings:
    "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8 M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831 2.34 2.34 0 0 1 2.33-4.033 2.34 2.34 0 0 0 3.32-1.915",
  globe: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0 M3 12h18 M12 3a16 16 0 0 0 0 18 16 16 0 0 0 0-18",
  arrowLeft: "m12 19-7-7 7-7 M5 12h14",
  arrowRight: "m12 5 7 7-7 7 M5 12h14",
  arrowUp: "m5 12 7-7 7 7 M12 19V5",
  arrowDown: "M12 5v14 M19 12l-7 7-7-7",
  pencil: `${PENCIL_BODY} M15 5l4 4`,
  restore: "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5",
  pin: "M12 17v5 M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
  bookmark: "m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z",
  cornerDownLeft: "M20 4v7a4 4 0 0 1-4 4H4 m5-5-5 5 5 5",
  text: "M4 5h16 M4 10h12 M4 15h16 M4 20h10",
  reader:
    "M12 7v14 M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
  chevronRight: "m9 18 6-6-6-6",
  chevronDown: "m6 9 6 6 6-6",
  x: "M18 6 6 18 M6 6l12 12",
  trash:
    "M3 6h18 M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6 M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2 M10 11v6 M14 11v6",
  /** Lucide folder and folder-open: a collapsed or expanded folder group. */
  folder:
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  folderOpen:
    "m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-1.73V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2",
  /** Lucide archive: an archived note. */
  archive:
    "M3 3h18a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8 M10 12h4",
  mapPin:
    "M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0 M15 10a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  camera:
    "M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z M15 13a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  mic: "M12 19v3 M19 10v2a7 7 0 0 1-14 0v-2 M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3",
  clipboard:
    "M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1 M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2",
  /** Lucide picture-in-picture-2: detach as a floating window. */
  pictureInPicture: `${PIP_FRAME} ${PIP_WINDOW}`,
  /** Lucide panel-right: open in the panel. */
  /* Lucide move-vertical: fit the height to the content. */
  fitHeight: "M12 2v20 M8 18l4 4 4-4 M8 6l4-4 4 4",
  panelRight: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M15 3v18",
  /** Lucide blend: transparency. */
  blend: "M16 9a7 7 0 1 1-14 0 7 7 0 0 1 14 0 M22 15a7 7 0 1 1-14 0 7 7 0 0 1 14 0",
  /** Lucide mouse-pointer-click: clicks pass through to the windows below. */
  clickThrough:
    "M14 4.1 12 6 M5.1 8l-2.9-.8 M6 12l-1.9 2 M7.2 2.2 8 5.1 M9.037 9.69a.498.498 0 0 1 .653-.653l11 4.5a.5.5 0 0 1-.074.949l-4.349 1.041a1 1 0 0 0-.74.739l-1.04 4.35a.5.5 0 0 1-.95.074z",
  alert:
    "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3 M12 9v4 M12 17h.01",
  image:
    "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M11 9a2 2 0 1 1-4 0 2 2 0 0 1 4 0 M21 15l-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
  /** Lucide list-filter: search filters. */
  filter: "M3 6h18 M7 12h10 M10 18h4",
  copy: "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2z M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
  check: "M20 6 9 17l-5-5",
  eraser:
    "m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21 M22 21H7 M5 11l9 9",
  file: FILE_PATH,
  filePlus: `${FILE_PATH} M9 15h6 M12 12v6`,
};
export type IconName = keyof typeof paths;
</script>

<script lang="ts">
let { name, filled = false }: { name: IconName; filled?: boolean } = $props();
const mask = `pencil-gaps-${++pencilMasks}`;
</script>

{#if filled && name === "pictureInPicture"}
  <!-- Filled, only the small window fills: an open frame cannot. -->
  <svg class="filled" viewBox="0 0 24 24" aria-hidden="true"><path class="outline" d={PIP_FRAME} /><path d={PIP_WINDOW} /></svg>
{:else if filled && name === "pencil"}
  <!-- Filled, a solid pencil reads as a bar: gaps keep its eraser and tip apart. -->
  <svg class="filled" viewBox="0 0 24 24" aria-hidden="true">
    <mask id={mask} maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
      <rect width="24" height="24" fill="white" />
      <path class="gaps" d={PENCIL_GAPS} />
    </mask>
    <path d={PENCIL_BODY} mask="url(#{mask})" />
  </svg>
{:else}
  <svg class:pin={name === "pin"} class:filled viewBox="0 0 24 24" aria-hidden="true"><path d={paths[name]} /></svg>
{/if}

<style>
  svg {
    width: var(--size-icon);
    height: var(--size-icon);
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  svg.pin {
    width: calc(var(--size-icon) * 0.88);
    height: calc(var(--size-icon) * 0.88);
  }

  svg.filled {
    fill: currentColor;
  }

  svg.filled .outline {
    fill: none;
  }

  .gaps {
    fill: none;
    stroke: black;
    stroke-linecap: butt;
  }
</style>
