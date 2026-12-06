// The editor's export: the image and its marks flattened to a PNG with no
// metadata (proposal §6). The one place the editor touches an encoder.
import { UPLOAD_MAX, SHRINK_STEP, SHRINK_TRIES, draw, exportSize, type Op, type Size } from "./model";
import { stripPngMetadata } from "./png";

/** Draw `img` (already decoded) and `ops` at the export size and return the
 *  PNG. An export over `UPLOAD_MAX` is shrunk by `SHRINK_STEP` and tried again, at
 *  most `SHRINK_TRIES` times; past that it is refused in words. */
export async function renderPng(img: CanvasImageSource, work: Size, ops: readonly Op[]): Promise<Blob> {
  for (let i = 0; i <= SHRINK_TRIES; i++) {
    const size = exportSize(work, SHRINK_STEP ** i);
    const canvas = document.createElement("canvas");
    canvas.width = size.w; canvas.height = size.h;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("This browser could not make a canvas for the export.");
    ctx.drawImage(img, 0, 0, size.w, size.h);
    draw(ctx, ops, size.w / work.w);
    const blob = await new Promise<Blob | null>((resolve) => {
      try { canvas.toBlob(resolve, "image/png"); } catch { resolve(null); }
    });
    // A canvas the image tainted refuses to export: said, never a silent send.
    if (!blob) throw new Error("The image could not be exported (the browser refused to read the canvas).");
    const png = stripPngMetadata(new Uint8Array(await blob.arrayBuffer()));
    if (png.length <= UPLOAD_MAX) return new Blob([png as BlobPart], { type: "image/png" });
  }
  throw new Error("This image is too large to send, even shrunk.");
}

/** The chip's name: the source's own, with `-markup.png`. Display only: the
 *  host names the file (`attach::store`). */
export function markupName(source: string): string {
  const base = source.split("/").pop() || "image";
  const dot = base.lastIndexOf(".");
  return `${dot > 0 ? base.slice(0, dot) : base}-markup.png`;
}
