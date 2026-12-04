import type { OpenNote, SaveResult } from "../../ipc";
import { type Autosave, type AutosaveOptions, createAutosave } from "../notes/autosave";

export type PadSession = {
  pad: number;
  folder: string;
  version: string;
  saving: Autosave;
};

export function createPadSession(
  pad: number,
  folder: string,
  version: string,
  save: (pad: number, folder: string, text: string, base: string) => Promise<SaveResult>,
  onState?: AutosaveOptions["onState"],
): PadSession {
  const session: PadSession = {
    pad,
    folder,
    version,
    saving: createAutosave({
      version,
      save: async (text, base) => {
        const result = await save(pad, folder, text, base);
        if (result.status === "saved") session.version = result.version;
        return result;
      },
      onState,
    }),
  };
  return session;
}

/** Never replace a draft before its pending writes finish successfully, even during a slow read. */
export async function switchPadAfterFlush<T extends OpenNote>(
  session: PadSession | null,
  pad: number,
  open: (pad: number) => Promise<T>,
  current: () => boolean,
): Promise<T | null> {
  if (session && (await session.saving.flush()) !== "saved") return null;
  if (!current()) return null;
  const note = await open(pad);
  return current() ? note : null;
}
