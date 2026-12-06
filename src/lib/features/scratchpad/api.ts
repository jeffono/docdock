// The commands the Scratchpad runs: the panel's, or the floating window's own (decision 0023),
// which Rust grants only to that window. Both reach the same pads.
import {
  clipboardWrite,
  floatClipboardWrite,
  floatScratchpadContents,
  floatScratchpadFolder,
  floatScratchpadOpen,
  floatScratchpadOpenExternal,
  floatScratchpadSave,
  floatScratchpadSelect,
  floatScratchpadSelected,
  openExternal,
  scratchpadContents,
  scratchpadFolder,
  scratchpadOpen,
  scratchpadSave,
  scratchpadSelect,
  scratchpadSelected,
} from "../../ipc";

export type ScratchpadApi = {
  folder: typeof scratchpadFolder;
  open: typeof scratchpadOpen;
  contents: typeof scratchpadContents;
  selected: typeof scratchpadSelected;
  select: typeof scratchpadSelect;
  save: typeof scratchpadSave;
  copy: (text: string) => Promise<void>;
  openExternal: (url: string) => Promise<void>;
};

export const panelApi: ScratchpadApi = {
  folder: scratchpadFolder,
  open: scratchpadOpen,
  contents: scratchpadContents,
  selected: scratchpadSelected,
  select: scratchpadSelect,
  save: scratchpadSave,
  copy: clipboardWrite,
  openExternal,
};

export const floatApi: ScratchpadApi = {
  folder: floatScratchpadFolder,
  open: floatScratchpadOpen,
  contents: floatScratchpadContents,
  selected: floatScratchpadSelected,
  select: floatScratchpadSelect,
  save: floatScratchpadSave,
  copy: floatClipboardWrite,
  openExternal: floatScratchpadOpenExternal,
};
