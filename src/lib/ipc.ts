// The only point of contact between the UI and the Rust backend.
import { Channel, invoke } from "@tauri-apps/api/core";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

/** Native exit waits indefinitely for the trusted UI to confirm its saves. */
export const onExitRequested = (handler: (id: number) => void) =>
  listen<number>("exit-requested", (event) => handler(event.payload));
export const onExitCancelled = (handler: () => void) => listen("exit-cancelled", handler);
export const exitReady = (id: number, saved: boolean) => invoke<void>("exit_ready", { id, saved });

export type UpdateStatus = {
  version: string;
  phase:
    | "disabled"
    | "notChecked"
    | "checking"
    | "upToDate"
    | "downloading"
    | "ready"
    | "checkFailed"
    | "downloadFailed"
    | "installFailed";
  /** Timestamp of the most recent successful release check in this session, as epoch ms. */
  lastSuccess: number | null;
};
export const updateStatus = () => invoke<UpdateStatus>("update_status");
export const updateCheck = () => invoke<void>("update_check");
export const updateRestart = () => invoke<void>("update_restart");
export const onUpdateState = (handler: (status: UpdateStatus) => void) =>
  listen<UpdateStatus>("update-state", (event) => handler(event.payload));

export type Locale = "en" | "pt-BR";
export const appLocale = () => invoke<Locale>("app_locale");

export type Theme = "system" | "light" | "dark";
export const appTheme = () => invoke<Theme>("app_theme");
export const appSetTheme = (theme: Theme) => invoke<void>("app_set_theme", { theme });
/** A colored text palette entry: a name and its value in each theme, `#rrggbb`. */
export type PaletteColor = { name: string; light: string; dark: string };
/** Body text size steps around the identity's. */
export type TextSize = "small" | "default" | "large" | "larger";
/** Note text's font families by name (`null` for the identity's) and size, from Preferences. */
export type NoteTextStyle = {
  font: string | null;
  mono: string | null;
  size: TextSize;
  /** Colored text's palette (decision 0021); `null` for the default hues. */
  palette: PaletteColor[] | null;
  /** New colors are written as Obsidian's HTML. */
  htmlColors: boolean;
  /** The base16 scheme for each theme (decision 0022); `null` keeps the identity's. */
  lightScheme: Scheme | null;
  darkScheme: Scheme | null;
};
/** A base16 color scheme: its name and `base00`–`base0F`, `#rrggbb`. */
export type Scheme = { name: string; colors: string[] };
export const appImportedSchemes = () => invoke<Scheme[]>("app_imported_schemes");
/** Replaces the schemes imported from files and answers them as kept. */
export const appSetImportedSchemes = (schemes: Scheme[]) =>
  invoke<Scheme[]>("app_set_imported_schemes", { schemes });
export const appNoteText = () => invoke<NoteTextStyle>("app_note_text");
/** Saves the choice and answers it as kept, names trimmed; post-its and the panel follow. */
export const appSetNoteText = (text: NoteTextStyle) =>
  invoke<NoteTextStyle>("app_set_note_text", { text });
export const onNoteText = (handler: (text: NoteTextStyle) => void) =>
  listen<NoteTextStyle>("note-text", (event) => handler(event.payload));
/** The installed font families, sorted. */
export const appFonts = () => invoke<string[]>("app_fonts");

/** Windows registry state, shared with the tray; never stored in settings.json. */
export const appAutostart = () => invoke<boolean>("app_autostart");
export const appSetAutostart = (enabled: boolean) => invoke<void>("app_set_autostart", { enabled });
export const onAutostartChanged = (handler: (enabled: boolean) => void) =>
  listen<boolean>("autostart-changed", (event) => handler(event.payload));

/**
 * The activation shortcut as shown, such as `Ctrl+Alt+Space`; `failed` could not be registered;
 * `recording`: released while the panel records a new one.
 */
export type ActivationStatus = {
  shortcut: string | null;
  failed: string | null;
  recording: boolean;
};
/** `code` is the physical key, as `KeyboardEvent.code`; Rust reads it through the layout. */
export type Combination = {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  win: boolean;
  code: string;
};
/**
 * While recording, the current shortcut is released so the panel receives its keys. `false` also
 * reads the state. Rust ends a recording itself when the panel loses focus or hides, or after a
 * timeout, and then emits `onActivation`.
 */
export const shortcutRecord = (recording: boolean) =>
  invoke<ActivationStatus>("shortcut_record", { recording });
/** Ends recording. If `combination` is refused or taken, the previous shortcut stays. */
export const shortcutSet = (combination: Combination) =>
  invoke<ActivationStatus>("shortcut_set", { combination });
export const onActivation = (handler: (status: ActivationStatus) => void) =>
  listen<ActivationStatus>("activation", (event) => handler(event.payload));

export function panelActivate(): Promise<void> {
  return invoke("panel_activate");
}

export function panelSetPinned(pinned: boolean): Promise<void> {
  return invoke("panel_set_pinned", { pinned });
}

/** Closes a focused or cursor-opened panel; a pinned one stays shown and returns focus to the previous app. */
export function panelClose(): Promise<void> {
  return invoke("panel_close");
}

export const panelSetSide = (side: PanelFocus["side"]) => invoke<void>("panel_set_side", { side });
/** Logical width, `null` for the default; Rust clamps it to the monitor. `done` ends a drag and saves. */
export const panelResize = (width: number | null, done: boolean) =>
  invoke<void>("panel_resize", {
    width: width === null ? null : Math.max(0, Math.round(width)),
    done,
  });

/** The edge tab's size in logical pixels, which the window's region follows. */
export type TabSize = { depth: number; height: number; curve: number };
/** The tab's size and the system drag tolerance each way in physical pixels. */
export type TabShape = TabSize & { drag: [number, number] };
export const panelTabShape = () => invoke<TabShape>("panel_tab_shape");
/** Rust reshaped the window for a new tab size, which only the tweak window changes. */
export const onPanelTabShape = (handler: (size: TabSize) => void): Promise<UnlistenFn> =>
  listen<TabSize>("panel-tab-shape", (event) => handler(event.payload));
/** The edge tab was clicked; Rust takes it only from the open panel at rest. */
export const panelTab = () => invoke<void>("panel_tab");

/** How a slide moves: milliseconds and `cubic-bezier` control points `[x1, y1, x2, y2]`. */
export type Curve = [number, number, number, number];
export type Motion = { duration: number; curve: Curve };
export type Motions = { open: Motion; close: Motion; handleIn: Motion; handleOut: Motion };
/**
 * The edge handle's activation stretch and reveal radius (percent of the tab height) and the speed
 * toward the edge (logical px/s) that opens the panel at once.
 */
export type HandleTuning = { activationPercent: number; revealPercent: number; rushSpeed: number };

// Development builds only: release builds have neither the commands nor the tweak window.
export const devMotion = (motions: Motions) => invoke<void>("dev_motion", { motions });
export const devHandle = (tuning: HandleTuning) => invoke<void>("dev_handle", tuning);
/** Rust validates the size and answers with `panel-tab-shape` once the window follows it. */
export const devTabShape = (size: TabSize) => invoke<void>("dev_tab_shape", size);
export const devTweakWindow = () => invoke<void>("dev_tweak_window");
export const isTweakWindow = () => getCurrentWebviewWindow().label === "tweak";
/** The tweak window sends its whole state to the panel. */
export const tweakSend = (state: unknown) => emitTo("main", "tweak-state", state);
export const onTweakState = <T>(handler: (state: T) => void) =>
  listen<T>("tweak-state", (event) => handler(event.payload));
/** The panel, after a reload, asks the tweak window for its state. */
export const tweakRequest = () => emitTo("tweak", "tweak-request");
export const onTweakRequest = (handler: () => void) => listen("tweak-request", () => handler());
/** The tweak window cannot invoke `app_fonts`: it asks the panel, which answers with the list. */
type TweakFonts = { families: string[] } | { error: string };
export const tweakFontsRequest = () => emitTo("main", "tweak-fonts-request");
export const onTweakFontsRequest = (handler: () => void) =>
  listen("tweak-fonts-request", () => handler());
export const tweakFontsSend = (fonts: TweakFonts) => emitTo("tweak", "tweak-fonts", fonts);
export const onTweakFonts = (handler: (fonts: TweakFonts) => void) =>
  listen<TweakFonts>("tweak-fonts", (event) => handler(event.payload));

/** Clicking the edge tab closed the pinned panel, unpinning it. */
export const onPanelPinned = (handler: (pinned: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("panel-pinned", (event) => handler(event.payload));

/** Whether the panel window or its page is foreground; `side` is the screen edge it docks to. */
export type PanelFocus = { focused: boolean; side: "left" | "right" };
export const onPanelFocus = (handler: (focus: PanelFocus) => void): Promise<UnlistenFn> =>
  listen<PanelFocus>("panel-focus", (event) => handler(event.payload));

/**
 * The shortcut asks for the search bar. `toggle`: the panel window already had focus before it, so
 * if the bar already has the focus the shortcut closes the panel instead.
 */
export const onPanelSearch = (handler: (toggle: boolean) => void): Promise<UnlistenFn> =>
  listen<{ toggle: boolean }>("panel-search", (event) => handler(event.payload.toggle));

export function webOpen(url: string): Promise<void> {
  return invoke("web_open", { url });
}

export const webSetVisible = (visible: boolean) => invoke<void>("web_set_visible", { visible });
export const webHistory = (back: boolean) => invoke<void>("web_history", { back });
/** The shown page, if any. `selection` is the main frame's plain text, empty when there is none. */
export type PageSelection = { url: string; title: string; selection: string };
export const webSelection = () => invoke<PageSelection | null>("web_selection");
/** The shown page's article. `markdown` is untrusted: render it only through `render.ts`. */
export type PageArticle = { url: string; title: string; markdown: string };
export const webReader = () => invoke<PageArticle | null>("web_reader");
/** One document and URL of the page window, as Rust gave it: pass it back unchanged. */
export type PageRevision = { identity: number; sources: number };
/**
 * A screenshot of the shown page drawn by the browser engine: the visible area, or with `full` the
 * whole page, if it still shows `page`. `image` is a PNG, or a JPEG when a PNG would exceed the
 * attachment limit; `url` is the address of the document it shows and `title` a label from about
 * then, both untrusted. `clipped`: the page was too large and only its start was captured. `shown`:
 * for `webCaptureShown`. `folder` and `folderId`: the notes folder it started in, which
 * `notesCreateWithImage` requires.
 */
export type PageCapture = {
  url: string;
  title: string;
  image: Uint8Array;
  clipped: boolean;
  shown: number;
  folder: string;
  folderId: string;
};
export async function webCapture(full: boolean, page: PageRevision): Promise<PageCapture> {
  // A raw body: a little-endian u32 with the length of the page's JSON, that JSON, then the image.
  const body = new Uint8Array(await invoke<ArrayBuffer>("web_capture", { full, page }));
  const length = new DataView(body.buffer, body.byteOffset).getUint32(0, true);
  const shot = JSON.parse(new TextDecoder().decode(body.subarray(4, 4 + length))) as Omit<
    PageCapture,
    "image"
  >;
  return { ...shot, image: body.slice(4 + length) };
}
/** The panel still shows `page`, as it did when the capture that returned `shown` started. */
export const webCaptureShown = (page: PageRevision, shown: number) =>
  invoke<boolean>("web_capture_shown", { page, shown });
/** Whether the page's context menu enables its capture items. */
export const webOfferCapture = (offered: boolean) => invoke<void>("web_offer_capture", { offered });
/**
 * A capture item chosen in the page's native context menu: `full` page or the visible area, and
 * the `page` revision the menu opened on.
 */
export type CaptureChoice = { full: boolean; page: PageRevision };
export const onWebCapture = (handler: (choice: CaptureChoice) => void) =>
  listen<CaptureChoice>("web-capture", (event) => handler(event.payload));
export type PageState = { url: string; title: string; canGoBack: boolean; canGoForward: boolean };
export const onWebState = (handler: (state: PageState | null) => void) =>
  listen<PageState | null>("web-state", (event) => handler(event.payload));
export const onWebVisible = (handler: (visible: boolean) => void) =>
  listen<boolean>("web-visible", (event) => handler(event.payload));

/** Ctrl+Tab / Ctrl+Shift+Tab typed while the page window had focus, filtered natively before the page sees it. */
export const onToggleMode = (handler: (step: 1 | -1) => void) =>
  listen<number>("panel-toggle-mode", (event) => handler(event.payload < 0 ? -1 : 1));

/** Ctrl+1…5 typed while a web page has focus: the 0-based position of the tab to show. */
export const onSelectTab = (handler: (index: number) => void) =>
  listen<number>("panel-select-tab", (event) => handler(event.payload));

/**
 * `unavailable`: its drive, share or a folder above it is gone, as for a locked vault. `missing`: the
 * folder above it is there but the folder is not. Neither is ever created. `unrecognized`: a folder is
 * there but its identity marker is not the chosen one's, as for the empty folder a locked vault can
 * leave at its mount point; it is never written to.
 */
export type FolderState = "available" | "unavailable" | "missing" | "unrecognized";
export type NotesFolder = { path: string; state: FolderState };
/**
 * The active space's folder, with the folder choices counted before it was read: commands on paths
 * from its listing pass the count the action began under (`chosen`), and Rust refuses them with
 * `folderChanged` once another folder or space was chosen, as by a switch that came in between.
 */
export type ActiveFolder = NotesFolder & {
  choices: number;
  /** The active space, and the marker id its folder was checked against while available. */
  space: string;
  folderId: string | null;
};
/** `modified` is in ms since the Unix epoch; 0 if unknown. */
export type Note = { path: string; name: string; modified: number; created: number };
export const notesFolder = () => invoke<ActiveFolder | null>("notes_folder");
/**
 * Only the saved, validated Cryptomator file can be opened; no launch path comes from the UI. Each
 * acts on the space `space`, or on the active one without it.
 */
export const vaultFile = (space?: string) => invoke<string | null>("vault_file", { space });
export const vaultChoose = (space?: string) => invoke<string | null>("vault_choose", { space });
export const vaultClear = (space?: string) => invoke<void>("vault_clear", { space });
export const vaultUnlock = (space?: string) => invoke<void>("vault_unlock", { space });
export const notesChoose = () => invoke<ActiveFolder | null>("notes_choose");
/** Confirms the folder at the configured path, as choosing it again would; an open editor stays. */
export const notesTrust = (space: string) => invoke<ActiveFolder | null>("notes_trust", { space });
/** A user-named notes folder (decision 0017). */
export type Space = { id: string; name: string; folder: string; vaultFile: string | null };
/** The spaces in order; `active` is listed and edited in Notes, `primary` holds the Scratchpad. */
export type Spaces = { spaces: Space[]; active: string | null; primary: string | null };
export const spacesList = () => invoke<Spaces>("spaces_list");
/** Picks a folder for a new space, last in the order; the first space also becomes active. */
export const spacesAdd = () => invoke<Spaces>("spaces_add");
export const spacesRename = (id: string, name: string) =>
  invoke<Spaces>("spaces_rename", { id, name });
export const spacesMove = (id: string, index: number) =>
  invoke<Spaces>("spaces_move", { id, index });
/** Forgets the space; its folder stays untouched. Refused for the active and primary spaces. */
export const spacesRemove = (id: string) => invoke<Spaces>("spaces_remove", { id });
export const spacesSetPrimary = (id: string) => invoke<Spaces>("spaces_set_primary", { id });
/** Whether the space holds a Scratchpad file; null when its folder cannot be read, so it may. */
export const spacesHasScratchpad = (id: string) =>
  invoke<boolean | null>("spaces_has_scratchpad", { id });
/** Switches the active space; leave editors first, as for `notesChoose`. */
export const spacesSwitch = (id: string) => invoke<ActiveFolder | null>("spaces_switch", { id });
/** A space whose notes the UI keeps in memory while another is active, bound to its marker id. */
export type CachedSpace = { space: string; folderId: string };
/** Names every space kept in memory; Rust then looks at each folder at every availability poll. */
export const spacesCached = (cached: CachedSpace[]) => invoke<void>("spaces_cached", { cached });
/** A space kept in memory is no longer there as it was: unavailable, missing, unrecognized,
 * removed, or its folder trusted again. Its notes must go at once (decision 0009). */
export const onSpaceCacheGone = (handler: (cached: CachedSpace) => void): Promise<UnlistenFn> =>
  listen<CachedSpace>("space-cache-gone", (event) => handler(event.payload));
/**
 * `skipped`: subfolders that could not be read, relative with `/`. Notes in them may be left out, or
 * only some listed: their absence does not mean they are gone.
 */
export type Listing = { notes: Note[]; skipped: string[] };
export const notesList = () => invoke<Listing>("notes_list");
/** `version` is opaque: pass it back to `notesSave` as `base`. */
export type OpenNote = {
  created: number;
  text: string;
  version: string;
};
export type SaveResult = { status: "saved"; version: string } | { status: "conflict" };
export const notesOpen = (path: string) => invoke<OpenNote>("notes_open", { path });
export const notesReadCsv = (path: string) =>
  invoke<{ rows: string[][]; truncated: boolean }>("notes_read_csv", { path });
export const notesOpenPdf = (path: string) => invoke<void>("notes_open_pdf", { path });
/** Raw texts of many notes in one call, for the search index. Unreadable notes are left out. */
type NoteText = { path: string; text: string; modified: number };
export const notesTexts = (paths: string[]) => invoke<NoteText[]>("notes_texts", { paths });
/** A note of another space; `text` is null when the active space's search could not read it either. */
export type OtherNote = Note & { text: string | null };
/** Why a space was not searched; it was never read. */
export type SkippedSpace = {
  spaceId: string;
  spaceName: string;
  reason: "unavailable" | "missing" | "unrecognized";
};
export type OtherSpaces = {
  spaces: { spaceId: string; spaceName: string; notes: OtherNote[] }[];
  skipped: SkippedSpace[];
};
/**
 * Every note of each space but the active one, for one cross-space search (decision 0017): match at
 * once and drop the texts. Locked, missing and unrecognized spaces are only named in `skipped`.
 */
export const notesSearchOtherSpaces = () => invoke<OtherSpaces>("notes_search_other_spaces");
/**
 * The notes folder now, as a token that names it only while it stays chosen: taken before a move, it
 * keeps every later step of the move's link rewrites in other notes in that folder. Each of
 * `notesReferrers`, `notesLinkTexts` and `notesRewriteLinks` fails with `folderChanged`, reading and
 * writing nothing, once another folder was chosen.
 */
export const notesFolderToken = () => invoke<string>("notes_folder_token");
/**
 * A note whose text, raw or percent-decoded, mentions a moved note's or folder's name ignoring case:
 * a candidate for rewriting its links. `version` goes back to `notesRewriteLinks` as `base`.
 */
export type Referrer = { path: string; text: string; version: string };
/**
 * Every listed note, `_archived/` included, that mentions any of `names`, with `skipped`, how many
 * notes and subfolders could not be examined (unreadable, oversized). Drop the texts not rewritten at
 * once.
 */
export type Referrers = { notes: Referrer[]; skipped: number };
export const notesReferrers = (folder: string, names: string[]) =>
  invoke<Referrers>("notes_referrers", { folder, names });
/** The texts of `paths`, read for an Undo of link rewrites; a note that cannot be read is left out. */
export const notesLinkTexts = (folder: string, paths: string[]) =>
  invoke<Referrer[]>("notes_link_texts", { folder, paths });
/** A note's text with its links rewritten, to be written only over the version `base`. */
export type LinkChange = { path: string; content: string; base: string };
/**
 * What became of a `LinkChange`: `written` only when the version `base` was replaced, then with the
 * note's `version`; `same` when it already held the new text under another version (nothing to
 * undo); `editing` when the panel or a post-it edits the note; `gone` when it no longer exists (never
 * recreated); `conflict` when it changed since it was read.
 */
export type LinkOutcome = {
  path: string;
  outcome: "written" | "same" | "conflict" | "editing" | "gone" | "failed";
  version?: string;
  /** Why a `failed` save failed, as `notesSave` fails: it may name a version kept on disk. */
  error?: unknown;
};
/** Writes `changes`, each note on its own and only while the folder is still the one `folder` names. */
export const notesRewriteLinks = (folder: string, changes: LinkChange[]) =>
  invoke<LinkOutcome[]>("notes_rewrite_links", { folder, changes });
export const notesSave = (chosen: number, path: string, content: string, base: string) =>
  invoke<SaveResult>("notes_save", { chosen, path, content, base });
/** As `notesRewrite`, but a note edited in the panel or a post-it fails with `noteEditing`. */
export const notesRewriteUnedited = (chosen: number, path: string, content: string, base: string) =>
  invoke<SaveResult>("notes_rewrite_unedited", { chosen, path, content, base });
/** As `notesSave`, but a note that is gone answers `conflict` instead of being recreated. */
export const notesRewrite = (chosen: number, path: string, content: string, base: string) =>
  invoke<SaveResult>("notes_rewrite", { chosen, path, content, base });
/** Complete notes count in no fields; skipped counts active edit leases only. Dry runs count missing dates. */
export type BackfillReport = { updated: number; skipped: number; conflicted: number };
export const notesBackfillDates = (
  chosen: number,
  path?: string,
  prefix?: string,
  dryRun = false,
) => invoke<BackfillReport>("notes_backfill_dates", { chosen, path, prefix, dryRun });
export const notesMissingDates = async (chosen: number, path?: string, prefix?: string) =>
  (await notesBackfillDates(chosen, path, prefix, true)).updated;
/**
 * Renames a note within its folder if it still holds `base`, never over another file: fails with
 * `renameConflict` otherwise. Pinned items follow; `title` is the old and new title, for their link
 * text. `pinnedNotRenamed`: the note moved but its pinned items did not.
 */
export const notesRename = (
  chosen: number,
  from: string,
  to: string,
  base: string,
  title: [string, string],
) => invoke<void>("notes_rename", { chosen, from, to, base, title });
/**
 * Moves a note to `to` in another existing folder, as `notesRename` does, keeping the link text of its
 * pinned items. Hidden folders and the note's own folder are refused. Answers the note's identity,
 * null if unknown. `undo`, that identity, makes it the Undo of that move: `movedSince` unless the same
 * note, as the app's saves left it, is still at `from`, and the folder is created again if removed.
 */
export const notesMove = (
  chosen: number,
  from: string,
  to: string,
  base: string,
  undo: string | null = null,
) => invoke<string | null>("notes_move", { chosen, from, to, base, undo });
/**
 * Moves a note into `_archived/` as `to`, keeping its folders (`a/n.md` to `_archived/a/n.md`, or a
 * free name there), as `notesMove` does, and removes its pinned items (decision 0016).
 * `pinnedNotRenamed`: the note is archived but still pinned. Answers its identity, as `notesMove`.
 */
export const notesArchive = (chosen: number, from: string, to: string, base: string) =>
  invoke<string | null>("notes_archive", { chosen, from, to, base });
/**
 * Moves an archived note back out of `_archived/` as `to`, its folders without `_archived/`, answering
 * its identity and taking `undo` as `notesMove` does. After an archive in this panel session, it gets
 * its pinned items again under `to` (`pinnedNotRestored` if not).
 */
export const notesUnarchive = (
  chosen: number,
  from: string,
  to: string,
  base: string,
  undo: string | null = null,
) => invoke<string | null>("notes_unarchive", { chosen, from, to, base, undo });
/** Every folder listing visits, as `/` paths; the root is not included. */
export const notesFolders = () => invoke<{ path: string; empty: boolean }[]>("notes_folders");
/** Creates a folder, nested with `/`, keeping one that exists; `invalidFolderName` otherwise. */
export const notesCreateFolder = (chosen: number, path: string) =>
  invoke<void>("notes_create_folder", { chosen, path });
/**
 * Moves the folder `from` with everything in it to `to`, a new name in another existing folder: a
 * taken name answers `renameConflict`; itself, a folder below it and `_archived` are refused. Pinned
 * items and collapsed state follow, as do post-its and floating images. `pinnedNotRenamed`: the folder
 * moved but its pinned items did not. Answers the folder's identity where it went, null if unknown.
 * `undo`, that identity, makes it the Undo of that move: `movedSince` unless the same folder is still
 * at `from`, and the folders above `to` are created again if removed since.
 */
export const notesMoveFolder = (
  chosen: number,
  from: string,
  to: string,
  undo: string | null = null,
) => invoke<string | null>("notes_move_folder", { chosen, from, to, undo });
/**
 * Where a deleted note or folder went. `undo`: `notesUndoDelete` can bring the note back from the
 * Recycle Bin until the panel closes. `trash`: the Recycle Bin could not take it, as on an encrypted
 * vault or a network folder, so it went to the trash inside the notes folder for 30 days, as this
 * entry, which `notesTrashRestore` brings back. `images`: how many images only the note referenced
 * follow it the same way after the panel hides (`notesSendPending`); an Undo before then needs
 * nothing for them.
 */
export type Removal = { undo: boolean; trash: string | null; images: number };
/** Selects a note or folder in its parent folder in File Explorer. */
export const notesReveal = (chosen: number, path: string, folder = false) =>
  invoke<void>("notes_reveal", { chosen, path, folder });

/**
 * Deletes a folder and everything in it at once. Its notes' pinned items are removed;
 * `pinnedNotRemoved` (with the `Removal` fields): the folder was deleted all the same.
 */
export const notesDeleteFolder = (chosen: number, path: string) =>
  invoke<Removal>("notes_delete_folder", { chosen, path });
/**
 * Deletes a note and removes its pinned items. While `notesUndoDelete` can bring it back, saves or
 * renames to its path answer a conflict. `pinnedNotRemoved` (with the `Removal` fields): the note was
 * deleted all the same.
 */
export const notesDelete = (chosen: number, path: string) =>
  invoke<Removal>("notes_delete", { chosen, path });
/** `restoreTaken`: a file took the name; nothing changed and undoing stays possible. */
export const notesUndoDelete = (chosen: number, path: string) =>
  invoke<void>("notes_undo_delete", { chosen, path });
/**
 * Once the panel hid and the editor it left saved: the images of the notes deleted in ended panel
 * sessions follow them, if no note uses them by then (`Removal.images`).
 */
export const notesSendPending = (session: number) =>
  invoke<void>("notes_send_pending", { session });
/**
 * An entry of the trash inside the notes folder; `deleted` is in ms since the Unix epoch. `path` is
 * null when its item cannot be told, as when a sync conflict left two items in it: it can only be
 * emptied. An entry left with only images a note's restore could not move names the first of them
 * and restores them all.
 */
export type TrashItem = { id: string; path: string | null; folder: boolean; deleted: number };
/** Newest first. */
export const notesTrash = () => invoke<TrashItem[]>("notes_trash");
/**
 * Moves an item back to its path, or a free name such as "name (2).md" when that is taken, and
 * resolves to the path it took; the images deleted with a note return to their own paths with it.
 * `undo` also puts back the pinned items its delete removed. `trashItemMissing`: it is no longer in
 * the trash. `imagesLeftInTrash`: the item is back at `path`, but `count` images, whose names are
 * taken or which could not move, stay in the trash, as one item.
 */
export const notesTrashRestore = (chosen: number, id: string, undo = false) =>
  invoke<string>("notes_trash_restore", { chosen, id, undo });
/** Deletes the entries `ids`, the ones listed, for good; anything synced in since stays. */
export const notesTrashEmpty = (chosen: number, ids: string[]) =>
  invoke<void>("notes_trash_empty", { chosen, ids });

export type UnusedImages = { folderId: string; paths: string[] };
export const notesUnusedImages = () => invoke<UnusedImages>("notes_unused_images");
export const notesRecycleImages = (chosen: number, folderId: string, paths: string[]) =>
  invoke<void>("notes_recycle_images", { chosen, folderId, paths });
/**
 * Where a note made from a pasted image goes, for `notesCreateWithImage`, and `title`, what the
 * window it came from suggests naming it, if anything (untrusted).
 */
export type PasteTarget = { folder: string; folderId: string; title: string | null };
/** `dropped`: for something dragged in, named after the window the panel opened over. */
export const notesPasteTarget = (dropped = false) =>
  invoke<PasteTarget>("notes_paste_target", { dropped });
export const notesPasteImage = (chosen: number, path: string, bytes: Uint8Array) =>
  invoke<string>("notes_paste_image", bytes, {
    headers: { "x-note-path": encodeURIComponent(path), "x-chosen": String(chosen) },
  });
/**
 * Creates the note `path` holding `content` and then a link to `image`, put beside it as a pasted
 * image is, in one write: `conflict` if the name is taken, before the image is written. Fails with
 * `folderChanged` unless the notes folder is still `folder` with the marker id `folderId`, and with
 * `imageKept` if the note could not be created after the image was.
 */
export function notesCreateWithImage(
  folder: string,
  folderId: string,
  path: string,
  content: string,
  image: Uint8Array,
) {
  // A raw body: a little-endian u32 with the length of `content` in UTF-8, `content`, the image.
  const text = new TextEncoder().encode(content);
  const body = new Uint8Array(4 + text.length + image.length);
  new DataView(body.buffer).setUint32(0, text.length, true);
  body.set(text, 4);
  body.set(image, 4 + text.length);
  return invoke<SaveResult>("notes_create_with_image", body, {
    headers: {
      "x-note-path": encodeURIComponent(path),
      "x-notes-folder": encodeURIComponent(folder),
      "x-notes-folder-id": encodeURIComponent(folderId),
    },
  });
}

/**
 * A pinned item of `_pinned.md`, in file order. `target` is a note's path or an http(s) URL and is the key
 * for every pinned call. `missing`: the note is gone, so offer to remove it. `collapsed`: show one line.
 */
export type PinnedItem = {
  target: string;
  title: string;
  kind: "note" | "url";
  missing: boolean;
  collapsed: boolean;
};
/** `restorable`: `_pinned.md` was deleted and `pinnedRestore` can bring it back. */
export type Pinned = { version: string; items: PinnedItem[]; restorable: boolean };
/** Every pinned call resolves to the state after the change. Reread on `onNotesChanged`. */
export const pinnedList = () => invoke<Pinned>("pinned_list");
export const pinnedAdd = (chosen: number, target: string, title: string) =>
  invoke<Pinned>("pinned_add", { chosen, target, title });
export const pinnedRemove = (chosen: number, target: string) =>
  invoke<Pinned>("pinned_remove", { chosen, target });
export const pinnedSetCollapsed = (chosen: number, target: string, collapsed: boolean) =>
  invoke<Pinned>("pinned_set_collapsed", { chosen, target, collapsed });
export const pinnedRestore = (chosen: number) => invoke<Pinned>("pinned_restore", { chosen });

export const openExternal = (url: string) => invoke<void>("open_external", { url });

/** Replaces the clipboard with text kept out of Windows clipboard history and cloud clipboard. */
export const clipboardWrite = (text: string) => invoke<void>("clipboard_write", { text });

/** Something in the notes folder changed outside the app, or a save landed. */
/** `chosen`: the folder choices counted for the folder the notice is about (`ActiveFolder`). */
export type NotesChanges = { renames: [string, string][]; chosen?: number };
export const onNotesChanged = (handler: (changes: NotesChanges) => void): Promise<UnlistenFn> =>
  listen<NotesChanges>("notes-changed", (event) => handler(event.payload));

/** What a post-it asks the panel to do with its note: "Open in panel" (`edit`) or a card menu item. */
export type NoteAction =
  | "edit"
  | "rename"
  | "pin"
  | "unpin"
  | "move"
  | "archive"
  | "addDates"
  | "delete"
  | "followLink"
  | "copyLink";
/**
 * A post-it asks the panel to run `action` on its note `path`, from the notes folder of floating
 * windows' `epoch`: `floatingEditCurrent` tells whether that folder is still the configured one.
 * `summoned`: the panel took focus to show the notes. Link actions carry the relative destination.
 */
export type NoteRequest = {
  path: string;
  epoch: number;
  action: NoteAction;
  summoned: boolean;
  href?: string;
};
export const onPanelNote = (handler: (request: NoteRequest) => void): Promise<UnlistenFn> =>
  listen<NoteRequest>("panel-note", (event) => handler(event.payload));

/** The panel finished sliding out of sight, ending the panel session it carries. */
export const onPanelHidden = (handler: (session: number) => void): Promise<UnlistenFn> =>
  listen<number>("panel-hidden", (event) => handler(event.payload));

/** A backup an interrupted save left next to `note`; `modified` is in ms since the Unix epoch. */
export type Leftover = { path: string; note: string; modified: number };
/**
 * The side image preview, a window beside the panel. `rect` is the thumbnail's box in this
 * viewport as `[x, y, width, height]` CSS pixels; `natural` is the image's size in pixels. Rust
 * hides it on its own, as when the panel hides, and then emits `image-preview-closed`.
 */
export const imagePreviewShow = (
  path: string,
  rect: [number, number, number, number],
  natural: [number, number],
) => invoke<void>("image_preview_show", { path, rect, natural });
export const imagePreviewShowNote = (path: string, rect: [number, number, number, number]) =>
  invoke<void>("image_preview_show_note", { path, rect });
export const imagePreviewHide = () => invoke<void>("image_preview_hide");
export const onImagePreviewClosed = (handler: () => void): Promise<UnlistenFn> =>
  listen("image-preview-closed", () => handler());

/**
 * In the preview window itself, which has no capability: it reaches only its own commands, which
 * answer what to show now and send each later change through `onUpdate`. The highest `version` is
 * the latest, whichever way it arrives.
 */
export const isImagePreviewWindow = () => getCurrentWebviewWindow().label === "image-preview";
/** `side` is the panel's, which the frame's arrow faces; `arrowY` its tip in CSS pixels. */
export type ImagePreviewUpdate = {
  version: number;
  kind: "image" | "note" | "postit";
  path: string | null;
  section: string | null;
  side: "left" | "right";
  arrowY: number;
  noteText: NoteTextStyle;
  theme: Theme;
};
export function imagePreviewState(onUpdate: (update: ImagePreviewUpdate) => void) {
  const channel = new Channel<ImagePreviewUpdate>();
  channel.onmessage = onUpdate;
  return invoke<ImagePreviewUpdate & { locale: Locale }>("image_preview_state", { channel });
}
/** Reads the closed note currently shown in the side preview window, or `null` once hidden/gone. */
export const imagePreviewNote = () => invoke<string | null>("image_preview_note");

/**
 * Detaches the image at `path` into a floating window, opened where the side preview would show
 * it for its thumbnail at `rect` (`[x, y, width, height]` CSS pixels in this viewport); `natural`
 * is the image's size in pixels, `[0, 0]` if unknown.
 */
export const floatingOpen = (
  chosen: number,
  path: string,
  rect: [number, number, number, number],
  natural: [number, number],
) => invoke<void>("floating_open", { chosen, path, rect, natural });

/** Opens the note at `path` as a post-it beside its card at `rect`, as `floatingOpen` places it. */
export const floatingOpenNote = (
  chosen: number,
  path: string,
  rect: [number, number, number, number],
  section: string | null = null,
) => invoke<void>("floating_open_note", { chosen, path, rect, section });
export const floatingFocusNote = (chosen: number, path: string) =>
  invoke<void>("floating_focus_note", { chosen, path });
/** Starts a live pointer drag for `path`, showing its post-it ghost or moving its open window. */
export const floatingDragStart = (
  chosen: number,
  id: number,
  path: string,
  section: string | null = null,
) => invoke<void>("floating_drag_start", { chosen, id, path, section });
/** Finishes the active note drag; `commit` opens or moves the post-it when outside the panel. */
export const floatingDragEnd = (
  id: number,
  commit: boolean,
  cursor: [number, number] | null = null,
) => invoke<boolean>("floating_drag_end", { id, commit, cursor });
/** Emitted if Rust cancels an active note drag (Esc, right click, dialog or panel hide). */
export const onPanelDragCancel = (handler: (id: number) => void): Promise<UnlistenFn> =>
  listen<number>("panel-drag-cancel", (event) => handler(event.payload));
/** No folder change came since floating windows' `epoch`, nor is one under way. */
export const floatingEditCurrent = (epoch: number) =>
  invoke<boolean>("floating_edit_current", { epoch });

/** The images and notes open floating windows show, relative to the notes folder. */
export const floatingList = () => invoke<string[]>("floating_list");
/** The notes post-its edit now; `onFloatingEditing` reports later changes. */
export const floatingEditing = () => invoke<string[]>("floating_editing");
/** Closes the floating windows showing `path`, an image or a note. */
export const floatingClosePath = (chosen: number, path: string) =>
  invoke<void>("floating_close_path", { chosen, path });
/** Rust tells `main` whenever the images and notes open floating windows show change. */
export const onFloatingPaths = (handler: (paths: string[]) => void): Promise<UnlistenFn> =>
  listen<string[]>("floating-paths", (event) => handler(event.payload));
/**
 * The panel edits the note at `path`, or none (`null`): a note is edited in one place at a time,
 * so a post-it editing it saves and returns to reading first; `false` if it could not, or while
 * edits are held (exit, folder choice).
 */
export const floatingPanelEdit = (path: string | null) =>
  invoke<boolean>("floating_panel_edit", { path });
/**
 * A post-it asks to edit the note the panel edits, `path`: the panel leaves its editor, saving,
 * and answers `request` with `floatingPanelReleased` (`false` if it could not).
 */
export const onFloatingReleasePanelEdit = (
  handler: (release: { request: number; path: string }) => void,
): Promise<UnlistenFn> =>
  listen<{ request: number; path: string }>("floating-release-panel-edit", (event) =>
    handler(event.payload),
  );
export const floatingPanelReleased = (request: number, path: string, released: boolean) =>
  invoke<void>("floating_panel_released", { request, path, released });
/**
 * Before exiting (`exit`) or choosing another notes folder: holds new edits and has every post-it
 * editing save and return to reading. `false` if one could not, or is parked. A folder choice
 * releases its hold with `floatingReleaseEdits(false)` once it ends, chosen or not; the exit's
 * goes in Rust when the exit fails.
 */
export const floatingFinishEdits = (exit: boolean) =>
  invoke<boolean>("floating_finish_edits", { exit });
/** Edits may begin again as far as the exit's hold, or one folder choice's, goes. */
export const floatingReleaseEdits = (exit: boolean) =>
  invoke<void>("floating_release_edits", { exit });
/** Rust tells `main` whenever the notes post-its edit change. */
export const onFloatingEditing = (handler: (paths: string[]) => void): Promise<UnlistenFn> =>
  listen<string[]>("floating-editing", (event) => handler(event.payload));

/**
 * In a floating window itself, which has no capability: it reaches only the `float_*` commands,
 * each acting on itself. Rust sends each change of what it shows through `onUpdate`; the highest
 * `version` is the latest, whichever way it arrives.
 */
export const isFloatWindow = () => /^float-[1-9]\d*$/.test(getCurrentWebviewWindow().label);
export type FloatUpdate = {
  /** Open image and note paths, shared with the panel and other post-its. */
  floatingPaths: string[];
  /** Changes on Escape over a post-it, even while another window has focus. */
  escapeRevision: number;
  version: number;
  /** A floating image, a post-it showing a note, or the floating Scratchpad (decision 0023). */
  kind: "image" | "note" | "scratchpad";
  path: string | null;
  section: string | null;
  /** Changes whenever a post-it's note may have changed: read it again with `floatNote`. */
  revision: number;
  /** From 0.15 to 1. */
  opacity: number;
  /** A post-it's text size against the panel's, from 0.5 to 3. */
  textScale: number;
  clickThrough: boolean;
  /** Alt is held over the click-through window: it takes clicks and shows its controls. */
  revealed: boolean;
  /** The post-it shows only its title bar. */
  collapsed: boolean;
  /** The post-it edits its note (`floatBeginEdit`). */
  editing: boolean;
  /** The post-it's note is edited elsewhere, in the panel or another post-it. */
  blocked: boolean;
  /**
   * The notes folder left, or another was chosen, while the post-it edited: it must hide the note
   * at once but keep its text, until the same folder returns (`false` again, with a new
   * `revision`) or the user discards it (`floatEndEdit`, which closes the window keeping its
   * place). Saving fails meanwhile.
   */
  parked: boolean;
  /**
   * Rust asks the editing post-it to finish: on each new value, save, then answer it with
   * `floatFinished(finish, saved)`; a save ends the edit as `floatEndEdit` does, a failure (as a
   * conflict) keeps editing. 0 before any request.
   */
  finish: number;
  /**
   * The user closed the editing post-it from outside it (Alt+F4, the panel, the tray): on each new
   * value, close as the post-it's own close button would, saving first and staying open if that
   * fails. 0 before any request.
   */
  closeRequested: number;
  /** Note text's font and size, from Preferences. */
  noteText: NoteTextStyle;
  /** The theme chosen in Preferences. */
  theme: Theme;
  /** Rises when Clipboard sent text to the floating Scratchpad: take it with `floatScratchpadInbox`. */
  inbox: number;
  /**
   * The exit or a folder or primary space change holds edits: the floating Scratchpad, once it
   * saved for it (`finish`), takes no edit until this is false again.
   */
  held: boolean;
};
export function floatState(onUpdate: (update: FloatUpdate) => void) {
  const channel = new Channel<FloatUpdate>();
  channel.onmessage = onUpdate;
  return invoke<FloatUpdate & { locale: Locale }>("float_state", { channel });
}
export const floatSetOpacity = (opacity: number) => invoke<void>("float_set_opacity", { opacity });
export const floatSetClickThrough = (clickThrough: boolean) =>
  invoke<void>("float_set_click_through", { clickThrough });
/**
 * Closes the window and forgets its place. An editing post-it calls it only once nothing is left
 * to save (or the user discarded): its edit ends first.
 */
export const floatClose = () => invoke<void>("float_close");
/** The image's size after a zoom, in CSS pixels, and whether it reached its largest. */
export type FloatZoomed = { width: number; height: number; atMax: boolean };
/**
 * Grows or shrinks the window so its image is `width` CSS pixels wide, keeping its proportions,
 * around its center, up to the side preview's share of the monitor.
 */
export const floatZoom = (width: number) => invoke<FloatZoomed>("float_zoom", { width });
/** The image's natural size, so the window keeps the image's own proportions. */
export const floatNatural = (width: number, height: number) =>
  invoke<void>("float_natural", { width, height });
/** The note a post-it shows, read now; `null` once it is gone. */
export const floatNote = () => invoke<OpenNote | null>("float_note");
/** A note a post-it began editing, and the edit granted, which its saves name. */
export type FloatGranted = OpenNote & { lease: number; record_frontmatter_dates: boolean };
/**
 * The post-it begins editing its note and takes focus: the note to edit, or `null` if it may not
 * now, as while the note is edited elsewhere (`blocked`) or clicks go through the post-it.
 */
export const floatBeginEdit = () => invoke<FloatGranted | null>("float_begin_edit");
/**
 * Saves the note the post-it edits, never a path it names, if it still holds `base` and the edit
 * `lease` (from `floatBeginEdit`) lasts: a save from an edit that ended is refused. A note that is
 * gone answers `conflict` unless `recreate`.
 */
export const floatSaveNote = (content: string, base: string, lease: number, recreate = false) =>
  invoke<SaveResult>("float_save_note", { content, base, lease, recreate });
/** Puts a pasted image beside the note the post-it edits under `lease`; answers its link. */
export const floatPasteImage = (lease: number, bytes: Uint8Array) =>
  invoke<string>("float_paste_image", bytes, { headers: { "x-lease": String(lease) } });
/** A byte offset in the displayed version; Rust changes only its task marker. */
export const floatSaveTask = (path: string, base: string, offset: number) =>
  invoke<SaveResult>("float_save_task", { path, base, offset });
export const floatFocusTask = (take: boolean) => invoke<boolean>("float_focus_task", { take });
/**
 * The post-it note's folded section keys and the auto-collapse preference. `section` is the one
 * the post-it shows (null for the whole note); Rust refuses it once the window shows another.
 */
export const floatFolds = (section: string | null) =>
  invoke<{ keys: string[] | null; autoCollapse: boolean }>("float_folds", { section });
export const floatSetFolds = (section: string | null, keys: string[]) =>
  invoke<void>("float_set_folds", { section, keys });
export const floatForgetSection = (section: string) =>
  invoke<void>("float_forget_section", { section });
/**
 * The post-it stops editing and gives focus back to the window that had it, unless `handOff`: the
 * panel takes the note next. A parked post-it then closes, keeping its place for when its folder
 * returns: call it once nothing is left to save, or when the user discards.
 */
export const floatEndEdit = (handOff = false) => invoke<void>("float_end_edit", { handOff });
/**
 * As `clipboardWrite`, for the editor of a post-it: refused unless the post-it edits its note.
 */
export const floatClipboardWrite = (text: string) =>
  invoke<void>("float_clipboard_write", { text });
/** Answers Rust's finish request `request` (`FloatUpdate.finish`): the post-it saved, or not. */
export const floatFinished = (request: number, saved: boolean) =>
  invoke<void>("float_finished", { request, saved });
export const floatSetTextScale = (scale: number) => invoke<void>("float_set_text_scale", { scale });
/** Collapses a post-it to its title bar, keeping its top, or expands it back. */
export const floatSetCollapsed = (collapsed: boolean) =>
  invoke<void>("float_set_collapsed", { collapsed });
/** Fits the expanded post-it to `width` by `height` CSS pixels, within its monitor. */
export const floatFit = (width: number, height: number) =>
  invoke<void>("float_fit", { width, height });
/** Reveals the calling post-it's note without opening the panel. */
export const floatReveal = () => invoke<void>("float_reveal");
/** Asks the panel to run `action` on a post-it's note, as for its card ("Open in panel": `edit`). */
export const floatNoteAction = (action: NoteAction, href?: string) =>
  invoke<void>("float_note_action", { action, href });
/** Whether a post-it's note is pinned, for its card menu. */
export const floatPinned = () => invoke<boolean>("float_pinned");
/** Opens or toggles a local image beside the calling reading post-it. */
export const floatNoteImage = (path: string, natural: [number, number], toggle: boolean) =>
  invoke<void>("float_note_image", { path, natural, toggle });
/** Moves the window with the pointer; call while the primary button is down. */
export const floatDrag = () => invoke<void>("float_drag");
/** Signals that a newly created post-it painted its first frame so its drag ghost can hide. */
export const floatReady = () => invoke<void>("float_ready");
export type ResizeDirection =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";
/** Resizes the window from an edge or corner with the pointer, as a frame would. */
export const floatResize = (direction: ResizeDirection) =>
  invoke<void>("float_resize", { direction });

export const notesLeftovers = () => invoke<Leftover[]>("notes_leftovers");
/** Resolves to the path of the restored note. */
export const notesRestore = (chosen: number, path: string) =>
  invoke<string>("notes_restore", { chosen, path });

export const searchEngines = [
  "duckduckgo",
  "brave",
  "startpage",
  "ecosia",
  "google",
  "bing",
  "custom",
] as const;
export type SearchEngine = (typeof searchEngines)[number];
export type SearchPreferences = { engine: SearchEngine; customUrl: string; invalidCustom: boolean };

export const webSearchPreferences = () => invoke<SearchPreferences>("web_search_preferences");
export const webSetSearchPreferences = (engine: SearchEngine, customUrl: string) =>
  invoke<SearchPreferences>("web_set_search_preferences", { engine, customUrl });
export const webSearchUrl = (query: string) => invoke<string>("web_search_url", { query });
export const webSuggestions = (query: string) => invoke<string[]>("web_suggestions", { query });
export const webAddresses = () => invoke<string[]>("web_addresses");
export const webOverlay = (height: number) => invoke<void>("web_overlay", { height });

export const noteOrders = [
  "modified-desc",
  "modified-asc",
  "name-asc",
  "name-desc",
  "created-desc",
  "created-asc",
] as const;
export type NoteOrder = (typeof noteOrders)[number];
export const notesOrder = () => invoke<NoteOrder>("notes_order");
export const notesSetOrder = (order: NoteOrder) => invoke<void>("notes_set_order", { order });
export const notesRecordFrontmatterDates = () => invoke<boolean>("notes_record_frontmatter_dates");
export const notesSetRecordFrontmatterDates = (enabled: boolean) =>
  invoke<void>("notes_set_record_frontmatter_dates", { enabled });

export const notesRelativeDates = () => invoke<boolean>("notes_relative_dates");
export const notesSetRelativeDates = (enabled: boolean) =>
  invoke<void>("notes_set_relative_dates", { enabled });
export const notesAutoCollapseSections = () => invoke<boolean>("notes_auto_collapse_sections");
export const notesSetAutoCollapseSections = (enabled: boolean) =>
  invoke<void>("notes_set_auto_collapse_sections", { enabled });
export type Grouping = "none" | "date" | "folder";
export const notesGrouping = () => invoke<Grouping>("notes_grouping");
export const notesSetGrouping = (grouping: Grouping) =>
  invoke<void>("notes_set_grouping", { grouping });
export const pinnedMove = (chosen: number, target: string, to: string, base: string) =>
  invoke<Pinned>("pinned_move", { chosen, target, to, base });

export type BlockingStatus = { site: string; allowed: boolean };
export const blockingStatus = (url: string) =>
  invoke<BlockingStatus | null>("blocking_status", { url });
export const blockingSites = () => invoke<string[]>("blocking_sites");
export const blockingSetAllowed = (url: string, allowed: boolean) =>
  invoke<void>("blocking_set_allowed", { url, allowed });

export type PermissionKind = "location" | "camera" | "microphone" | "clipboardRead";
/**
 * A site's request the panel asks about; the panel stays open until it is answered. `site` decides
 * and is remembered; `origin`: the asking frame's, only when it is not the page's.
 */
export type PermissionPrompt = {
  id: number;
  site: string;
  kind: PermissionKind;
  origin: string | null;
};
/** The request to show, or null when none waits. */
export const onPermission = (handler: (prompt: PermissionPrompt | null) => void) =>
  listen<PermissionPrompt | null>("permission", (event) => handler(event.payload));
/** Answers the request and remembers the choice for its site and kind. */
export const permissionAnswer = (id: number, allow: boolean) =>
  invoke<void>("permission_answer", { id, allow });
export type SitePermission = { site: string; kind: PermissionKind; decision: "allow" | "block" };
export const permissionList = () => invoke<SitePermission[]>("permission_list");
/** Forgets a choice: the site asks again. */
export const permissionForget = (site: string, kind: PermissionKind) =>
  invoke<void>("permission_forget", { site, kind });

export const noteSearchSuggestionsEnabled = () => invoke<boolean>("note_search_suggestions");
export const noteSearchSetSuggestions = (enabled: boolean) =>
  invoke<void>("note_search_set_suggestions", { enabled });

export const notePreviewModes = ["off", "hover", "alt"] as const;
export type NotePreviewMode = (typeof notePreviewModes)[number];
export const notesPreviewMode = () => invoke<NotePreviewMode>("notes_preview_mode");
export const notesSetPreviewMode = (mode: NotePreviewMode) =>
  invoke<void>("notes_set_preview_mode", { mode });
/** How the Tasks tab writes fields (both are read, decision 0020), groups and sorts. */
export type TaskPreferences = {
  format: "emoji" | "dataview";
  grouping: "date" | "note" | "folder" | "tag" | "priority";
  order: "date" | "priority" | "position";
  completed: "own" | "each";
};
export const tasksPreferences = () => invoke<TaskPreferences>("tasks_preferences");
export const tasksSetPreferences = (preferences: TaskPreferences) =>
  invoke<void>("tasks_set_preferences", { preferences });
export const searchEscapeClears = () => invoke<boolean>("search_escape_clears");
export const searchSetEscapeClears = (enabled: boolean) =>
  invoke<void>("search_set_escape_clears", { enabled });

export const tabWheelModes = ["off", "modifier", "on"] as const;
export type TabWheelMode = (typeof tabWheelModes)[number];
export const panelTabWheel = () => invoke<TabWheelMode>("panel_tab_wheel");
export const panelSetTabWheel = (mode: TabWheelMode) =>
  invoke<void>("panel_set_tab_wheel", { mode });

/** Where a plain click opens a web link in notes; Ctrl, Shift or a middle click opens the other. */
export const linkDestinations = ["system", "builtIn"] as const;
export type LinkDestination = (typeof linkDestinations)[number];
export const linksDestination = () => invoke<LinkDestination>("links_destination");
export const linksSetDestination = (destination: LinkDestination) =>
  invoke<void>("links_set_destination", { destination });
/** The primary space's folder, which holds the Scratchpad; `active` when it is the active space. */
export type ScratchpadFolder = NotesFolder & { space: string; active: boolean };
export const scratchpadFolder = () => invoke<ScratchpadFolder | null>("scratchpad_folder");
/** As `notesTrust`, for the primary space's folder. */
export const scratchpadTrust = (space: string) =>
  invoke<ScratchpadFolder | null>("scratchpad_trust", { space });
/** The Scratchpad's text and the folder it was read from, which its saves name. */
export const scratchpadOpen = (pad: number) =>
  invoke<OpenNote & { folder: string }>("scratchpad_open", { pad });

export const scratchpadContents = () =>
  invoke<{ folder: string; contents: boolean[] }>("scratchpad_contents");

export const scratchpadSelected = () => invoke<number>("scratchpad_selected");
export const scratchpadSelect = (pad: number) => invoke<void>("scratchpad_select", { pad });
/** `folder`: the primary space's folder the text was read from; refused once the primary is elsewhere. */
export const scratchpadSave = (pad: number, folder: string, content: string, base: string) =>
  invoke<SaveResult>("scratchpad_save", { pad, folder, content, base });
export const onScratchpadChanged = (handler: () => void): Promise<UnlistenFn> =>
  listen("scratchpad-changed", () => handler());
/** Floats the Scratchpad in its own window, or shows it; save the panel's text first. */
export const scratchpadFloat = () => invoke<void>("scratchpad_float");
/** Whether the Scratchpad floats: the panel then neither edits nor saves it. */
export const scratchpadFloating = () => invoke<boolean>("scratchpad_floating");
export const onScratchpadFloating = (handler: (floats: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("scratchpad-floating", (event) => handler(event.payload));
/**
 * Before a primary space change: the floating Scratchpad saves and takes no edit until
 * `floatingReleaseEdits(false)`. False when it could not save.
 */
export const scratchpadFinishFloat = () => invoke<boolean>("scratchpad_finish_float");
/** Asks the floating Scratchpad to save and close; the panel edits it again once it did. */
export const scratchpadBringBack = () => invoke<void>("scratchpad_bring_back");
/** Sends Clipboard text to the floating Scratchpad; false when it does not float. */
export const scratchpadSendFloat = (text: string) =>
  invoke<boolean>("scratchpad_send_float", { text });
/** The panel's answer to a floating Scratchpad's promotion. */
export type ScratchpadPromoted = { created: boolean; problem: string | null };
export const scratchpadPromoted = (request: number, promoted: ScratchpadPromoted) =>
  invoke<void>("scratchpad_promoted", { request, promoted });
/** The floating Scratchpad asks for a note with `content`: answer with `scratchpadPromoted`. */
export const onScratchpadPromote = (
  handler: (request: number, content: string) => void,
): Promise<UnlistenFn> =>
  listen<{ request: number; content: string }>("scratchpad-promote", (event) =>
    handler(event.payload.request, event.payload.content),
  );
/** The floating Scratchpad sends the user to the panel's tab, to unlock or trust its folder. */
export const onScratchpadToPanel = (handler: () => void): Promise<UnlistenFn> =>
  listen("scratchpad-to-panel", () => handler());
/** A post-it or the floating Scratchpad asks the panel to show a web link in its Browser tab. */
export const onPanelOpenPage = (handler: (url: string) => void): Promise<UnlistenFn> =>
  listen<string>("panel-open-page", (event) => handler(event.payload));

// Link commands of post-its and the floating Scratchpad: Rust refuses image windows.
export const floatLinkDestination = () => invoke<LinkDestination>("float_link_destination");
/** Opens a web or email link in the system browser or mail handler. */
export const floatOpenExternal = (url: string) => invoke<void>("float_open_external", { url });
/** Shows a web link in the panel's Browser tab, summoning the panel. */
export const floatOpenPage = (url: string) => invoke<void>("float_open_page", { url });

// The floating Scratchpad window's own commands: Rust runs them only for that window.
export const floatScratchpadFolder = () =>
  invoke<ScratchpadFolder | null>("float_scratchpad_folder");
export const floatScratchpadOpen = (pad: number) =>
  invoke<OpenNote & { folder: string }>("float_scratchpad_open", { pad });
export const floatScratchpadContents = () =>
  invoke<{ folder: string; contents: boolean[] }>("float_scratchpad_contents");
export const floatScratchpadSelected = () => invoke<number>("float_scratchpad_selected");
export const floatScratchpadSelect = (pad: number) =>
  invoke<void>("float_scratchpad_select", { pad });
export const floatScratchpadSave = (pad: number, folder: string, content: string, base: string) =>
  invoke<SaveResult>("float_scratchpad_save", { pad, folder, content, base });
/** The text Clipboard sent since the window last asked. */
export const floatScratchpadInbox = () => invoke<string[]>("float_scratchpad_inbox");
/** Asks the panel to create a note with `content`; answers once it did, or why not. */
export const floatScratchpadPromote = (content: string) =>
  invoke<ScratchpadPromoted>("float_scratchpad_promote", { content });
/** Shows the panel's Scratchpad tab, where its folder is unlocked or trusted. */
export const floatScratchpadToPanel = () => invoke<void>("float_scratchpad_to_panel");

export type ClipboardEntry = {
  id: string;
  text: string;
  truncated: boolean;
  timestampMs: number | null;
  deletable: boolean;
};
export type ClipboardSnapshot = {
  historyEnabled: boolean;
  accessDenied: boolean;
  currentNonText: boolean;
  items: ClipboardEntry[];
};
export const clipboardSnapshot = () => invoke<ClipboardSnapshot>("clipboard_snapshot");
export const clipboardRestoreItem = (id: string) =>
  invoke<boolean>("clipboard_restore_item", { id });
export const clipboardDeleteItem = (id: string) => invoke<boolean>("clipboard_delete_item", { id });
export const clipboardOpenSettings = () => invoke<void>("clipboard_open_settings");
export const onClipboardChanged = (handler: () => void): Promise<UnlistenFn> =>
  listen("clipboard-changed", () => handler());
export const onPanelAlt = (handler: (held: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("panel-alt", (event) => handler(event.payload));

/** Spell checking in the editor, on unless turned off in Preferences. */
export const spellingEnabled = () => invoke<boolean>("spelling_enabled");
export const spellingSetEnabled = (enabled: boolean) =>
  invoke<void>("spelling_set_enabled", { enabled });
/** BCP 47 tags of the Windows user languages that have a dictionary, in the user's order. */
export const spellingLanguages = () => invoke<string[]>("spelling_languages");
/** One flag per word, true when every language marks it misspelled. */
export const spellingCheck = (words: string[]) => invoke<boolean[]>("spelling_check", { words });
export const spellingSuggest = (word: string) => invoke<string[]>("spelling_suggest", { word });
/** Adds the word to the Windows dictionary of the first language. */
export const spellingAdd = (word: string) => invoke<void>("spelling_add", { word });

export const notesCollapsedGroups = () => invoke<string[]>("notes_collapsed_groups");
export const notesFolds = (chosen: number, path: string) =>
  invoke<string[]>("notes_folds", { chosen, path });
export const notesSetFolds = (chosen: number, path: string, keys: string[]) =>
  invoke<void>("notes_set_folds", { chosen, path, keys });
export const notesSetGroupCollapsed = (chosen: number, key: string, collapsed: boolean) =>
  invoke<string[]>("notes_set_group_collapsed", { chosen, key, collapsed });
