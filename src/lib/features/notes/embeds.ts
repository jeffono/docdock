import { t } from "../../i18n";
import { notesOpenPdf, notesReadCsv } from "../../ipc";
import { FILE_PATH } from "../../ui/Icon.svelte";
import { type AttachmentKind, noteAssetUrl } from "./asset-url";

export type Embed = { kind: Exclude<AttachmentKind, "image">; path: string; label: string };

/** Builds only fixed elements; file names, labels and CSV cells become text or inert attributes. */
export function fillEmbed(host: HTMLElement, { kind, path, label }: Embed) {
  const doc = host.ownerDocument;
  if (kind === "audio" || kind === "video") {
    const player = doc.createElement(kind);
    if (kind === "video") player.setAttribute("disablepictureinpicture", "");
    player.controls = true;
    player.preload = "metadata";
    player.setAttribute("aria-label", label);
    player.src = noteAssetUrl(path);
    host.append(player);
    return;
  }

  const status = doc.createElement("span");
  status.className = "embed-status";
  status.setAttribute("role", "status");
  if (kind === "pdf") {
    const button = doc.createElement("button");
    button.type = "button";
    button.className = "pdf-card";
    button.title = t("embed.openPdf", { name: label });
    button.setAttribute("aria-label", button.title);
    const ns = "http://www.w3.org/2000/svg";
    const icon = doc.createElementNS(ns, "svg");
    icon.setAttribute("aria-hidden", "true");
    icon.setAttribute("viewBox", "0 0 24 24");
    const outline = doc.createElementNS(ns, "path");
    outline.setAttribute("d", FILE_PATH);
    icon.append(outline);
    const name = doc.createElement("span");
    name.textContent = label;
    button.append(icon, name);
    button.addEventListener("click", () => {
      status.textContent = "";
      void notesOpenPdf(path).catch(() => {
        status.textContent = t("embed.pdfUnavailable");
      });
    });
    host.append(button, status);
    return;
  }

  status.textContent = t("embed.csvLoading");
  host.append(status);
  void notesReadCsv(path).then(
    ({ rows, truncated }) => {
      const table = doc.createElement("table");
      table.setAttribute("aria-label", label);
      const body = table.createTBody();
      for (const cells of rows) {
        const row = body.insertRow();
        for (const text of cells) row.insertCell().textContent = text;
      }
      host.prepend(table);
      status.textContent = truncated ? t("embed.csvTruncated") : "";
    },
    (error: unknown) => {
      status.textContent =
        (error as { code?: string } | null)?.code === "invalidCsv"
          ? t("error.invalidCsv")
          : t("embed.csvUnavailable");
    },
  );
}
