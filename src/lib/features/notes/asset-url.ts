// Apart from the Markdown rules so the image preview window loads it without the parser.

export type AttachmentKind = "image" | "audio" | "video" | "csv" | "pdf";

export function attachmentKind(path: string): AttachmentKind | undefined {
  const extension = path.slice(path.lastIndexOf("/") + 1).match(/\.([a-z0-9]+)$/i)?.[1];
  switch (extension?.toLowerCase()) {
    case "png":
    case "jpg":
    case "jpeg":
    case "gif":
    case "webp":
    case "svg":
      return "image";
    case "mp3":
    case "m4a":
    case "ogg":
    case "wav":
      return "audio";
    case "mp4":
    case "webm":
      return "video";
    case "csv":
      return "csv";
    case "pdf":
      return "pdf";
  }
}

/** Asset URL for a path already relative to the notes folder, with literal file names. */
export function noteAssetUrl(path: string): string {
  return `http://note-asset.localhost/${path
    .split("/")
    .map((p) =>
      encodeURIComponent(p).replace(
        /[!'()*]/g,
        (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
      ),
    )
    .join("/")}`;
}
