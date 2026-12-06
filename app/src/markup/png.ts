// A PNG with only the chunks a picture needs (proposal §6). WebKit's canvas
// encoder adds `sRGB` and `eXIf` (measured on Playwright WebKit 1.65.2); the
// PNG twin of `chat-image.ts`'s `stripJpegMetadata`. Chunks are copied whole, so
// their CRCs stay valid. PURE: `markup-check.mjs` runs this file.

const SIG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
/** What survives: the header, the palette and its transparency, the pixels, the end. */
export const KEEP = new Set(["IHDR", "PLTE", "tRNS", "IDAT", "IEND"]);

export function stripPngMetadata(bytes: Uint8Array): Uint8Array {
  const bad = () => new Error("The exported PNG is invalid.");
  if (bytes.length < 8 + 12 || SIG.some((b, i) => bytes[i] !== b)) throw bad();
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const parts: Uint8Array[] = [bytes.subarray(0, 8)];
  let size = 8, pos = 8, first = true, ended = false;
  while (pos < bytes.length) {
    if (ended || pos + 12 > bytes.length) throw bad();
    const len = dv.getUint32(pos);
    const end = pos + 12 + len;
    if (len > 0x7fffffff || end > bytes.length) throw bad();
    const type = String.fromCharCode(bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]);
    if (first && type !== "IHDR") throw bad();
    first = false;
    if (KEEP.has(type)) { parts.push(bytes.subarray(pos, end)); size += end - pos; }
    if (type === "IEND") ended = true;
    pos = end;
  }
  if (!ended) throw bad();
  const out = new Uint8Array(size);
  let o = 0;
  for (const p of parts) { out.set(p, o); o += p.length; }
  return out;
}

/** The chunk types of a PNG, in order (the checks and the harness read them). */
export function chunkTypes(bytes: Uint8Array): string[] {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const out: string[] = [];
  for (let pos = 8; pos + 12 <= bytes.length;) {
    out.push(String.fromCharCode(bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]));
    pos += 12 + dv.getUint32(pos);
  }
  return out;
}
