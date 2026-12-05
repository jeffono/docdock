export { curatedFonts, filterFonts, fontStack } from "../../fonts";

import { onTweakFonts, tweakFontsRequest } from "../../ipc";

let installed: Promise<string[]> | undefined;
/** The installed families, asked once of the panel: the tweak window cannot invoke `app_fonts`. */
export function installedFonts() {
  installed ??= askPanel().catch((error) => {
    installed = undefined;
    throw error;
  });
  return installed;
}

async function askPanel() {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  let unlisten: (() => void) | undefined;
  try {
    return await new Promise<string[]>((resolve, reject) => {
      // A panel reloading at that moment never answers: give up, and the next picker asks again.
      timeout = setTimeout(() => reject(new Error("The panel did not answer")), 5000);
      onTweakFonts((reply) => {
        const families = fontsReply(reply);
        if (families instanceof Error) reject(families);
        else resolve(families);
      })
        .then((stop) => {
          unlisten = stop;
          return tweakFontsRequest();
        })
        .catch(reject);
    });
  } finally {
    clearTimeout(timeout);
    unlisten?.();
  }
}

/** The families in a `tweak-fonts` reply, or why there are none: the event is not trusted. */
export function fontsReply(reply: unknown): string[] | Error {
  const { families, error } = (reply && typeof reply === "object" ? reply : {}) as Record<
    string,
    unknown
  >;
  if (Array.isArray(families) && families.every((family) => typeof family === "string"))
    return families;
  return new Error(typeof error === "string" ? error : "Malformed font list");
}
